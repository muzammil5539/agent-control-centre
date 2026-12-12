//! Daily digest (Pro): one message a day, sent to the user's webhooks, saying what the agents did,
//! what failed and what it cost. Built from `history.jsonl` and `usage.jsonl` in the data
//! directory, read as-is, so it needs no server and works with the HUD closed (`acc digest`).
use crate::store::{Entry, Notice, Severity, Spend};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default, Debug, PartialEq, Clone)]
pub struct Agent {
    pub name: String,
    pub finished: u32,
    pub failed: u32,
    pub cost_usd: f64,
    pub tokens: u64,
    /// The last failure message, if any.
    pub why: String,
}

#[derive(Default, Debug, PartialEq, Clone)]
pub struct Digest {
    pub since: u64,
    pub until: u64,
    /// Every agent that did something in the window, by id.
    pub agents: BTreeMap<String, Agent>,
    pub approved: u32,
    pub denied: u32,
    pub blocked: u32,
    pub expired: u32,
    pub held: u32,
    pub alerts: u32,
    pub conflicts: u32,
}

impl Digest {
    pub fn finished(&self) -> u32 {
        self.agents.values().map(|a| a.finished).sum()
    }
    pub fn failed(&self) -> u32 {
        self.agents.values().map(|a| a.failed).sum()
    }
    pub fn cost_usd(&self) -> f64 {
        self.agents.values().map(|a| a.cost_usd).sum()
    }
    pub fn tokens(&self) -> u64 {
        self.agents.values().map(|a| a.tokens).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }
}

fn agent<'a>(d: &'a mut Digest, id: &str, name: &str) -> &'a mut Agent {
    let a = d.agents.entry(id.to_string()).or_default();
    if !name.is_empty() {
        a.name = name.to_string();
    }
    a
}

/// Count what happened between `since` (inclusive) and `until` (exclusive).
pub fn build(history: &[Entry], spend: &[Spend], since: u64, until: u64) -> Digest {
    let mut d = Digest {
        since,
        until,
        ..Default::default()
    };
    for e in history.iter().filter(|e| e.ts >= since && e.ts < until) {
        if e.agent_id.starts_with("acc-test") {
            continue;
        }
        let a = agent(&mut d, &e.agent_id, &e.agent);
        match e.event.as_str() {
            "agent.completed" => a.finished += 1,
            "agent.failed" | "agent.stopped" => {
                a.failed += 1;
                a.why = e.message.chars().take(120).collect();
            }
            _ => {}
        }
        match e.event.as_str() {
            "approval.granted" | "approval.auto" => d.approved += 1,
            "approval.denied" => d.denied += 1,
            "approval.blocked" => d.blocked += 1,
            "approval.expired" => d.expired += 1,
            "control.auto_pause" | "control.auto_stop" | "control.auto_restart" => d.held += 1,
            "alert" => d.alerts += 1,
            "file.conflict" => d.conflicts += 1,
            _ => {}
        }
    }
    for s in spend.iter().filter(|s| s.ts >= since && s.ts < until) {
        let a = agent(&mut d, &s.agent_id, &s.agent);
        a.cost_usd += s.cost_usd;
        a.tokens += s.tokens;
    }
    d
}

pub(crate) fn read<T: serde::de::DeserializeOwned>(file: &Path) -> Vec<T> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Build a digest from the files in the data directory.
pub fn from_dir(dir: &Path, since: u64, until: u64) -> Digest {
    let history: Vec<Entry> = read(&dir.join("history.jsonl"));
    let spend: Vec<Spend> = read(&dir.join("usage.jsonl"));
    build(&history, &spend, since, until)
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub(crate) fn tokens(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

/// The digest as a notice. The title holds counts only, so a webhook that leaves details out
/// (the default) never sends agent names or failure messages.
pub fn notice(d: &Digest, label: &str) -> Notice {
    let n = d.agents.len() as u32;
    let mut title = format!(
        "Agent digest {label}: {}, {} finished, {} failed",
        plural(n, "agent", "agents"),
        d.finished(),
        d.failed()
    );
    if d.cost_usd() > 0.0 {
        title += &format!(", ${:.2} spent", d.cost_usd());
    }
    let mut lines = vec![];
    let mut by_cost: Vec<&Agent> = d.agents.values().collect();
    by_cost.sort_by(|a, b| {
        b.cost_usd
            .total_cmp(&a.cost_usd)
            .then(b.finished.cmp(&a.finished))
    });
    for a in by_cost.iter().take(8) {
        let mut l = format!("- {}: {} finished", a.name, a.finished);
        if a.failed > 0 {
            l += &format!(", {} failed", a.failed);
        }
        if a.cost_usd > 0.0 || a.tokens > 0 {
            l += &format!(", ${:.2} ({} tokens)", a.cost_usd, tokens(a.tokens));
        }
        lines.push(l);
    }
    if by_cost.len() > 8 {
        lines.push(format!("- and {} more", by_cost.len() - 8));
    }
    for a in d
        .agents
        .values()
        .filter(|a| a.failed > 0 && !a.why.is_empty())
    {
        lines.push(format!("{} failed: {}", a.name, a.why));
    }
    let decisions = d.approved + d.denied + d.blocked + d.expired;
    if decisions > 0 {
        lines.push(format!(
            "Approvals: {} approved, {} denied, {} blocked, {} expired",
            d.approved, d.denied, d.blocked, d.expired
        ));
    }
    let mut more = vec![];
    if d.held > 0 {
        more.push(plural(
            d.held,
            "agent held by a rule",
            "agents held by rules",
        ));
    }
    if d.alerts > 0 {
        more.push(plural(d.alerts, "alert", "alerts"));
    }
    if d.conflicts > 0 {
        more.push(plural(d.conflicts, "file conflict", "file conflicts"));
    }
    if !more.is_empty() {
        lines.push(more.join(", "));
    }
    if d.tokens() > 0 {
        lines.push(format!("Tokens: {}", tokens(d.tokens())));
    }
    Notice {
        agent_id: "acc-digest".into(),
        title,
        body: lines.join("\n"),
        severity: if d.failed() > 0 {
            Severity::Warning
        } else {
            Severity::Info
        },
    }
}

/// When the last digest went out, kept in `digest.json`.
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct Sent {
    pub ts: u64,
    /// The local day (days since 1970 in the user's time zone) it went out on.
    pub day: i64,
}

pub fn load_sent(dir: &Path) -> Sent {
    std::fs::read_to_string(dir.join("digest.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_sent(dir: &Path, s: &Sent) {
    let _ = std::fs::write(
        dir.join("digest.json"),
        serde_json::to_string(s).unwrap_or_default(),
    );
}

/// Local day number and hour from a UTC time and the user's offset from UTC in seconds.
pub fn local(ts: u64, offset: i64) -> (i64, u32) {
    let t = ts as i64 + offset;
    (t.div_euclid(86_400), (t.rem_euclid(86_400) / 3600) as u32)
}

/// The window the next digest covers, if one is due: once a day, at or after `hour` local time.
/// It starts where the last one ended (at most a week back) and ends now.
pub fn due(sent: &Sent, now: u64, offset: i64, hour: u32) -> Option<(u64, u64)> {
    let (day, h) = local(now, offset);
    if h < hour || sent.day >= day {
        return None;
    }
    let week = now.saturating_sub(7 * 86_400);
    let since = if sent.ts == 0 {
        now.saturating_sub(86_400)
    } else {
        sent.ts.max(week)
    };
    Some((since, now))
}

/// "for 2026-12-12": the local date the window ends on.
pub fn label(until: u64, offset: i64) -> String {
    let (day, _) = local(until, offset);
    format!(
        "for {}",
        &crate::audit::iso((day.max(0) as u64) * 86_400)[..10]
    )
}

/// What the HUD's once-a-day check did.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    NotDue,
    /// Nothing happened in the window, so nothing was sent.
    Quiet,
    Sent(usize),
    Failed(String),
}

/// Send the digest if one is due. Called by the HUD about once a minute. Whether it was sent
/// or failed, the day counts as done, so a broken webhook is not retried every minute.
pub fn run_due(dir: &Path, cfg: &crate::config::Config, now: u64, offset: i64) -> Outcome {
    if !cfg.digest || !crate::license::current().pro() {
        return Outcome::NotDue;
    }
    let sent = load_sent(dir);
    let Some((since, until)) = due(&sent, now, offset, cfg.digest_hour.min(23)) else {
        return Outcome::NotDue;
    };
    let d = from_dir(dir, since, until);
    let out = if d.is_empty() {
        Outcome::Quiet
    } else {
        match send(&cfg.webhooks, &notice(&d, &label(until, offset))) {
            Ok(n) => Outcome::Sent(n),
            Err(e) => Outcome::Failed(e),
        }
    };
    save_sent(
        dir,
        &Sent {
            ts: until,
            day: local(now, offset).0,
        },
    );
    out
}

/// The user's offset from UTC, in seconds, right now.
pub fn local_offset() -> i64 {
    use chrono::Offset;
    i64::from(chrono::Local::now().offset().fix().local_minus_utc())
}

/// Send the digest to every enabled webhook. Pro only; webhooks' severity filters don't apply,
/// since a digest is something the user turned on. Err lists what failed.
pub fn send(hooks: &[crate::webhook::Webhook], n: &Notice) -> Result<usize, String> {
    let targets: Vec<_> = hooks
        .iter()
        .filter(|w| w.enabled && crate::webhook::valid_url(&w.url))
        .collect();
    if targets.is_empty() {
        return Err("no webhook is set up: add one under Alerts first".into());
    }
    let errors: Vec<String> = targets
        .iter()
        .filter_map(|w| {
            crate::webhook::send(w, n)
                .err()
                .map(|e| format!("{}: {e}", crate::webhook::host_of(&w.url)))
        })
        .collect();
    if errors.is_empty() {
        Ok(targets.len())
    } else {
        Err(errors.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(ts: u64, id: &str, event: &str, msg: &str) -> Entry {
        Entry {
            ts,
            seq: 0,
            agent_id: id.into(),
            agent: id.to_uppercase(),
            event: event.into(),
            message: msg.into(),
        }
    }

    fn spend(ts: u64, id: &str, cost: f64, tokens: u64) -> Spend {
        Spend {
            ts,
            agent_id: id.into(),
            agent: id.to_uppercase(),
            workspace: String::new(),
            model: String::new(),
            tokens,
            cost_usd: cost,
        }
    }

    #[test]
    fn counts_runs_failures_decisions_and_spend_in_the_window() {
        let h = vec![
            e(5, "a", "agent.completed", ""), // before the window
            e(10, "a", "agent.completed", ""),
            e(11, "a", "agent.completed", ""),
            e(12, "b", "agent.failed", "tests failed: 3 of 40"),
            e(13, "b", "approval.granted", "rm -rf build"),
            e(14, "a", "approval.auto", "cargo test"),
            e(15, "a", "approval.blocked", "cat .env"),
            e(16, "b", "control.auto_pause", "over budget"),
            e(17, "a", "file.conflict", "src/x.rs"),
            e(18, "acc-test", "agent.completed", ""),
            e(30, "a", "agent.completed", ""), // after
        ];
        let s = vec![
            spend(10, "a", 1.25, 1000),
            spend(12, "b", 0.5, 500),
            spend(40, "a", 9.0, 1),
        ];
        let d = build(&h, &s, 10, 30);
        assert_eq!(d.agents.len(), 2);
        assert_eq!((d.finished(), d.failed()), (2, 1));
        assert_eq!((d.approved, d.blocked, d.held, d.conflicts), (2, 1, 1, 1));
        assert!((d.cost_usd() - 1.75).abs() < 1e-9 && d.tokens() == 1500);
        assert_eq!(d.agents["b"].why, "tests failed: 3 of 40");

        let n = notice(&d, "for Dec 12");
        assert_eq!(
            n.title,
            "Agent digest for Dec 12: 2 agents, 2 finished, 1 failed, $1.75 spent"
        );
        assert!(!n.title.contains("tests failed")); // names and messages only in the body
        assert!(n.body.contains("- A: 2 finished, $1.25 (1.0k tokens)"));
        assert!(n.body.contains("B failed: tests failed: 3 of 40"));
        assert!(
            n.body
                .contains("Approvals: 2 approved, 0 denied, 1 blocked, 0 expired")
        );
        assert_eq!(n.severity, Severity::Warning);
        assert!(build(&h, &s, 100, 200).is_empty());
        assert_eq!(label(20_000 * 86_400 + 3600, 0), "for 2024-10-04");
    }

    #[test]
    fn due_once_a_day_after_the_hour() {
        let day = 20_000 * 86_400; // midnight UTC
        let none = Sent::default();
        assert_eq!(due(&none, day + 17 * 3600, 0, 18), None); // 5 PM: not yet
        assert_eq!(
            due(&none, day + 18 * 3600, 0, 18),
            Some((day - 6 * 3600, day + 18 * 3600))
        );
        let sent = Sent {
            ts: day + 18 * 3600,
            day: 20_000,
        };
        assert_eq!(due(&sent, day + 23 * 3600, 0, 18), None); // already sent today
        let next = day + 86_400 + 19 * 3600;
        assert_eq!(due(&sent, next, 0, 18), Some((sent.ts, next)));
        // UTC+5: 1 PM UTC is 6 PM local
        assert_eq!(local(day + 13 * 3600, 5 * 3600), (20_000, 18));
        assert!(due(&none, day + 13 * 3600, 5 * 3600, 18).is_some());
        // a long gap covers a week at most
        let late = day + 30 * 86_400 + 19 * 3600;
        assert_eq!(due(&sent, late, 0, 18).unwrap().0, late - 7 * 86_400);
    }
}
