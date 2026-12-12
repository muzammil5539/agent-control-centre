//! Settings panels for Pro features. Kept apart from the main layout so each one is a single
//! call from `ui.rs`.
use super::{ACCENT, AMBER, DANGER, DIM, FG, Kind, button, dim, dim_mono, section, well};
use acc_core::config::Config;
use acc_core::store::Agent;
use eframe::egui::{self, RichText};

/// Protected files: paths no agent may read or change, even after a mistaken Approve.
pub fn protected_files(ui: &mut egui::Ui, cfg: &mut Config, pro: bool) {
    section(ui, "PROTECTED FILES (PRO)", DIM);
    dim(
        ui,
        "Agents can't read or change these, even if you click Approve by mistake. * matches anything; \
         a name without / matches in any folder; ! makes an exception. This app's own folder is always protected.",
    );
    let mut drop = None;
    for (i, p) in cfg.protected_paths.iter().enumerate() {
        ui.horizontal(|ui| {
            if button(ui, "Remove", Kind::Ghost).clicked() {
                drop = Some(i);
            }
            dim_mono(ui, p);
        });
    }
    if let Some(i) = drop {
        cfg.protected_paths.remove(i);
    }
    let id = ui.scope_id().with("protected-new");
    let mut new: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut new)
                .hint_text("~/work/secrets/*")
                .desired_width(220.0)
                .font(egui::TextStyle::Monospace),
        );
        if button(ui, "Protect", Kind::Ghost).clicked() && !new.trim().is_empty() {
            cfg.protected_paths
                .push(std::mem::take(&mut new).trim().to_string());
        }
        if button(ui, "Restore defaults", Kind::Ghost).clicked() {
            cfg.protected_paths = acc_core::protect::defaults();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, new));
    if !pro {
        ui.label(
            RichText::new("Protected files are off until a Pro licence is active.")
                .size(12.0)
                .color(AMBER),
        );
    }
}

/// On an agent card: why a Pro rule is holding it, with a button to let it continue.
/// Returns true when the button was clicked.
pub fn hold_note(ui: &mut egui::Ui, a: &Agent) -> bool {
    let Some(why) = &a.hold else { return false };
    let mut go = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!("Held: {why}"))
                .size(12.0)
                .color(AMBER),
        );
        go = button(ui, "Let it continue", Kind::Ghost)
            .on_hover_text("Its tool calls and requests are denied until you do")
            .clicked();
    });
    go
}

/// Diff in the approval: the lines a file edit changes, added in green and removed in red.
pub fn diff_view(ui: &mut egui::Ui, diff: &str) {
    egui::CollapsingHeader::new(RichText::new("Changes").size(12.0).color(DIM))
        .id_salt(("diff", diff.len(), diff.lines().next().unwrap_or("")))
        .default_open(true)
        .show(ui, |ui| {
            well(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for l in diff.lines() {
                            let color = match l.chars().next() {
                                Some('+') => ACCENT,
                                Some('-') => DANGER,
                                Some('(') => AMBER,
                                _ => DIM,
                            };
                            let color = if l.starts_with("  ") {
                                FG.gamma_multiply(0.7)
                            } else {
                                color
                            };
                            ui.label(RichText::new(l).monospace().size(11.5).color(color));
                        }
                    });
            });
        });
}

/// What the Decisions list says about a request denied before anyone was asked.
pub fn blocked_label(why: Option<&str>) -> &'static str {
    match why {
        Some(w) if w.starts_with("deny rule") => "denied by rule",
        Some(w) if w.starts_with("held") => "blocked: agent held",
        _ => "blocked: protected file",
    }
}

/// Deny rules: requests refused before anyone is asked, whatever the gate.
pub fn deny_rules(ui: &mut egui::Ui, cfg: &mut Config, pro: bool) {
    section(ui, "DENY RULES (PRO)", DIM);
    dim(
        ui,
        "Requests that match are refused at once, without asking you, even when the gate is off or the HUD is \
         closed. A deny rule wins over an allow rule. Start with * to catch a command after cd or &&.",
    );
    let mut drop = None;
    for (i, p) in cfg.deny_patterns.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Remove", Kind::Ghost).clicked() {
                drop = Some(i);
            }
            dim_mono(ui, p);
        });
    }
    if let Some(i) = drop {
        cfg.deny_patterns.remove(i);
    }
    let id = ui.scope_id().with("deny-new");
    let mut new: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut new)
                .hint_text("*git push --force*")
                .desired_width(220.0)
                .font(egui::TextStyle::Monospace),
        );
        if button(ui, "Add deny rule", Kind::Ghost).clicked() && !new.trim().is_empty() {
            cfg.deny_patterns
                .push(std::mem::take(&mut new).trim().to_string());
        }
    });
    ui.data_mut(|d| d.insert_temp(id, new));
    if !pro && !cfg.deny_patterns.is_empty() {
        ui.label(
            RichText::new("Deny rules are off until a Pro licence is active.")
                .size(12.0)
                .color(AMBER),
        );
    }
}

/// Rule packs: ready-made allow and deny rules, added in one click.
pub fn rule_packs(ui: &mut egui::Ui, cfg: &mut Config, pro: bool) {
    section(ui, "RULE PACKS (PRO)", DIM);
    for p in &acc_core::rules::PACKS {
        ui.horizontal_wrapped(|ui| {
            let have = acc_core::rules::has_pack(p, &cfg.allow_patterns, &cfg.deny_patterns);
            if have {
                ui.label(RichText::new("Added").size(12.0).color(DIM));
            } else if ui
                .add_enabled(pro, egui::Button::new("Add"))
                .on_disabled_hover_text("Rule packs need a Pro licence")
                .clicked()
            {
                acc_core::rules::add_pack(p, &mut cfg.allow_patterns, &mut cfg.deny_patterns);
            }
            ui.label(RichText::new(p.name).size(12.5).color(FG));
            dim(ui, p.about);
        });
    }
    dim(
        ui,
        "Packs add rules to the lists above, where you can remove any of them. Allow rules never approve \
         high-risk actions or a command chained with &&, ; or |.",
    );
}

/// Budget caps and stuck agents: what happens past a limit.
pub fn automatic_actions(ui: &mut egui::Ui, cfg: &mut Config, pro: bool) {
    section(ui, "AUTOMATIC ACTIONS (PRO)", DIM);
    num_row(ui, "tokens an agent may use (0 = off)", |ui| {
        ui.add(
            egui::DragValue::new(&mut cfg.budget_tokens)
                .range(0..=u64::MAX)
                .speed(1000.0),
        )
    });
    action_box(
        ui,
        "Past its budget (USD or tokens)",
        &mut cfg.budget_action,
        &["alert", "pause", "stop"],
    );
    num_row(
        ui,
        "minutes without progress before an agent counts as stuck (0 = off)",
        |ui| ui.add(egui::DragValue::new(&mut cfg.stuck_mins).range(0..=10_000)),
    );
    action_box(
        ui,
        "When an agent is stuck",
        &mut cfg.stuck_action,
        &["alert", "pause", "stop", "restart"],
    );
    dim(
        ui,
        "Pause and stop hold the agent: its tool calls and approval requests are denied until you let it \
         continue, and its process is paused or stopped when the HUD can reach it. Restart works for agents \
         launched from the HUD. Alerts are free; the actions need Pro.",
    );
    if !pro && (cfg.budget_action != "alert" || cfg.stuck_action != "alert") {
        ui.label(
            RichText::new("Automatic actions are off until a Pro licence is active. You still get the alerts.")
                .size(12.0)
                .color(AMBER),
        );
    }
}

/// Daily digest: one summary a day to the webhooks above.
pub fn daily_digest(ui: &mut egui::Ui, cfg: &mut Config, pro: bool) {
    section(ui, "DAILY DIGEST (PRO)", DIM);
    ui.horizontal(|ui| {
        ui.checkbox(
            &mut cfg.digest,
            "Send a summary of the day to my webhooks at",
        );
        ui.add(
            egui::DragValue::new(&mut cfg.digest_hour)
                .range(0..=23)
                .suffix(":00"),
        );
    });
    dim(
        ui,
        "What ran, what failed, approvals and what it cost, once a day while the HUD is open (or later the \
         same day if it was closed). Quiet days send nothing. Agent names and failure messages are sent only \
         to webhooks with details turned on. `acc digest` prints it in a terminal.",
    );
    let id = ui.scope_id().with("digest-msg");
    let mut msg: Option<Result<String, String>> =
        ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    if button(ui, "Send today's digest now", Kind::Ghost).clicked() {
        msg = Some(if !pro {
            Err("The daily digest needs a Pro licence.".into())
        } else if let Some(dir) = acc_core::config::data_dir() {
            // one short round of requests, like Send test: at most the webhook timeout
            let now = acc_core::store::now_secs();
            let offset = acc_core::digest::local_offset();
            let d = acc_core::digest::from_dir(&dir, now.saturating_sub(86_400), now + 1);
            let n = acc_core::digest::notice(&d, &acc_core::digest::label(now, offset));
            acc_core::digest::send(&cfg.webhooks, &n).map(|k| {
                format!(
                    "Digest sent to {k} webhook{}.",
                    if k == 1 { "" } else { "s" }
                )
            })
        } else {
            Err("No data folder, so there is no history to sum up.".into())
        });
    }
    match &msg {
        Some(Ok(m)) => dim(ui, m.clone()),
        Some(Err(e)) => {
            ui.label(RichText::new(e).size(12.0).color(DANGER));
        }
        None => {}
    }
    ui.data_mut(|d| d.insert_temp(id, msg));
    if !pro && cfg.digest {
        ui.label(
            RichText::new("The digest is off until a Pro licence is active.")
                .size(12.0)
                .color(AMBER),
        );
    }
}

/// Scheduled agents: commands the HUD starts at set times through the launch queue.
pub fn schedules(ui: &mut egui::Ui, cfg: &mut Config, pro: bool) {
    use acc_core::schedule::{DAYS, Schedule, parse_time};
    section(ui, "SCHEDULED AGENTS (PRO)", DIM);
    dim(
        ui,
        "Start a command at set times while the HUD is open. Runs go through the launch queue, so the \
         parallel limit still applies. Times missed while the HUD was closed are skipped.",
    );
    let mut remove = None;
    for (i, sc) in cfg.schedules.iter_mut().enumerate() {
        well(ui, |ui| {
            ui.horizontal(|ui| {
                let label = RichText::new(sc.label()).color(FG).strong();
                ui.checkbox(&mut sc.enabled, label);
                if button(ui, "Remove", Kind::Ghost).clicked() {
                    remove = Some(i);
                }
            });
            dim_mono(ui, sc.cmd.clone());
            let mut line = sc.describe();
            if !sc.dir.trim().is_empty() {
                line.push_str(&format!(" in {}", sc.dir.trim()));
            }
            dim(ui, line);
        });
    }
    if let Some(i) = remove {
        cfg.schedules.remove(i);
    }

    let id = ui.scope_id().with("new-schedule");
    let (mut draft, mut err): (Schedule, Option<String>) =
        ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    egui::CollapsingHeader::new("Add a schedule")
        .id_salt(id.with("open"))
        .show(ui, |ui| {
            for (label, value, hint) in [
                ("Name", &mut draft.name, "e.g. Nightly tests"),
                (
                    "Command",
                    &mut draft.cmd,
                    "e.g. claude -p \"run the tests\"",
                ),
                (
                    "Working directory (optional)",
                    &mut draft.dir,
                    "where it runs",
                ),
            ] {
                dim(ui, label);
                ui.add(
                    egui::TextEdit::singleline(value)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY),
                );
            }
            ui.horizontal(|ui| {
                ui.radio_value(&mut draft.every_mins, 0, "At");
                ui.add_enabled(
                    draft.every_mins == 0,
                    egui::TextEdit::singleline(&mut draft.time)
                        .hint_text("09:00")
                        .desired_width(48.0),
                );
                if ui.radio(draft.every_mins > 0, "Every").clicked() && draft.every_mins == 0 {
                    draft.every_mins = 60;
                }
                if draft.every_mins > 0 {
                    ui.add(
                        egui::DragValue::new(&mut draft.every_mins)
                            .range(5..=1440)
                            .suffix(" min"),
                    );
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (d, name) in DAYS.iter().enumerate() {
                    let d = d as u8;
                    let mut on = draft.days.contains(&d);
                    if ui.checkbox(&mut on, *name).changed() {
                        draft.days.retain(|x| *x != d);
                        if on {
                            draft.days.push(d);
                            draft.days.sort();
                        }
                    }
                }
            });
            dim(ui, "No days ticked means every day.");
            ui.checkbox(
                &mut draft.skip_if_running,
                "Skip a run if the last one is still going",
            );
            if button(ui, "Add schedule", Kind::Primary).clicked() {
                err = if draft.cmd.trim().is_empty() {
                    Some("Enter a command to run.".into())
                } else if draft.every_mins == 0 && parse_time(&draft.time).is_none() {
                    Some("Enter the time as HH:MM, for example 09:00.".into())
                } else if !draft.dir.trim().is_empty()
                    && !std::path::Path::new(draft.dir.trim()).is_dir()
                {
                    Some(format!(
                        "Working directory does not exist: {}",
                        draft.dir.trim()
                    ))
                } else {
                    cfg.schedules.push(Schedule {
                        enabled: true,
                        ..draft.clone()
                    });
                    draft = Schedule::default();
                    None
                };
            }
            if let Some(e) = &err {
                ui.label(RichText::new(e).size(12.0).color(DANGER));
            }
        });
    ui.data_mut(|d| d.insert_temp(id, (draft, err)));
    if !pro && !cfg.schedules.is_empty() {
        ui.label(
            RichText::new("Schedules don't run until a Pro licence is active.")
                .size(12.0)
                .color(AMBER),
        );
    }
}

/// Cost report: what agents spent, by project and model, and where the month is heading.
/// Returns the report as CSV when Export is pressed; the window saves it like the other exports.
pub fn cost_report(ui: &mut egui::Ui, pro: bool) -> Option<String> {
    use acc_core::report::{self, Report};
    section(ui, "COST REPORT (PRO)", DIM);
    if !pro {
        dim(
            ui,
            "Spend by project, model, agent and day, with a forecast for the month. Part of Pro.",
        );
        return None;
    }
    let Some(dir) = acc_core::config::data_dir() else {
        dim(ui, "No data folder, so there is no spend to report.");
        return None;
    };
    let id = ui.scope_id().with("cost-report");
    type Cached = (u64, f64, Option<Report>);
    let (mut days, mut at, mut cached): Cached =
        ui.data_mut(|d| d.get_temp(id).unwrap_or((30, 0.0, None)));
    ui.horizontal(|ui| {
        for d in [7u64, 30, 90] {
            if ui
                .selectable_label(days == d, format!("{d} days"))
                .clicked()
            {
                days = d;
                cached = None;
            }
        }
    });
    let now = ui.input(|i| i.time);
    if cached.is_none() || now - at > 30.0 {
        let offset = acc_core::digest::local_offset();
        cached = Some(report::from_dir(
            &dir,
            days,
            acc_core::store::now_secs(),
            offset,
        ));
        at = now;
    }
    let r = cached.clone().unwrap_or_default();
    ui.label(
        RichText::new(format!("${:.2} in the last {days} days", r.cost_usd))
            .color(FG)
            .strong(),
    );
    dim(
        ui,
        format!(
            "This month: ${:.2} so far, on pace for ${:.2}.",
            r.month_to_date, r.forecast_month
        ),
    );
    for (title, rows) in [("By project", &r.by_project), ("By model", &r.by_model)] {
        if rows.is_empty() {
            continue;
        }
        dim(ui, title);
        well(ui, |ui| {
            for row in rows.iter().take(5) {
                ui.horizontal(|ui| {
                    let share = if r.cost_usd > 0.0 {
                        (row.cost_usd / r.cost_usd) as f32
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(share)
                            .desired_width(60.0)
                            .fill(ACCENT),
                    );
                    ui.label(RichText::new(format!("${:.2}", row.cost_usd)).color(FG));
                    dim_mono(ui, row.key.clone());
                });
            }
        });
    }
    if r.cost_usd == 0.0 {
        dim(
            ui,
            "No spend yet. Claude Code sessions report it through the hook; other agents send \
             tokens and cost_usd with their events.",
        );
    }
    let csv = button(ui, "Export cost report (CSV)", Kind::Ghost)
        .clicked()
        .then(|| report::csv(&r));
    dim(ui, "`acc report` prints the full report in a terminal.");
    ui.data_mut(|d| d.insert_temp(id, (days, at, cached)));
    csv
}

/// File locks: one agent at a time per file.
pub fn file_locks(
    ui: &mut egui::Ui,
    cfg: &mut Config,
    locks: &[(String, acc_core::store::Lock)],
    pro: bool,
) {
    section(ui, "FILE LOCKS (PRO)", DIM);
    ui.horizontal(|ui| {
        ui.checkbox(&mut cfg.file_locks, "One agent at a time per file, for");
        ui.add(
            egui::DragValue::new(&mut cfg.lock_mins)
                .range(1..=240)
                .suffix(" min"),
        );
    });
    dim(
        ui,
        "When an agent edits a file, another agent's edit to it is refused until the first one finishes or \
         leaves the file alone this long. Claude Code edits are checked through the hook; other agents hold \
         a file when they report file.changed, and can ask with POST /locks.",
    );
    if !locks.is_empty() {
        well(ui, |ui| {
            for (path, l) in locks.iter().take(8) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&l.agent).color(FG));
                    dim_mono(ui, path.clone());
                });
            }
        });
    }
    if !pro && cfg.file_locks {
        ui.label(
            RichText::new("File locks are off until a Pro licence is active.")
                .size(12.0)
                .color(AMBER),
        );
    }
}

/// Queue options on the Launch tab: run after another task, retry on failure, wait for idle CPU.
pub fn queue_options(ui: &mut egui::Ui, spec: &mut acc_core::procs::Spec, pro: bool) {
    egui::CollapsingHeader::new("Queue options (Pro)")
        .id_salt("queue-options")
        .show(ui, |ui| {
            if !pro {
                dim(ui, "Run after another task, retry on failure and wait for an idle CPU are part of Pro.");
                return;
            }
            dim(ui, "Run after (name of another queued task)");
            ui.add(
                egui::TextEdit::singleline(&mut spec.after)
                    .hint_text("e.g. Build")
                    .desired_width(f32::INFINITY),
            );
            num_row(ui, "retries if it fails", |ui| {
                ui.add(egui::DragValue::new(&mut spec.retries).range(0..=10))
            });
            num_row(ui, "% CPU: start only below this (0 = any time)", |ui| {
                ui.add(egui::DragValue::new(&mut spec.idle_below).range(0.0..=95.0))
            });
            dim(ui, "A task that runs after another is skipped if that one fails.");
        });
}

/// One line under a queued task saying what it waits for and how often it will retry.
pub fn queue_note(ui: &mut egui::Ui, spec: &acc_core::procs::Spec, waiting: Option<String>) {
    let mut parts = vec![];
    if let Some(w) = waiting {
        parts.push(w);
    }
    if spec.retries > 0 {
        parts.push(format!(
            "retries {} time{} if it fails",
            spec.retries,
            if spec.retries == 1 { "" } else { "s" }
        ));
    }
    if !parts.is_empty() {
        ui.label(RichText::new(parts.join(" · ")).size(12.0).color(AMBER));
    }
}

fn num_row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> egui::Response) {
    ui.horizontal_wrapped(|ui| {
        add(ui);
        ui.label(RichText::new(label).size(12.0));
    });
}

fn action_box(ui: &mut egui::Ui, label: &str, value: &mut String, options: &[&str]) {
    egui::ComboBox::from_label(label)
        .selected_text(value.as_str())
        .show_ui(ui, |ui| {
            for o in options {
                ui.selectable_value(value, o.to_string(), *o);
            }
        });
}

/// Undo points: git snapshots of each workspace before an agent works on it, with a rollback.
pub fn undo_points(ui: &mut egui::Ui, cfg: &mut Config, workspaces: &[String], pro: bool) {
    use acc_core::undo::{self, Point};
    section(ui, "UNDO POINTS (PRO)", DIM);
    ui.checkbox(
        &mut cfg.undo_points,
        "Snapshot the files before each Claude Code prompt and each launch",
    );
    dim(
        ui,
        "Works in git repositories. A snapshot keeps untracked files too and never touches your \
         branches, index or commits. Rolling back puts the files back as they were and takes a \
         snapshot first, so a rollback can be undone. Commits the agent made stay in history.",
    );
    if !pro {
        if cfg.undo_points {
            ui.label(
                RichText::new("Undo points are off until a Pro licence is active.")
                    .size(12.0)
                    .color(AMBER),
            );
        }
        return;
    }
    let id = ui.scope_id().with("undo-points");
    // (when read, repos with their newest points, the point waiting for a second click and its
    // file count, the last result)
    type Cached = (
        f64,
        Vec<(String, Vec<Point>)>,
        Option<(String, usize)>,
        Option<Result<String, String>>,
    );
    let (mut at, mut repos, mut confirm, mut msg): Cached =
        ui.data_mut(|d| d.get_temp(id).unwrap_or((-1e9, vec![], None, None)));
    let now = ui.input(|i| i.time);
    if now - at > 15.0 {
        let mut roots: Vec<String> = workspaces
            .iter()
            .filter_map(|w| undo::root(std::path::Path::new(w)))
            .map(|r| r.display().to_string())
            .collect();
        roots.sort();
        roots.dedup();
        repos = roots
            .into_iter()
            .map(|r| {
                let pts = undo::list(std::path::Path::new(&r));
                (r, pts.into_iter().take(5).collect())
            })
            .filter(|(_, p): &(String, Vec<Point>)| !p.is_empty())
            .collect();
        at = now;
    }
    if repos.is_empty() {
        dim(
            ui,
            "No undo points yet. They show here for the workspaces of your agents.",
        );
    }
    let offset = acc_core::digest::local_offset();
    for (root, pts) in &repos {
        dim_mono(ui, root.clone());
        well(ui, |ui| {
            for p in pts {
                ui.horizontal(|ui| {
                    dim_mono(ui, undo::when(p.ts, offset));
                    ui.label(RichText::new(&p.label).color(FG));
                    let waiting = confirm.as_ref().filter(|(s, _)| *s == p.sha).map(|c| c.1);
                    match waiting {
                        Some(n) => {
                            if button(ui, &format!("Roll back {n} files"), Kind::Danger).clicked() {
                                msg = Some(
                                    undo::rollback(std::path::Path::new(root), &p.sha)
                                        .map(|n| format!("Rolled back {n} files in {root}.")),
                                );
                                confirm = None;
                                at = -1e9;
                            }
                            if button(ui, "Cancel", Kind::Ghost).clicked() {
                                confirm = None;
                            }
                        }
                        None => {
                            if button(ui, "Roll back", Kind::Ghost).clicked() {
                                match undo::changes(std::path::Path::new(root), &p.sha) {
                                    Ok(c) if c.is_empty() => {
                                        msg = Some(Ok(
                                            "The files already match this undo point.".into()
                                        ))
                                    }
                                    Ok(c) => confirm = Some((p.sha.clone(), c.len())),
                                    Err(e) => msg = Some(Err(e)),
                                }
                            }
                        }
                    }
                });
            }
        });
    }
    match &msg {
        Some(Ok(m)) => dim(ui, m.clone()),
        Some(Err(e)) => {
            ui.label(RichText::new(e).size(12.0).color(DANGER));
        }
        None => {}
    }
    dim(
        ui,
        "`acc undo list` and `acc undo rollback ID` work in a terminal too.",
    );
    ui.data_mut(|d| d.insert_temp(id, (at, repos, confirm, msg)));
}

/// Remote machines: agents on your other computers report here over your own SSH.
pub fn remote_machines(
    ui: &mut egui::Ui,
    cfg: &mut Config,
    state: &std::collections::HashMap<String, acc_core::remote::State>,
    pro: bool,
) {
    use acc_core::remote;
    use std::sync::Mutex;
    // Finished "Set up" runs: (host, the token sent, what happened). Filled by a background thread.
    type Done = (String, String, Result<String, String>);
    static DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());
    static BUSY: Mutex<Vec<String>> = Mutex::new(Vec::new());
    section(ui, "REMOTE MACHINES (PRO)", DIM);
    dim(
        ui,
        "Watch and approve agents on your other computers. The HUD connects with your own ssh, \
         signing in with your SSH key (no password prompts), and nothing goes through a server. \
         Each machine needs acc installed and `acc install-hooks` run once. Linux and macOS machines.",
    );
    if !pro {
        if !cfg.remotes.is_empty() {
            ui.label(
                RichText::new("Remote machines are off until a Pro licence is active.")
                    .size(12.0)
                    .color(AMBER),
            );
        }
        return;
    }
    let id = ui.scope_id().with("remote-machines");
    // (host being typed, host waiting for a second click on Remove, message per host)
    type Cached = (
        String,
        Option<String>,
        Vec<(String, Result<String, String>)>,
    );
    let (mut new_host, mut confirm, mut msgs): Cached =
        ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    for (host, token, res) in DONE.lock().unwrap().drain(..) {
        if res.is_ok()
            && let Some(r) = cfg.remotes.iter_mut().find(|r| r.host == host)
        {
            r.token = token;
            r.enabled = true;
        }
        msgs.retain(|(h, _)| *h != host);
        msgs.push((host, res));
    }
    let busy = BUSY.lock().unwrap().clone();
    if !busy.is_empty() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(300));
    }
    let mut drop = None;
    for (i, r) in cfg.remotes.iter_mut().enumerate() {
        well(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut r.enabled, "");
                ui.label(RichText::new(&r.host).color(FG).monospace());
                let st = state.get(&r.host);
                let (text, color) = if busy.contains(&r.host) {
                    ("Setting up…".to_string(), DIM)
                } else if r.token.is_empty() {
                    ("Not set up".to_string(), DIM)
                } else if !r.enabled {
                    ("Off".to_string(), DIM)
                } else if st.is_some_and(|s| s.up) {
                    ("Connected".to_string(), ACCENT)
                } else if let Some(e) = st.filter(|s| !s.error.is_empty()) {
                    (e.error.clone(), DANGER)
                } else {
                    ("Connecting…".to_string(), DIM)
                };
                ui.label(RichText::new(text).size(12.0).color(color));
            });
            ui.horizontal(|ui| {
                let label = if r.token.is_empty() {
                    "Set up"
                } else {
                    "Set up again"
                };
                if !busy.contains(&r.host) && button(ui, label, Kind::Primary).clicked() {
                    let (host, token) = (r.host.clone(), remote::new_token());
                    BUSY.lock().unwrap().push(host.clone());
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let res = remote::setup(&host, &token);
                        BUSY.lock().unwrap().retain(|h| *h != host);
                        DONE.lock().unwrap().push((host, token, res));
                        ctx.request_repaint();
                    });
                }
                if confirm.as_deref() == Some(r.host.as_str()) {
                    if button(ui, "Remove for good", Kind::Danger).clicked() {
                        drop = Some(i);
                        confirm = None;
                    }
                    if button(ui, "Cancel", Kind::Ghost).clicked() {
                        confirm = None;
                    }
                } else if button(ui, "Remove", Kind::Ghost).clicked() {
                    confirm = Some(r.host.clone());
                }
            });
            match msgs.iter().find(|(h, _)| *h == r.host).map(|m| &m.1) {
                Some(Ok(m)) => dim(ui, m.clone()),
                Some(Err(e)) => {
                    ui.label(RichText::new(e).size(12.0).color(DANGER));
                }
                None => {}
            }
        });
    }
    if let Some(i) = drop {
        let host = cfg.remotes.remove(i).host;
        msgs.retain(|(h, _)| *h != host);
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut new_host)
                .hint_text("devbox or me@build.example.com")
                .desired_width(260.0)
                .font(egui::TextStyle::Monospace),
        );
        if button(ui, "Add machine", Kind::Ghost).clicked() {
            let h = new_host.trim().to_string();
            let err = if !remote::valid_host(&h) {
                Some("Type the name you use with ssh, like devbox or me@10.0.0.5.")
            } else if cfg.remotes.iter().any(|r| r.host == h) {
                Some("That machine is already in the list.")
            } else if cfg
                .remotes
                .iter()
                .any(|r| remote::label(&r.host) == remote::label(&h))
            {
                Some("Another machine already uses that name.")
            } else {
                None
            };
            match err {
                Some(e) => {
                    msgs.retain(|(m, _)| !m.is_empty());
                    msgs.push((String::new(), Err(e.into())));
                }
                None => {
                    cfg.remotes.push(remote::Remote {
                        host: h,
                        ..Default::default()
                    });
                    msgs.retain(|(m, _)| !m.is_empty());
                    new_host.clear();
                }
            }
        }
    });
    if let Some((_, Err(e))) = msgs.iter().find(|(h, _)| h.is_empty()) {
        ui.label(RichText::new(e).size(12.0).color(DANGER));
    }
    dim(
        ui,
        "Agents from a machine show with @name after them. A machine's token lets it report its own \
         agents and wait for your answers. It can't see this computer's agents, history or settings, \
         and approvals are still answered here. Set up again to replace a machine's token.",
    );
    ui.data_mut(|d| d.insert_temp(id, (new_host, confirm, msgs)));
}

/// Phone approvals: answer requests from a Telegram bot of your own.
pub fn phone_approvals(
    ui: &mut egui::Ui,
    cfg: &mut Config,
    link: &mut Option<(String, u64)>,
    pro: bool,
) {
    section(ui, "PHONE APPROVALS (PRO)", DIM);
    ui.checkbox(
        &mut cfg.phone_approvals,
        "Send approval requests to Telegram and answer them there",
    );
    dim(
        ui,
        "Make a bot: in Telegram, message @BotFather, send /newbot, and paste the token it gives you here. \
         The HUD checks the bot every few seconds while it runs, so nothing else is needed. The request \
         text goes to Telegram, with keys and passwords taken out.",
    );
    ui.horizontal(|ui| {
        dim(ui, "Bot token");
        ui.add(
            egui::TextEdit::singleline(&mut cfg.telegram_token)
                .password(true)
                .hint_text("123456:ABC…")
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );
    });
    let now = acc_core::store::now_secs();
    if cfg.telegram_chat != 0 {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Phone linked").color(ACCENT));
            if button(ui, "Unlink", Kind::Ghost).clicked() {
                cfg.telegram_chat = 0;
            }
        });
    } else if let Some((code, until)) = link.as_ref().filter(|(_, u)| *u > now) {
        ui.label(
            RichText::new(format!(
                "Send {code} to your bot in Telegram within {} minutes.",
                (until - now).div_ceil(60)
            ))
            .color(FG)
            .strong(),
        );
        if !cfg.phone_approvals || cfg.telegram_token.trim().is_empty() {
            dim(
                ui,
                "Turn this on and add the token first, so the HUD can see the code arrive.",
            );
        }
    } else if button(ui, "Link my phone", Kind::Primary).clicked() {
        *link = Some(acc_core::phone::link_code());
    }
    ui.checkbox(
        &mut cfg.phone_high_risk,
        "Allow high-risk requests to be approved from the phone",
    );
    dim(
        ui,
        "Only taps from the linked chat count, each request can be answered once, and a request that \
         changed or expired can't be approved.",
    );
    if !pro && cfg.phone_approvals {
        ui.label(
            RichText::new("Phone approvals are off until a Pro licence is active.")
                .size(12.0)
                .color(AMBER),
        );
    }
}

/// Session replay: pick a run, then step through what the agent did.
pub fn replay(ui: &mut egui::Ui, pro: bool) {
    use acc_core::replay::{self, Run};
    section(ui, "SESSION REPLAY (PRO)", DIM);
    if !pro {
        dim(
            ui,
            "Step back through what an agent did in a run: each prompt, command, file change and \
             approval, in order, with the time since the run began. Part of Pro.",
        );
        return;
    }
    let Some(dir) = acc_core::config::data_dir() else {
        dim(ui, "No data folder, so there is no history to replay.");
        return;
    };
    let id = ui.scope_id().with("replay");
    // (when read, the runs, the run picked, the step shown)
    type Cached = (f64, Vec<Run>, Option<String>, usize);
    let (mut at, mut runs, mut picked, mut step): Cached =
        ui.data_mut(|d| d.get_temp(id).unwrap_or((-1e9, vec![], None, 0)));
    let now = ui.input(|i| i.time);
    if now - at > 10.0 {
        runs = replay::from_dir(&dir, 14, acc_core::store::now_secs());
        runs.truncate(200);
        at = now;
    }
    let tz = acc_core::digest::local_offset();
    let run = picked
        .as_ref()
        .and_then(|p| runs.iter().find(|r| &r.id == p))
        .cloned();
    match run {
        None => {
            if runs.is_empty() {
                dim(ui, "No runs in the last 14 days yet.");
            } else {
                dim(
                    ui,
                    "Runs from the last 14 days, newest first. Pick one to replay it.",
                );
            }
            well(ui, |ui| {
                for r in runs.iter().take(40) {
                    ui.horizontal(|ui| {
                        if button(ui, "Replay", Kind::Ghost).clicked() {
                            picked = Some(r.id.clone());
                            step = 0;
                        }
                        dim_mono(ui, acc_core::undo::when(r.start, tz));
                        ui.label(RichText::new(&r.agent).color(FG));
                        let c = match r.outcome.as_str() {
                            "failed" | "stopped" => DANGER,
                            "running" => AMBER,
                            _ => DIM,
                        };
                        ui.label(RichText::new(&r.outcome).size(12.0).color(c));
                        ui.add(
                            egui::Label::new(RichText::new(r.title()).size(12.0).color(DIM))
                                .truncate(),
                        );
                    });
                }
            });
        }
        Some(r) => {
            let last = r.steps.len().saturating_sub(1);
            step = step.min(last);
            ui.horizontal(|ui| {
                if button(ui, "Back to runs", Kind::Ghost).clicked() {
                    picked = None;
                }
                ui.label(RichText::new(&r.agent).color(FG).strong());
                dim(
                    ui,
                    format!(
                        "{} · {} · {} files changed, {} approvals",
                        acc_core::undo::when(r.start, tz),
                        r.outcome,
                        r.files,
                        r.approvals
                    ),
                );
            });
            ui.horizontal(|ui| {
                if button(ui, "Previous", Kind::Ghost).clicked() {
                    step = step.saturating_sub(1);
                }
                if button(ui, "Next", Kind::Primary).clicked() {
                    step = (step + 1).min(last);
                }
                ui.add(
                    egui::Slider::new(&mut step, 0..=last)
                        .show_value(false)
                        .trailing_fill(true),
                );
                dim(ui, format!("step {} of {}", step + 1, r.steps.len()));
            });
            well(ui, |ui| {
                for (i, st) in r.steps.iter().enumerate().take(step + 1) {
                    let current = i == step;
                    ui.horizontal(|ui| {
                        dim_mono(ui, replay::offset(&r, st.ts));
                        let c = if st.event.contains("fail") || st.event.contains("denied") {
                            DANGER
                        } else if current {
                            ACCENT
                        } else {
                            DIM
                        };
                        ui.label(RichText::new(replay::verb(&st.event)).size(12.0).color(c));
                        let t = RichText::new(&st.message).size(12.0);
                        ui.add(
                            egui::Label::new(if current {
                                t.color(FG).strong()
                            } else {
                                t.color(DIM)
                            })
                            .truncate(),
                        );
                    });
                }
            });
            dim(
                ui,
                format!("`acc replay {}` prints this run in a terminal.", r.id),
            );
        }
    }
    ui.data_mut(|d| d.insert_temp(id, (at, runs, picked, step)));
}
