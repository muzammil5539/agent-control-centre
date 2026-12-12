//! Session replay (Pro): what one agent did in one run, step by step, from the history the HUD
//! already keeps. A run starts when the agent starts (or is handed a new prompt) and ends when it
//! finishes, fails or stops. Nothing new is recorded for this; it reads `history.jsonl`.
use crate::store::Entry;
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub ts: u64,
    pub event: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Run {
    /// `agent_id@start`, used to pick a run again.
    pub id: String,
    pub agent_id: String,
    pub agent: String,
    pub start: u64,
    pub end: u64,
    /// finished, failed or stopped; ended when the next run began without either; running.
    pub outcome: String,
    pub files: usize,
    pub approvals: usize,
    pub steps: Vec<Step>,
}

impl Run {
    /// The first thing the run was asked or set to do, for lists.
    pub fn title(&self) -> String {
        self.steps
            .iter()
            .find(|s| s.event == "agent.started" && !s.message.is_empty())
            .or(self.steps.first())
            .map(|s| s.message.clone())
            .unwrap_or_default()
    }
}

fn ends(event: &str) -> Option<&'static str> {
    match event {
        "agent.completed" => Some("finished"),
        "agent.failed" => Some("failed"),
        "agent.stopped" | "control.stopped" | "control.stop" => Some("stopped"),
        _ => None,
    }
}

/// Split history into runs, oldest first. Entries without an agent (and test agents) are left out.
pub fn runs(history: &[Entry], since: u64) -> Vec<Run> {
    let mut open: std::collections::HashMap<String, Run> = Default::default();
    let mut out = vec![];
    for e in history.iter().filter(|e| e.ts >= since) {
        if e.agent_id.is_empty() || e.agent_id.starts_with("acc-test") {
            continue;
        }
        // a new start while a run is open begins the next run (Claude Code: the next prompt)
        if e.event == "agent.started"
            && let Some(mut r) = open.remove(&e.agent_id)
        {
            r.outcome = "ended".into(); // no finish was reported before the next start
            out.push(r);
        }
        let r = open.entry(e.agent_id.clone()).or_insert_with(|| Run {
            id: format!("{}@{}", e.agent_id, e.ts),
            agent_id: e.agent_id.clone(),
            agent: e.agent.clone(),
            start: e.ts,
            end: e.ts,
            outcome: "running".into(),
            files: 0,
            approvals: 0,
            steps: vec![],
        });
        r.end = e.ts;
        r.files += usize::from(e.event == "file.changed");
        r.approvals += usize::from(e.event == "approval.required");
        r.steps.push(Step {
            ts: e.ts,
            event: e.event.clone(),
            message: e.message.clone(),
        });
        if let Some(o) = ends(&e.event) {
            let mut r = open.remove(&e.agent_id).unwrap();
            r.outcome = o.into();
            out.push(r);
        }
    }
    out.extend(open.into_values());
    out.sort_by(|a, b| a.start.cmp(&b.start).then(a.id.cmp(&b.id)));
    out
}

/// Runs from the data directory in the last `days` days, newest first.
pub fn from_dir(dir: &Path, days: u64, now: u64) -> Vec<Run> {
    let history: Vec<Entry> = crate::digest::read(&dir.join("history.jsonl"));
    let mut r = runs(&history, now.saturating_sub(days * 86_400));
    r.reverse();
    r
}

/// What a step was, in a few words.
pub fn verb(event: &str) -> &str {
    match event {
        "agent.started" => "started",
        "agent.progress" => "working on",
        "agent.waiting" => "waiting",
        "agent.completed" => "finished",
        "agent.failed" => "failed",
        "tool.started" => "running",
        "tool.completed" => "ran",
        "tool.failed" => "tool failed",
        "file.changed" => "changed",
        "file.conflict" => "conflict",
        "approval.required" => "asked",
        "approval.granted" => "approved",
        "approval.denied" => "denied",
        "approval.auto" => "auto-approved",
        "approval.blocked" => "blocked",
        "approval.expired" => "expired",
        "approval.phone" => "from phone",
        "lock.refused" => "lock refused",
        e => e,
    }
}

/// "+1:05" from the run's start.
pub fn offset(run: &Run, ts: u64) -> String {
    let d = ts.saturating_sub(run.start);
    if d >= 3600 {
        format!("+{}:{:02}:{:02}", d / 3600, d / 60 % 60, d % 60)
    } else {
        format!("+{}:{:02}", d / 60, d % 60)
    }
}

/// One run as text: a heading and a line per step.
pub fn text(run: &Run, tz: i64) -> String {
    let mut s = format!(
        "{} · {} · {} · {} steps, {} files changed, {} approvals\n",
        run.agent,
        crate::undo::when(run.start, tz),
        run.outcome,
        run.steps.len(),
        run.files,
        run.approvals
    );
    for st in &run.steps {
        s += &format!(
            "{:>9}  {:<14} {}\n",
            offset(run, st.ts),
            verb(&st.event),
            st.message
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(ts: u64, agent: &str, event: &str, msg: &str) -> Entry {
        Entry {
            ts,
            seq: ts,
            agent_id: agent.into(),
            agent: agent.to_uppercase(),
            event: event.into(),
            message: msg.into(),
        }
    }

    #[test]
    fn history_splits_into_runs_per_agent() {
        let h = vec![
            e(100, "a", "agent.started", "fix the bug"),
            e(101, "b", "agent.started", "write docs"),
            e(105, "a", "agent.progress", "Bash cargo test"),
            e(110, "a", "file.changed", "/w/src/lib.rs"),
            e(111, "a", "approval.required", "git push"),
            e(112, "a", "approval.granted", "git push"),
            e(170, "a", "agent.completed", "done"),
            e(200, "a", "agent.started", "next prompt"),
            e(201, "acc-test-1", "agent.started", "ignored"),
            e(205, "a", "agent.failed", "boom"),
            e(300, "", "alert", "no agent"),
        ];
        let r = runs(&h, 0);
        assert_eq!(r.len(), 3);
        assert_eq!(
            (
                r[0].id.as_str(),
                r[0].outcome.as_str(),
                r[0].files,
                r[0].approvals,
                r[0].steps.len()
            ),
            ("a@100", "finished", 1, 1, 6)
        );
        assert_eq!(r[0].title(), "fix the bug");
        assert_eq!(
            (r[1].agent_id.as_str(), r[1].outcome.as_str()),
            ("b", "running")
        );
        assert_eq!(
            (r[2].id.as_str(), r[2].outcome.as_str()),
            ("a@200", "failed")
        );
        let late = runs(&h, 180);
        assert_eq!(late.len(), 1, "{late:?}"); // only the second run of a
        let t = text(&r[0], 0);
        assert!(t.contains("+0:10  changed        /w/src/lib.rs"), "{t}");
        assert!(t.contains("+1:10  finished"), "{t}");
    }

    #[test]
    fn a_new_start_closes_an_open_run() {
        let h = vec![
            e(10, "a", "agent.started", "one"),
            e(20, "a", "agent.started", "two"),
        ];
        let r = runs(&h, 0);
        assert_eq!(r.len(), 2);
        assert_eq!(
            (r[0].outcome.as_str(), r[1].outcome.as_str()),
            ("ended", "running")
        );
        assert_eq!(offset(&r[0], 3_725), "+1:01:55");
    }
}
