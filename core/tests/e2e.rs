//! End to end over real sockets and real processes: three independent agents (separate `acc`
//! processes) talk to the API; one is approved, one denied, one goes silent and comes back;
//! then the HUD "restarts" and history and agents are still there.
#![cfg(unix)] // drives sh, sleep and signals
use acc_core::store::{Conn, Status, Store};
use acc_core::{api, auth};
use std::{
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let t = Instant::now();
    while !ok() {
        assert!(
            t.elapsed() < Duration::from_secs(15),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn three_agents_approval_disconnect_restart() {
    let dir = std::env::temp_dir().join(format!("acc-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let addr = format!("127.0.0.1:{port}");
    // SAFETY: the only test in this binary; set before anything reads the environment.
    unsafe {
        std::env::set_var("ACC_DATA_DIR", &dir);
        std::env::set_var("ACC_ADDR", &addr);
    }
    let store = Arc::new(Mutex::new(Store::persistent()));
    let server = tiny_http::Server::http(addr.as_str()).unwrap();
    let token = auth::load_or_create();
    std::thread::spawn({
        let s = store.clone();
        move || api::serve(server, s, api::Api::new(token), || {})
    });
    let acc = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_acc"));
        c.args(args)
            .env("ACC_DATA_DIR", &dir)
            .env("ACC_ADDR", &addr)
            .stdin(Stdio::null());
        c
    };
    let locked = || store.lock().unwrap();

    // Agent A: an ordinary command wrapped by `acc run`. It registers, stays alive, and finishes.
    let mut a = acc(&["run", "--name", "Agent A", "--", "sh", "-c", "sleep 1"])
        .spawn()
        .unwrap();
    // Agent B: gets its id from the HUD, starts with a short heartbeat ttl, then goes quiet.
    let out = acc(&["register", "Agent B", "--capabilities", "search"])
        .output()
        .unwrap();
    let b = String::from_utf8(out.stdout).unwrap().trim().to_string();
    assert!(out.status.success() && b.starts_with("a-"), "register: {b}");
    assert!(
        acc(&["emit", "agent.started", &b, "--task", "crawl", "--ttl", "5"])
            .status()
            .unwrap()
            .success()
    );
    // Agent C: asks before a destructive action and blocks on the answer. A second request is denied.
    let mut c1 = acc(&[
        "ask",
        "agent-c",
        "--detail",
        "rm -rf build",
        "--timeout",
        "30",
    ])
    .spawn()
    .unwrap();
    wait_for("the first approval request", || {
        locked().pending_approvals().count() == 1
    });
    let mut c2 = acc(&[
        "ask",
        "agent-c",
        "--detail",
        "git push --force",
        "--timeout",
        "30",
    ])
    .spawn()
    .unwrap();
    wait_for("both approval requests", || {
        locked().pending_approvals().count() == 2
    });

    {
        let s = locked();
        assert_eq!(s.agents.len(), 3);
        assert_eq!(s.agents["agent-c"].status, Status::Approval);
        assert!(
            s.agents
                .values()
                .any(|x| x.name == "Agent A" && x.status == Status::Running && x.pid.is_some())
        );
    }
    // An unauthenticated client gets nothing.
    let code = Command::new(env!("CARGO_BIN_EXE_acc"))
        .args(["status"])
        .env("ACC_ADDR", &addr)
        .env("ACC_DATA_DIR", dir.join("someone-else"))
        .output()
        .unwrap();
    assert!(!code.status.success());

    // The user decides in the HUD (the only place a decision can come from).
    let ids: Vec<(String, String)> = locked()
        .pending_approvals()
        .map(|x| (x.id.clone(), x.detail.clone()))
        .collect();
    for (id, detail) in &ids {
        locked().answer(id, detail == "rm -rf build");
    }
    assert_eq!(c1.wait().unwrap().code(), Some(0)); // approved
    assert_eq!(c2.wait().unwrap().code(), Some(1)); // denied
    assert_eq!(locked().agents["agent-c"].status, Status::Running);

    // A finishes on its own.
    assert!(a.wait().unwrap().success());
    wait_for("agent A to report completion", || {
        locked()
            .agents
            .values()
            .any(|x| x.name == "Agent A" && x.status == Status::Done)
    });

    // B says nothing for longer than its ttl: quiet, then lost, with one notification.
    wait_for("agent B to be flagged lost", || {
        let mut s = locked();
        s.sweep(1.0);
        s.agents[&b].conn == Conn::Lost
    });
    assert!(
        locked()
            .notes
            .iter()
            .any(|n| n.title.contains("Agent B stopped responding"))
    );
    assert!(
        acc(&["emit", "agent.heartbeat", &b])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(locked().agents[&b].conn, Conn::Connected); // reconnected

    // Restart: a new store from the same directory has the history, the notifications and the agents.
    let (history, notes) = {
        let mut s = locked();
        s.save_agents();
        (s.history.len(), s.notes.len())
    };
    let again = Store::persistent();
    assert!(history >= 8, "history: {history}");
    assert_eq!(
        (again.history.len(), again.notes.len(), again.agents.len()),
        (history, notes, 3)
    );
    assert!(
        again
            .history
            .iter()
            .any(|e| e.event == "approval.denied" && e.message == "git push --force")
    );
    assert_eq!(again.agents[&b].conn, Conn::Lost); // not connected until it reports again
    assert!(
        again
            .agents
            .values()
            .any(|x| x.name == "Agent A" && x.status == Status::Done)
    );
    assert!(again.problems.is_empty(), "{:?}", again.problems);

    // Protected files: a Claude Code hook for reading .env is denied at once, whatever the gate,
    // and the HUD records it as blocked without asking anyone.
    let hook = |payload: &str| {
        use std::io::Write;
        let mut p = acc(&["hook", "--gate", "off"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        p.stdin
            .take()
            .unwrap()
            .write_all(payload.as_bytes())
            .unwrap();
        String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap()
    };
    let out = hook(
        r#"{"hook_event_name":"PreToolUse","session_id":"s1abcdef","cwd":"/w/app","tool_name":"Read","tool_input":{"file_path":"/w/app/.env"}}"#,
    );
    assert!(
        out.contains(r#""permissionDecision":"deny""#) && out.contains("/w/app/.env"),
        "{out}"
    );
    wait_for("blocked request", || {
        locked().approvals.iter().any(|x| x.blocked.is_some())
    });
    assert_eq!(locked().pending_approvals().count(), 0);
    let ok = hook(
        r#"{"hook_event_name":"PreToolUse","session_id":"s1abcdef","cwd":"/w/app","tool_name":"Read","tool_input":{"file_path":"/w/app/src/main.rs"}}"#,
    );
    assert!(ok.trim().is_empty(), "{ok}"); // ordinary files are untouched

    // Held by a budget or stuck rule: every tool call is denied until the user lets it continue.
    locked().agents.get_mut("claude-s1abcdef").unwrap().hold = Some("over budget".into());
    let held = hook(
        r#"{"hook_event_name":"PreToolUse","session_id":"s1abcdef","cwd":"/w/app","tool_name":"Bash","tool_input":{"command":"cargo test"}}"#,
    );
    assert!(
        held.contains(r#""permissionDecision":"deny""#) && held.contains("over budget"),
        "{held}"
    );
    locked().release("claude-s1abcdef");
    let again = hook(
        r#"{"hook_event_name":"PreToolUse","session_id":"s1abcdef","cwd":"/w/app","tool_name":"Bash","tool_input":{"command":"cargo test"}}"#,
    );
    assert!(again.trim().is_empty(), "{again}");

    // Deny rules (Pro): refused whatever the gate, recorded as blocked, nobody asked.
    let cfg_file = dir.join("config.json");
    let mut c: serde_json::Value = std::fs::read_to_string(&cfg_file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    c["deny_patterns"] = serde_json::json!(["*git push --force*"]);
    std::fs::write(&cfg_file, c.to_string()).unwrap();
    locked().cfg.deny_patterns = vec!["*git push --force*".into()];
    let denied = hook(
        r#"{"hook_event_name":"PreToolUse","session_id":"s1abcdef","cwd":"/w/app","tool_name":"Bash","tool_input":{"command":"cd /w/app && git push --force origin main"}}"#,
    );
    assert!(
        denied.contains(r#""permissionDecision":"deny""#) && denied.contains("git push --force"),
        "{denied}"
    );
    wait_for("denied by rule", || {
        locked()
            .approvals
            .iter()
            .any(|x| x.blocked.as_deref() == Some("deny rule *git push --force*"))
    });
    assert_eq!(locked().pending_approvals().count(), 0);

    // File locks (Pro): a second Claude Code session can't edit a file the first one is changing.
    c["file_locks"] = serde_json::json!(true);
    std::fs::write(&cfg_file, c.to_string()).unwrap();
    locked().cfg.file_locks = true;
    let edit = |session: &str| {
        hook(&format!(
            r#"{{"hook_event_name":"PreToolUse","session_id":"{session}","cwd":"/w/app","tool_name":"Edit","tool_input":{{"file_path":"src/lib.rs","old_string":"a","new_string":"b"}}}}"#
        ))
    };
    let first = edit("s1abcdef");
    assert!(first.trim().is_empty(), "{first}");
    let second = edit("s2zzzzzz");
    assert!(
        second.contains(r#""permissionDecision":"deny""#) && second.contains("/w/app/src/lib.rs"),
        "{second}"
    );
    assert_eq!(locked().live_locks()[0].1.agent_id, "claude-s1abcdef");

    // Undo points (Pro): a prompt takes a snapshot; `acc undo rollback` puts the files back.
    let repo = dir.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        assert!(
            Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(args)
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@t")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@t")
                .status()
                .unwrap()
                .success()
        )
    };
    git(&["init", "-q"]);
    std::fs::write(repo.join("main.rs"), "fn main() {}\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "init"]);
    c["undo_points"] = serde_json::json!(true);
    std::fs::write(&cfg_file, c.to_string()).unwrap();
    hook(&format!(
        r#"{{"hook_event_name":"UserPromptSubmit","session_id":"s1abcdef","cwd":"{}","prompt":"rewrite main"}}"#,
        repo.display()
    ));
    std::fs::write(repo.join("main.rs"), "broken").unwrap();
    let rd = repo.display().to_string();
    let list = acc(&["undo", "list", "--dir", &rd]).output().unwrap();
    let list = String::from_utf8(list.stdout).unwrap();
    assert!(list.contains("before: rewrite main"), "{list}");
    let id = list.split_whitespace().next().unwrap().to_string();
    let dry = acc(&["undo", "rollback", &id, "--dir", &rd])
        .output()
        .unwrap();
    assert!(String::from_utf8(dry.stdout).unwrap().contains("main.rs"));
    assert_eq!(
        std::fs::read_to_string(repo.join("main.rs")).unwrap(),
        "broken"
    ); // not without --yes
    assert!(
        acc(&["undo", "rollback", &id, "--yes", "--dir", &rd])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("main.rs")).unwrap(),
        "fn main() {}\n"
    );

    // Session replay (Pro): the runs above can be listed and printed step by step.
    let list = acc(&["replay"]).output().unwrap();
    let list = String::from_utf8(list.stdout).unwrap();
    let id = list
        .split_whitespace()
        .find(|w| w.starts_with("claude-s1abcdef@"))
        .unwrap_or_else(|| panic!("{list}"))
        .to_string();
    let one = acc(&["replay", &id]).output().unwrap();
    let one = String::from_utf8(one.stdout).unwrap();
    assert!(one.contains("changed") || one.contains("denied"), "{one}");
    let _ = std::fs::remove_dir_all(&dir);
}
