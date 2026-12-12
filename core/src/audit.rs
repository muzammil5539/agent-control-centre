//! Audit export: every decision a person or a rule made about an agent, as CSV or JSON.
//!
//! The source is `history.jsonl` in the data directory. It is read as-is (never rewritten), so an
//! export can run while the HUD is open.

use crate::store::{Entry, risk};
use serde_json::{Value, json};
use std::path::Path;

/// Events that record a decision about what an agent may do.
pub fn is_audit_event(event: &str) -> bool {
    event.starts_with("approval.")
        || event.starts_with("question.")
        || event.starts_with("control.")
        || event == "file.conflict"
}

/// What the entry says was decided, in one word.
pub fn outcome(event: &str) -> &'static str {
    match event {
        "approval.required" => "asked",
        "approval.granted" => "approved",
        "approval.denied" => "denied",
        "approval.auto" => "auto-approved",
        "approval.phone" => "answered from phone",
        "approval.blocked" => "blocked",
        "approval.expired" => "expired",
        "approval.superseded" => "superseded",
        "file.conflict" => "conflict",
        e if e.starts_with("question.") => "answered",
        e if e.starts_with("control.") => "control",
        _ => "other",
    }
}

/// UTC timestamp as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn iso(ts: u64) -> String {
    let (days, secs) = ((ts / 86_400) as i64, ts % 86_400);
    // civil-from-days (Howard Hinnant), valid for every date this app will see
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// Audit rows from a history file, oldest first, keeping entries at or after `since`.
pub fn rows(history: &Path, since: u64) -> Vec<Entry> {
    std::fs::read_to_string(history)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Entry>(l).ok())
        .filter(|e| e.ts >= since && is_audit_event(&e.event))
        .collect()
}

fn risk_label(e: &Entry) -> &'static str {
    if e.event.starts_with("approval.") {
        match risk(&e.message) {
            crate::store::Risk::Low => "low",
            crate::store::Risk::Medium => "medium",
            crate::store::Risk::High => "high",
        }
    } else {
        ""
    }
}

pub(crate) fn csv_field(s: &str) -> String {
    // a leading = + - @ would run as a formula when the file is opened in a spreadsheet
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

pub fn to_csv(rows: &[Entry]) -> String {
    let mut out = String::from("time_utc,agent,agent_id,event,outcome,risk,detail\n");
    for e in rows {
        let cols = [
            iso(e.ts),
            e.agent.clone(),
            e.agent_id.clone(),
            e.event.clone(),
            outcome(&e.event).into(),
            risk_label(e).into(),
            e.message.clone(),
        ];
        let line: Vec<String> = cols.iter().map(|c| csv_field(c)).collect();
        out.push_str(&line.join(","));
        out.push('\n');
    }
    out
}

pub fn to_json(rows: &[Entry]) -> Value {
    rows.iter()
        .map(|e| {
            json!({
                "time_utc": iso(e.ts),
                "ts": e.ts,
                "agent": e.agent,
                "agent_id": e.agent_id,
                "event": e.event,
                "outcome": outcome(&e.event),
                "risk": risk_label(e),
                "detail": e.message,
            })
        })
        .collect()
}

/// The full audit log as CSV text.
pub fn csv() -> Result<String, String> {
    let data = crate::config::data_dir().ok_or("no data directory")?;
    Ok(to_csv(&rows(&data.join("history.jsonl"), 0)))
}

/// Write the full audit log as CSV into `dir` (the export folder from the settings when `None`).
pub fn export_to_file(dir: Option<&Path>) -> Result<std::path::PathBuf, String> {
    let dir = match dir {
        Some(d) => d.to_path_buf(),
        None => crate::config::Config::load()
            .0
            .export_folder()
            .ok_or("no data directory")?,
    };
    crate::config::write_export(
        &dir.join(crate::store::export_name("audit", "csv")),
        &csv()?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso(1_797_018_889), "2026-12-11T19:54:49Z");
    }

    #[test]
    fn exports_only_decisions_and_escapes_csv() {
        let dir = std::env::temp_dir().join(format!("acc-audit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("history.jsonl");
        let lines = [
            json!({"ts": 10, "agent_id": "a", "agent": "A", "event": "agent.progress", "message": "x"}),
            json!({"ts": 20, "agent_id": "a", "agent": "A", "event": "approval.granted", "message": "Bash: rm -rf build"}),
            json!({"ts": 30, "agent_id": "b", "agent": "B, Inc", "event": "approval.denied", "message": "=cmd \"quoted\""}),
            json!({"ts": 5, "agent_id": "b", "agent": "B", "event": "approval.auto", "message": "Read"}),
        ];
        let body: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(&f, body + "not json\n").unwrap();
        let r = rows(&f, 10);
        assert_eq!(r.len(), 2);
        let csv = to_csv(&r);
        let out: Vec<&str> = csv.lines().collect();
        assert_eq!(out.len(), 3);
        assert!(out[1].contains(",approved,high,"), "{}", out[1]);
        assert!(out[2].starts_with("1970-01-01T00:00:30Z,\"B, Inc\",b,approval.denied,denied,"));
        assert!(out[2].ends_with(",\"'=cmd \"\"quoted\"\"\""), "{}", out[2]);
        assert_eq!(to_json(&r)[1]["outcome"], "denied");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
