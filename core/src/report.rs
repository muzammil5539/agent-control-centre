//! Cost reports (Pro): what agents spent, by project, model, day and agent, with a forecast for
//! the month. Built from `usage.jsonl`, the spend ledger the store appends to. Nothing leaves the
//! machine.
use crate::store::Spend;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Row {
    pub key: String,
    pub cost_usd: f64,
    pub tokens: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    pub since: u64,
    pub until: u64,
    pub cost_usd: f64,
    pub tokens: u64,
    /// Highest cost first.
    pub by_project: Vec<Row>,
    pub by_model: Vec<Row>,
    pub by_agent: Vec<Row>,
    /// Oldest day first, local dates.
    pub by_day: Vec<Row>,
    /// This local month: "2026-12", spent so far, and that pace carried to the month's end.
    pub month: String,
    pub month_to_date: f64,
    pub forecast_month: f64,
}

pub const NO_PROJECT: &str = "(no folder)";
pub const NO_MODEL: &str = "(not reported)";

/// (year, month, day) for days since 1970-01-01.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn month_len(y: i64, m: u32) -> u32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn add(map: &mut BTreeMap<String, Row>, key: &str, sp: &Spend) {
    let r = map.entry(key.to_string()).or_insert_with(|| Row {
        key: key.to_string(),
        ..Default::default()
    });
    r.cost_usd += sp.cost_usd;
    r.tokens += sp.tokens;
}

fn ranked(map: BTreeMap<String, Row>) -> Vec<Row> {
    let mut v: Vec<Row> = map.into_values().collect();
    v.sort_by(|a, b| {
        b.cost_usd
            .total_cmp(&a.cost_usd)
            .then(b.tokens.cmp(&a.tokens))
    });
    v
}

/// The spend in [since, until), and the month the local time `now` falls in.
pub fn build(spend: &[Spend], since: u64, until: u64, now: u64, offset: i64) -> Report {
    let day_of = |ts: u64| (ts as i64 + offset).div_euclid(86_400);
    let (y, m, d) = civil(day_of(now));
    let month_start = day_of(now) - (d as i64 - 1);
    let mut r = Report {
        since,
        until,
        month: format!("{y}-{m:02}"),
        ..Default::default()
    };
    let (mut project, mut model, mut agent, mut day) = Default::default();
    for sp in spend.iter().filter(|s| !s.agent_id.starts_with("acc-test")) {
        if day_of(sp.ts) >= month_start && sp.ts <= now {
            r.month_to_date += sp.cost_usd;
        }
        if sp.ts < since || sp.ts >= until {
            continue;
        }
        r.cost_usd += sp.cost_usd;
        r.tokens += sp.tokens;
        let ws = sp.workspace.trim();
        add(
            &mut project,
            if ws.is_empty() { NO_PROJECT } else { ws },
            sp,
        );
        add(
            &mut model,
            if sp.model.is_empty() {
                NO_MODEL
            } else {
                &sp.model
            },
            sp,
        );
        add(&mut agent, &sp.agent, sp);
        let (dy, dm, dd) = civil(day_of(sp.ts));
        add(&mut day, &format!("{dy}-{dm:02}-{dd:02}"), sp);
    }
    r.by_project = ranked(project);
    r.by_model = ranked(model);
    r.by_agent = ranked(agent);
    r.by_day = day.into_values().collect(); // keys sort by date
    // at least a day's worth of time, so one costly morning doesn't project a huge month
    let elapsed = ((now as i64 + offset) - month_start * 86_400).max(86_400) as f64 / 86_400.0;
    r.forecast_month = r.month_to_date / elapsed * month_len(y, m) as f64;
    r
}

/// A report on the last `days` days from the data directory.
pub fn from_dir(dir: &Path, days: u64, now: u64, offset: i64) -> Report {
    let spend: Vec<Spend> = crate::digest::read(&dir.join("usage.jsonl"));
    build(
        &spend,
        now.saturating_sub(days * 86_400),
        now + 1,
        now,
        offset,
    )
}

fn date(ts: u64, offset: i64) -> String {
    let (y, m, d) = civil((ts as i64 + offset).div_euclid(86_400));
    format!("{y}-{m:02}-{d:02}")
}

fn share(part: f64, whole: f64) -> String {
    if whole > 0.0 {
        format!("{:>3.0}%", part / whole * 100.0)
    } else {
        "   -".into()
    }
}

/// A plain-text report for the terminal.
pub fn text(r: &Report, offset: i64) -> String {
    let tok = crate::digest::tokens;
    let mut out = format!(
        "Spend {} to {}: ${:.2}, {} tokens\n",
        date(r.since, offset),
        date(r.until.saturating_sub(1), offset),
        r.cost_usd,
        tok(r.tokens)
    );
    out += &format!(
        "This month ({}): ${:.2} so far, on pace for ${:.2}\n",
        r.month, r.month_to_date, r.forecast_month
    );
    for (title, rows) in [
        ("By project", &r.by_project),
        ("By model", &r.by_model),
        ("By agent", &r.by_agent),
        ("By day", &r.by_day),
    ] {
        if rows.is_empty() {
            continue;
        }
        out += &format!("\n{title}\n");
        for row in rows.iter().take(if title == "By day" { 366 } else { 15 }) {
            out += &format!(
                "  {:>10} {} {:>7}  {}\n",
                format!("${:.2}", row.cost_usd),
                share(row.cost_usd, r.cost_usd),
                tok(row.tokens),
                row.key
            );
        }
    }
    out
}

/// Every group as one CSV: group,key,cost_usd,tokens.
pub fn csv(r: &Report) -> String {
    let mut out = String::from("group,key,cost_usd,tokens\n");
    for (group, rows) in [
        ("project", &r.by_project),
        ("model", &r.by_model),
        ("agent", &r.by_agent),
        ("day", &r.by_day),
    ] {
        for row in rows {
            out += &format!(
                "{group},{},{:.4},{}\n",
                crate::audit::csv_field(&row.key),
                row.cost_usd,
                row.tokens
            );
        }
    }
    out
}

/// Write the CSV to the exports folder in the data directory, like the audit export.
pub fn export_to_file(r: &Report) -> Result<std::path::PathBuf, String> {
    let data = crate::config::data_dir().ok_or("no data directory")?;
    let dir = data.join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("costs-{}.csv", crate::store::now_secs()));
    std::fs::write(&file, csv(r)).map_err(|e| e.to_string())?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp(ts: u64, ws: &str, model: &str, agent: &str, cost: f64, tokens: u64) -> Spend {
        Spend {
            ts,
            agent_id: format!("id-{agent}"),
            agent: agent.into(),
            workspace: ws.into(),
            model: model.into(),
            tokens,
            cost_usd: cost,
        }
    }

    #[test]
    fn dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_798), (2026, 12, 11));
        assert_eq!(month_len(2028, 2), 29);
        assert_eq!(month_len(2100, 2), 28);
    }

    #[test]
    fn groups_ranks_and_forecasts() {
        let day = 86_400;
        let dec1 = 20_788 * day; // 2026-12-01 UTC
        let now = dec1 + 9 * day + 12 * 3600; // 10 Dec, noon
        let spend = vec![
            sp(dec1 - day, "/w/old", "claude-opus-5-5", "a", 100.0, 1), // November
            sp(dec1 + 3600, "/w/app", "claude-opus-5-5", "a", 3.0, 3000),
            sp(dec1 + 5 * day, "/w/app", "claude-haiku-5-5", "b", 1.0, 9000),
            sp(dec1 + 9 * day, "", "", "c", 0.5, 10),
            Spend {
                agent_id: "acc-test-1".into(),
                ..sp(dec1 + day, "/w/app", "x", "t", 50.0, 1)
            },
        ];
        let r = build(&spend, dec1, now + 1, now, 0);
        assert_eq!((r.cost_usd, r.tokens), (4.5, 12_010));
        assert_eq!(r.by_project[0].key, "/w/app");
        assert_eq!(r.by_project[0].cost_usd, 4.0);
        assert_eq!(r.by_project[1].key, NO_PROJECT);
        assert_eq!(r.by_model[0].key, "claude-opus-5-5");
        assert!(r.by_model.iter().any(|m| m.key == NO_MODEL));
        assert_eq!(r.by_day[0].key, "2026-12-01");
        assert_eq!(r.by_day.len(), 3);
        assert_eq!(r.month, "2026-12");
        assert_eq!(r.month_to_date, 4.5);
        assert!((r.forecast_month - 4.5 / 9.5 * 31.0).abs() < 1e-9);
        let t = text(&r, 0);
        assert!(t.contains("$4.50") && t.contains("By project") && t.contains("/w/app"));
        let c = csv(&r);
        assert!(c.starts_with("group,key,cost_usd,tokens\n"));
        assert!(c.contains("project,/w/app,4.0000,12000"));
        assert!(c.contains("day,2026-12-10,0.5000,10"));
    }

    #[test]
    fn a_local_offset_moves_the_day() {
        let ts = 20_797 * 86_400 + 22 * 3600; // 10 Dec 22:00 UTC
        let r = build(&[sp(ts, "/w", "m", "a", 1.0, 1)], 0, u64::MAX, ts, 5 * 3600);
        assert_eq!(r.by_day[0].key, "2026-12-11");
    }
}
