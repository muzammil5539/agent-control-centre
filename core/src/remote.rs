//! Pro: agents on other machines, over the user's own SSH. No server of ours is involved.
//!
//! For each machine the HUD keeps `ssh -N -R 127.0.0.1:7777:<this HUD's address> HOST` running,
//! so `acc` on that machine reaches this HUD at its usual address. Each machine gets its own token
//! (copied over SSH by "Set up"), and a machine token can do less than the local one: it can report
//! events, register, poll its own approvals and claim file locks, all under ids prefixed with the
//! machine's label. It can't read this machine's history, agents or export, or control anything.
//! See docs/decisions/0007-remote-machines-over-your-own-ssh.md.
use crate::config::DEFAULT_ADDR;
use crate::log;
use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remote {
    /// What you would type after `ssh`: an alias from ~/.ssh/config, `host` or `user@host`.
    pub host: String,
    /// This machine's own API token. Empty until "Set up" has copied one over.
    pub token: String,
    pub enabled: bool,
}

/// How a machine's tunnel is doing, for the Settings card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub up: bool,
    /// The last thing ssh said before it exited, or why it could not start.
    pub error: String,
    /// When the current tunnel came up (unix seconds), 0 when down.
    pub since: u64,
}

/// A host is passed to ssh as one argument after `--`, but it must still never look like an
/// option or carry spaces, quotes or shell characters.
pub fn valid_host(h: &str) -> bool {
    (1..=255).contains(&h.len())
        && !h.starts_with('-')
        && h.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-@:[]".contains(c))
}

/// The short name that tags this machine's agents: the part after `user@`, up to 24 characters.
pub fn label(host: &str) -> String {
    let h = host.rsplit('@').next().unwrap_or(host);
    let l: String = h
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || ".-".contains(*c))
        .take(24)
        .collect();
    if l.len() < 2 { "remote".into() } else { l }
}

/// A path or workspace already tagged with a machine label (`label:/home/...`). One-letter
/// prefixes are Windows drives, so a label is at least two characters.
pub fn scoped_path(p: &str) -> bool {
    p.split_once(":/").is_some_and(|(l, _)| {
        (2..=24).contains(&l.len())
            && l.chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
    })
}

fn scoped_ws(label: &str, w: &str) -> String {
    if w.is_empty() || scoped_path(w) {
        w.to_string()
    } else {
        format!("{label}:{w}")
    }
}

/// Tag everything in an event from a machine: its id, name, workspace and file path, so its agents,
/// conflicts and locks never mix with this machine's.
pub fn scope_event(label: &str, e: &mut crate::store::Event) {
    e.agent_id = scoped_id(label, &e.agent_id);
    e.name = e.name.take().map(|n| scoped_name(label, &n));
    let ws = e.workspace.clone().unwrap_or_default();
    if let Some(p) = e.path.take().filter(|p| !p.is_empty()) {
        let rooted = p.starts_with('/') || p.starts_with('\\') || p.get(1..2) == Some(":");
        let full = if rooted || ws.is_empty() || scoped_path(&p) {
            p
        } else {
            format!("{}/{p}", ws.trim_end_matches('/'))
        };
        e.path = Some(scoped_ws(label, &full));
    }
    e.workspace = e.workspace.take().map(|w| scoped_ws(label, &w));
}

/// Lock paths from a machine, tagged the same way as its file events.
pub fn scope_path(label: &str, p: &str) -> String {
    scoped_ws(label, p)
}

/// Agent ids from a machine live under `label:` so they never clash with this machine's.
pub fn scoped_id(label: &str, id: &str) -> String {
    let p = format!("{label}:");
    if id.starts_with(&p) {
        id.to_string()
    } else {
        format!("{p}{id}")
    }
}

/// Agent names from a machine end in ` @label`.
pub fn scoped_name(label: &str, name: &str) -> String {
    let tag = format!(" @{label}");
    if name.ends_with(&tag) {
        name.to_string()
    } else {
        format!("{name}{tag}")
    }
}

fn port(addr: &str) -> &str {
    addr.rsplit(':').next().unwrap_or("7777")
}

/// The ssh arguments for one tunnel. The remote end listens on loopback only, at the port `acc`
/// uses by default, and forwards to this HUD's address. The remote command just reads our stdin,
/// so the tunnel closes by itself when the HUD exits, however it exits.
pub fn tunnel_args(host: &str, local_addr: &str) -> Vec<String> {
    let remote_port = port(DEFAULT_ADDR);
    [
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ExitOnForwardFailure=yes",
        "-o",
        "ServerAliveInterval=15",
        "-o",
        "ServerAliveCountMax=3",
        "-o",
        "ConnectTimeout=15",
        "-R",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain([
        format!("127.0.0.1:{remote_port}:{local_addr}"),
        "--".into(),
        host.into(),
        "cat >/dev/null".into(),
    ])
    .collect()
}

/// Run on the machine by "Set up": saves the token (read from stdin, so it never shows in a process
/// list) where `acc` looks for it, owner-only, and says whether `acc` is installed there.
pub const SETUP_SCRIPT: &str = r#"sh -c 'umask 077; d="${ACC_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/agent-control-centre}"; mkdir -p "$d" && cat > "$d/token" && chmod 600 "$d/token" && echo saved; if command -v acc >/dev/null 2>&1; then echo acc-found; else echo acc-missing; fi'"#;

fn ssh() -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut c = Command::new("ssh");
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    c
}

/// A fresh token for one machine.
pub fn new_token() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("OS random source unavailable");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Copy `token` to the machine over SSH. Ok carries what the user should know next.
pub fn setup(host: &str, token: &str) -> Result<String, String> {
    if !valid_host(host) {
        return Err("that does not look like an SSH host".into());
    }
    let mut child = ssh()
        .args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=15", "--"])
        .arg(host)
        .arg(SETUP_SCRIPT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run ssh: {e}"))?;
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(token.as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("ssh failed: {e}"))?;
    let said = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() || !said.contains("saved") {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
        return Err(if last.is_empty() {
            format!("ssh {host} did not finish the setup")
        } else {
            crate::store::clip(last.trim().to_string(), 200)
        });
    }
    Ok(if said.contains("acc-missing") {
        format!("Token saved on {host}. Install acc there, then run `acc install-hooks` on {host}.")
    } else {
        format!("Token saved on {host}. If you haven't yet, run `acc install-hooks` on {host}.")
    })
}

struct Tunnel {
    child: Child,
    _stdin: Option<std::process::ChildStdin>, // held open: closing it ends the tunnel
    args: Vec<String>,
    started: Instant,
    since: u64,
    stderr: Arc<Mutex<String>>,
}

#[derive(Default)]
struct Retry {
    at: Option<Instant>,
    wait: u64,
}

/// Runs for the life of the HUD: keeps one tunnel per enabled, set-up machine while Pro is active.
pub fn run(store: Arc<Mutex<Store>>, wake: crate::procs::Wake, local_addr: String) {
    let mut tunnels: HashMap<String, Tunnel> = HashMap::new();
    let mut retry: HashMap<String, Retry> = HashMap::new();
    loop {
        let want: HashMap<String, Vec<String>> = {
            let s = store.lock().unwrap();
            if crate::license::current().pro() {
                s.cfg
                    .remotes
                    .iter()
                    .filter(|r| r.enabled && !r.token.is_empty() && valid_host(&r.host))
                    .map(|r| (r.host.clone(), tunnel_args(&r.host, &local_addr)))
                    .collect()
            } else {
                HashMap::new()
            }
        };
        let mut states: HashMap<String, State> = HashMap::new();
        // Stop tunnels that are no longer wanted or whose arguments changed.
        tunnels.retain(|host, t| {
            let keep = want.get(host) == Some(&t.args);
            if !keep {
                let _ = t.child.kill();
                let _ = t.child.wait();
            }
            keep
        });
        retry.retain(|h, _| want.contains_key(h));
        for (host, args) in &want {
            let r = retry.entry(host.clone()).or_default();
            if let Some(t) = tunnels.get_mut(host) {
                match t.child.try_wait() {
                    Ok(None) => {
                        // ssh exits quickly on a bad host, key or busy port; past a few seconds it's up.
                        let up = t.started.elapsed() >= Duration::from_secs(4);
                        if up && t.since == 0 {
                            t.since = crate::store::now_secs();
                            r.wait = 0;
                            log::info("remote machine connected", json!({"host": host}));
                        }
                        states.insert(
                            host.clone(),
                            State {
                                up,
                                since: t.since,
                                error: String::new(),
                            },
                        );
                        continue;
                    }
                    _ => {
                        let said = t.stderr.lock().unwrap().clone();
                        let error = if said.is_empty() {
                            "the SSH connection closed".to_string()
                        } else {
                            said
                        };
                        log::warn(
                            "remote machine disconnected",
                            json!({"host": host, "error": error}),
                        );
                        tunnels.remove(host);
                        r.wait = (r.wait * 2).clamp(5, 60);
                        r.at = Some(Instant::now() + Duration::from_secs(r.wait));
                        states.insert(
                            host.clone(),
                            State {
                                error,
                                ..State::default()
                            },
                        );
                        continue;
                    }
                }
            }
            if r.at.is_some_and(|at| Instant::now() < at) {
                let prev = store.lock().unwrap().remote_state.get(host).cloned();
                states.insert(host.clone(), prev.unwrap_or_default());
                continue;
            }
            match ssh()
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(mut child) => {
                    let stdin = child.stdin.take();
                    let stderr = Arc::new(Mutex::new(String::new()));
                    if let Some(e) = child.stderr.take() {
                        let last = stderr.clone();
                        std::thread::spawn(move || {
                            for l in BufReader::new(e).lines().map_while(Result::ok) {
                                if !l.trim().is_empty() {
                                    *last.lock().unwrap() =
                                        crate::store::clip(l.trim().to_string(), 200);
                                }
                            }
                        });
                    }
                    tunnels.insert(
                        host.clone(),
                        Tunnel {
                            child,
                            _stdin: stdin,
                            args: args.clone(),
                            started: Instant::now(),
                            since: 0,
                            stderr,
                        },
                    );
                    states.insert(host.clone(), State::default());
                }
                Err(e) => {
                    r.wait = 60;
                    r.at = Some(Instant::now() + Duration::from_secs(60));
                    states.insert(
                        host.clone(),
                        State {
                            error: format!("cannot run ssh: {e}"),
                            ..State::default()
                        },
                    );
                }
            }
        }
        {
            let mut s = store.lock().unwrap();
            if s.remote_state != states {
                s.remote_state = states;
                drop(s);
                wake();
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_labels_and_ids() {
        for ok in ["devbox", "me@10.0.0.5", "build.example.com", "u@[::1]"] {
            assert!(valid_host(ok), "{ok}");
        }
        for bad in ["", "-oProxyCommand=x", "a b", "a;b", "a'b", "$(x)", "a\nb"] {
            assert!(!valid_host(bad), "{bad:?}");
        }
        assert_eq!(label("me@build.example.com"), "build.example.com");
        assert_eq!(label("devbox"), "devbox");
        assert_eq!(label("u@[::1]"), "remote");
        assert!(scoped_path("devbox:/home/u") && !scoped_path("C:/x") && !scoped_path("/home/u"));
        let mut e = crate::store::Event {
            agent_id: "s1".into(),
            name: Some("Claude".into()),
            workspace: Some("/home/u/p".into()),
            path: Some("src/a.rs".into()),
            ..Default::default()
        };
        scope_event("devbox", &mut e);
        assert_eq!(e.agent_id, "devbox:s1");
        assert_eq!(e.workspace.as_deref(), Some("devbox:/home/u/p"));
        assert_eq!(e.path.as_deref(), Some("devbox:/home/u/p/src/a.rs"));
        assert_eq!(scoped_id("devbox", "s1"), "devbox:s1");
        assert_eq!(scoped_id("devbox", "devbox:s1"), "devbox:s1");
        assert_eq!(scoped_id("devbox", "other:s1"), "devbox:other:s1");
        assert_eq!(scoped_name("devbox", "Claude"), "Claude @devbox");
        assert_eq!(scoped_name("devbox", "Claude @devbox"), "Claude @devbox");
    }

    #[test]
    fn tunnel_listens_on_remote_loopback_and_ends_options() {
        let a = tunnel_args("devbox", "127.0.0.1:7788");
        assert!(a.contains(&"BatchMode=yes".to_string()));
        let r = a.iter().position(|x| x == "-R").unwrap();
        assert_eq!(a[r + 1], "127.0.0.1:7777:127.0.0.1:7788");
        assert_eq!(&a[a.len() - 3..], ["--", "devbox", "cat >/dev/null"]);
        assert!(!SETUP_SCRIPT[7..SETUP_SCRIPT.len() - 1].contains('\''));
        assert_eq!(new_token().len(), 64);
    }
}
