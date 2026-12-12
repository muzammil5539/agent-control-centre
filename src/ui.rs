//! The window: five sections (a tab bar when narrow, a sidebar when wide), each with subtabs, and a
//! compact mode. Reads the store, queues actions, applies them after drawing.
use crate::theme::{self, ACCENT, BORDER, CARD, DANGER, DIM, FG, MUTED, WELL};
use crate::{level, shell};

mod pro;
use acc_core::config::Config;
use acc_core::procs::{self, CAN_PAUSE, Procs, Sig, Spec, Wake};
use acc_core::store::{
    Agent, Approval, Conn, Detected, Entry, Risk, Severity, Source, Status, Store, entry_severity,
    now_secs,
};
use eframe::egui::{self, Color32, Margin, RichText, Stroke};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    sync::mpsc::{Receiver, TryRecvError},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const FULL: [f32; 2] = [430.0, 680.0];
pub const FULL_MIN: [f32; 2] = [360.0, 420.0];
pub const COMPACT: [f32; 2] = [430.0, 150.0];
pub const COMPACT_MIN: [f32; 2] = [300.0, 120.0];

const AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
const ORANGE: Color32 = Color32::from_rgb(0xFB, 0x92, 0x3C);
const VIOLET: Color32 = Color32::from_rgb(0xA7, 0x8B, 0xFA);

fn status_color(s: Status) -> Color32 {
    match s {
        Status::Running => ACCENT,
        Status::Waiting => AMBER,
        Status::Approval => ORANGE,
        Status::Paused => Color32::from_rgb(0x38, 0xBD, 0xF8),
        Status::Done => Color32::from_rgb(0x81, 0x8C, 0xF8),
        Status::Failed => DANGER,
    }
}

fn severity_color(s: Severity) -> Color32 {
    match s {
        Severity::Info => ACCENT,
        Severity::Warning => AMBER,
        Severity::Critical => DANGER,
    }
}

fn risk_color(r: Risk) -> Color32 {
    match r {
        Risk::Low => ACCENT,
        Risk::Medium => AMBER,
        Risk::High => DANGER,
    }
}

// ---------- small UI building blocks ----------

fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .corner_radius(99)
        .inner_margin(Margin::symmetric(9, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).font(theme::semibold(11.5)).color(color));
        });
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Primary,
    Ghost,
    Danger,
}

fn button(ui: &mut egui::Ui, label: &str, kind: Kind) -> egui::Response {
    let (fill, text) = match kind {
        Kind::Primary => (ACCENT, Color32::from_rgb(0x0F, 0x17, 0x2A)),
        Kind::Ghost => (MUTED, FG),
        Kind::Danger => (
            DANGER.gamma_multiply(0.2),
            Color32::from_rgb(0xFC, 0xA5, 0xA5),
        ),
    };
    ui.add(
        egui::Button::new(RichText::new(label).font(theme::semibold(12.5)).color(text))
            .fill(fill)
            .corner_radius(8),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn card(ui: &mut egui::Ui, accent: Color32, add: impl FnOnce(&mut egui::Ui)) {
    let r = egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(12)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    let rc = r.response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_max(
            rc.left_top() + egui::vec2(0.0, 14.0),
            egui::pos2(rc.left() + 3.0, rc.bottom() - 14.0),
        ),
        2,
        accent,
    );
    ui.add_space(6.0);
}

fn well(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(WELL)
        .corner_radius(8)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn bar(ui: &mut egui::Ui, pct: f32, color: Color32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 3, WELL);
    let mut fill = rect;
    fill.set_width(rect.width() * pct.clamp(0.0, 100.0) / 100.0);
    ui.painter().rect_filled(fill, 3, color);
}

/// A small status dot, painted (not a font glyph, so it looks the same with any font set).
fn dot(ui: &mut egui::Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 3.5, color);
}

fn ago(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s ago"),
        60..=3599 => format!("{}m ago", secs / 60),
        3600..=86_399 => format!("{}h ago", secs / 3600),
        _ => format!("{}d ago", secs / 86_400),
    }
}

fn remaining(secs: u64) -> String {
    if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

fn dim(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(12.0).color(DIM));
}

fn dim_mono(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(text).monospace().size(11.0).color(DIM)).truncate());
}

fn section(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).font(theme::semibold(10.5)).color(color));
}

fn empty(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).font(theme::semibold(16.0)));
        if !hint.is_empty() {
            ui.label(RichText::new(hint).color(DIM));
        }
    });
}

/// Card title: the pills keep their place on the right and a long name is cut short instead of running under them.
fn title_row(ui: &mut egui::Ui, name: &str, tag: &str, pills: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            pills(ui);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(
                    egui::Label::new(RichText::new(name).font(theme::semibold(14.5))).truncate(),
                );
                // the tag gives way first when the row is tight
                ui.add(egui::Label::new(RichText::new(tag).size(10.5).color(DIM)).truncate());
            });
        });
    });
}

// ---------- navigation and settings widgets ----------

fn small_badge(painter: &egui::Painter, center: egui::Pos2, n: usize) {
    let text = if n > 99 {
        "99+".to_string()
    } else {
        n.to_string()
    };
    let g = painter.layout_no_wrap(text, theme::semibold(10.0), theme::BG);
    let r = egui::Rect::from_center_size(center, egui::vec2((g.size().x + 8.0).max(16.0), 16.0));
    painter.rect_filled(r, 8, ORANGE);
    painter.galley(r.center() - g.size() / 2.0, g, theme::BG);
}

fn badge_text(label: &str, n: usize) -> String {
    if n > 0 {
        format!("{label}, {n} waiting")
    } else {
        label.to_string()
    }
}

/// An on/off switch.
fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    let (rect, mut r) = ui.allocate_exact_size(egui::vec2(36.0, 20.0), egui::Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    let v = *on;
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, v, label));
    let t = ui.ctx().animate_bool_responsive(r.id, v);
    let track = MUTED.lerp_to_gamma(ACCENT, t);
    let p = ui.painter();
    p.rect_filled(
        rect,
        10,
        if r.hovered() {
            track.gamma_multiply(1.15)
        } else {
            track
        },
    );
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    p.circle_filled(egui::pos2(x, rect.center().y), 7.5, FG);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A square icon button with a tooltip; `active` tints it with the accent.
fn icon_button(ui: &mut egui::Ui, icon: &str, tip: &str, active: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let fill = if active {
        ACCENT.gamma_multiply(0.16)
    } else if r.hovered() {
        MUTED
    } else {
        Color32::TRANSPARENT
    };
    let col = if active {
        ACCENT
    } else if r.hovered() {
        FG
    } else {
        DIM
    };
    ui.painter().rect_filled(rect, 8, fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        theme::icons(16.0),
        col,
    );
    r.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One section in the tab bar (narrow window): icon over label, like a mobile navigation bar.
fn tab_item(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    badge: usize,
    on: bool,
    w: f32,
    tip: &str,
) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(w, 50.0), egui::Sense::click());
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, on, badge_text(label, badge))
    });
    let col = if on {
        ACCENT
    } else if r.hovered() {
        FG
    } else {
        DIM
    };
    let p = ui.painter();
    let ic = egui::pos2(rect.center().x, rect.top() + 16.0);
    if on || r.hovered() {
        p.rect_filled(
            egui::Rect::from_center_size(ic, egui::vec2(46.0, 26.0)),
            13,
            if on {
                ACCENT.gamma_multiply(0.16)
            } else {
                MUTED
            },
        );
    }
    p.text(
        ic,
        egui::Align2::CENTER_CENTER,
        icon,
        theme::icons(17.0),
        col,
    );
    p.text(
        egui::pos2(rect.center().x, rect.top() + 40.0),
        egui::Align2::CENTER_CENTER,
        label,
        theme::semibold(11.5),
        col,
    );
    if badge > 0 {
        small_badge(p, ic + egui::vec2(16.0, -9.0), badge);
    }
    r.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row in the sidebar (wide window). Sections have an icon; their pages are indented under them.
fn nav_item(
    ui: &mut egui::Ui,
    icon: Option<&str>,
    label: &str,
    badge: usize,
    on: bool,
    tip: &str,
) -> egui::Response {
    let sub = icon.is_none();
    let (rect, r) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), if sub { 28.0 } else { 34.0 }),
        egui::Sense::click(),
    );
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, on, badge_text(label, badge))
    });
    let p = ui.painter();
    let fill = if on && sub {
        ACCENT.gamma_multiply(0.14)
    } else if r.hovered() {
        MUTED.gamma_multiply(0.8)
    } else {
        Color32::TRANSPARENT
    };
    p.rect_filled(rect, 8, fill);
    if on && sub {
        p.rect_filled(
            egui::Rect::from_min_max(
                rect.left_top() + egui::vec2(0.0, 6.0),
                egui::pos2(rect.left() + 3.0, rect.bottom() - 6.0),
            ),
            2,
            ACCENT,
        );
    }
    let col = if on {
        if sub { ACCENT } else { FG }
    } else if r.hovered() {
        FG
    } else {
        DIM
    };
    let cy = rect.center().y;
    let mut x = rect.left() + 10.0;
    if let Some(ic) = icon {
        p.text(
            egui::pos2(x, cy),
            egui::Align2::LEFT_CENTER,
            ic,
            theme::icons(17.0),
            if on { ACCENT } else { col },
        );
        x += 28.0;
    } else {
        x += 28.0;
    }
    let font = if sub {
        egui::FontId::proportional(13.0)
    } else {
        theme::semibold(13.5)
    };
    p.text(
        egui::pos2(x, cy),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        col,
    );
    if badge > 0 {
        small_badge(p, egui::pos2(rect.right() - 16.0, cy), badge);
    }
    r.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Subtabs: a segmented control. Returns the index that was clicked.
fn segmented(
    ui: &mut egui::Ui,
    id: &str,
    items: &[(&str, usize)],
    selected: usize,
) -> Option<usize> {
    let mut out = None;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 10, WELL);
    let seg = (rect.width() - 6.0) / items.len().max(1) as f32;
    for (i, (label, badge)) in items.iter().enumerate() {
        let r = egui::Rect::from_min_size(
            rect.min + egui::vec2(3.0 + i as f32 * seg, 3.0),
            egui::vec2(seg, rect.height() - 6.0),
        );
        let resp = ui.interact(r, ui.scope_id().with((id, i)), egui::Sense::click());
        let on = i == selected;
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, on, badge_text(label, *badge))
        });
        let p = ui.painter();
        if on {
            p.rect(
                r,
                8,
                CARD,
                Stroke::new(1.0, BORDER),
                egui::StrokeKind::Inside,
            );
        } else if resp.hovered() {
            p.rect_filled(r, 8, MUTED.gamma_multiply(0.6));
        }
        let col = if on || resp.hovered() { FG } else { DIM };
        let g = p.layout_no_wrap(label.to_string(), theme::semibold(12.5), col);
        let bw = if *badge > 0 { 22.0 } else { 0.0 };
        let x = r.center().x - (g.size().x + bw) / 2.0;
        let gs = g.size();
        p.galley(egui::pos2(x, r.center().y - gs.y / 2.0), g, col);
        if *badge > 0 {
            small_badge(p, egui::pos2(x + gs.x + 6.0 + 8.0, r.center().y), *badge);
        }
        if resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            out = Some(i);
        }
    }
    ui.add_space(4.0);
    out
}

/// A titled card of settings rows.
fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    if !title.is_empty() {
        ui.label(RichText::new(title).font(theme::semibold(11.0)).color(DIM));
        ui.add_space(2.0);
    }
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(14, 2))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(6.0);
}

/// A card around a self-contained Pro panel (src/ui/pro.rs) that draws its own heading.
fn pro_panel(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(6.0);
}

/// A settings row: name and a line of help on the left, the control on the right. Rows after the first get a hairline.
fn row(ui: &mut egui::Ui, title: &str, help: &str, control: impl FnOnce(&mut egui::Ui)) {
    if ui.min_rect().height() > 1.0 {
        let y = ui.cursor().top();
        ui.painter().hline(
            ui.max_rect().x_range(),
            y,
            Stroke::new(1.0, BORDER.gamma_multiply(0.7)),
        );
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            control(ui);
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(RichText::new(title).size(13.5).color(FG));
                if !help.is_empty() {
                    ui.add(egui::Label::new(RichText::new(help).size(11.5).color(DIM)).wrap());
                }
            });
        });
    });
    ui.add_space(8.0);
}

/// A full-width block inside a group (lists, longer forms), with the same hairline and spacing as a row.
fn block(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    if ui.min_rect().height() > 1.0 {
        let y = ui.cursor().top();
        ui.painter().hline(
            ui.max_rect().x_range(),
            y,
            Stroke::new(1.0, BORDER.gamma_multiply(0.7)),
        );
    }
    ui.add_space(8.0);
    add(ui);
    ui.add_space(8.0);
}

fn note(ui: &mut egui::Ui, msg: &Option<Result<String, String>>) {
    match msg {
        Some(Ok(m)) => {
            ui.label(RichText::new(m).size(12.0).color(DIM));
        }
        Some(Err(e)) => {
            ui.label(RichText::new(e).size(12.0).color(DANGER));
        }
        None => {}
    }
}

/// Open a folder in the system file manager.
fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    let cmd = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(cmd)
        .arg(dir)
        .spawn()
        .map_err(|e| format!("could not open the folder ({cmd}: {e})"))?;
    std::thread::spawn(move || child.wait()); // reap it
    Ok(())
}

/// Run a native file box off the UI thread so the HUD keeps updating (AppKit needs the main thread).
fn run_dialog(job: impl FnOnce() + Send + 'static) {
    #[cfg(target_os = "macos")]
    job();
    #[cfg(not(target_os = "macos"))]
    std::thread::spawn(job);
}

enum Act {
    Answer(String, bool),
    Choose(String, String),
    AllowAlways(String, String), // approval id, exact action
    Control(String, Sig),
    SignalPid(u32, Sig),
    PauseAll(bool),
    Restart(String),
    Remove(String),
    Clear,
    Mute(String, bool),
    Release(String), // let an agent held by a budget or stuck rule continue
}

/// What a Save as box sends back: the file written, None when cancelled, or an error.
type ExportAnswer = Result<Option<PathBuf>, String>;

/// What an export writes.
enum Export {
    Report,
    Audit,
    /// The cost report from Settings > Pro, as CSV.
    Costs(String),
}

/// One screen. Pages are grouped into five sections (the tabs); a section's pages are its subtabs.
#[derive(PartialEq, Eq, Hash, Clone, Copy, Debug)]
enum Page {
    Board,
    Approvals,
    Feed,
    Alerts,
    Replay,
    Launch,
    Queue,
    Resources,
    Workspaces,
    General,
    AlertRules,
    ApprovalRules,
    Pro,
    Data,
}

struct Section {
    icon: &'static str,
    name: &'static str,
    pages: &'static [(Page, &'static str)],
}

const SECTIONS: [Section; 5] = [
    Section {
        icon: theme::icon::AGENTS,
        name: "Agents",
        pages: &[(Page::Board, "Board"), (Page::Approvals, "Approvals")],
    },
    Section {
        icon: theme::icon::ACTIVITY,
        name: "Activity",
        pages: &[
            (Page::Feed, "Feed"),
            (Page::Alerts, "Alerts"),
            (Page::Replay, "Replay"),
        ],
    },
    Section {
        icon: theme::icon::RUN,
        name: "Run",
        pages: &[(Page::Launch, "Launch"), (Page::Queue, "Queue")],
    },
    Section {
        icon: theme::icon::SYSTEM,
        name: "System",
        pages: &[
            (Page::Resources, "Resources"),
            (Page::Workspaces, "Workspaces"),
        ],
    },
    Section {
        icon: theme::icon::SETTINGS,
        name: "Settings",
        pages: &[
            (Page::General, "General"),
            (Page::AlertRules, "Alerts"),
            (Page::ApprovalRules, "Approvals"),
            (Page::Pro, "Pro"),
            (Page::Data, "Data"),
        ],
    },
];

/// Wider than this, the sections move from a tab bar into a sidebar.
const SIDEBAR_FROM: f32 = 600.0;
const SIDEBAR_W: f32 = 184.0;

fn section_of(page: Page) -> usize {
    SECTIONS
        .iter()
        .position(|s| s.pages.iter().any(|(p, _)| *p == page))
        .unwrap_or(0)
}

fn page_label(page: Page) -> &'static str {
    SECTIONS[section_of(page)]
        .pages
        .iter()
        .find(|(p, _)| *p == page)
        .map_or("", |(_, l)| l)
}

#[derive(Default)]
struct Filter {
    agent: String, // agent id, empty = all
    kind: usize,
    severity: usize,
    range: usize,
    workspace: String,
    text: String,
}

const KINDS: [&str; 5] = [
    "All events",
    "Approvals",
    "Errors and alerts",
    "Tools and files",
    "Lifecycle",
];
const SEVERITIES: [&str; 3] = ["Any severity", "Warning and up", "Critical only"];
const RANGES: [(&str, u64); 4] = [
    ("All time", u64::MAX),
    ("Last hour", 3600),
    ("Last 24 hours", 86_400),
    ("Last 7 days", 604_800),
];

impl Filter {
    fn matches(&self, e: &Entry, s: &Store, now: u64) -> bool {
        let ev = e.event.as_str();
        (self.agent.is_empty() || e.agent_id == self.agent)
            && match self.kind {
                1 => ev.starts_with("approval") || ev.starts_with("question"),
                2 => entry_severity(ev) > Severity::Info,
                3 => ev.starts_with("tool.") || ev.starts_with("file."),
                4 => ev.starts_with("agent.") || ev.starts_with("control."),
                _ => true,
            }
            && entry_severity(ev) as usize >= self.severity
            && now.saturating_sub(e.ts) <= RANGES[self.range].1
            && (self.workspace.is_empty()
                || s.agents
                    .get(&e.agent_id)
                    .is_some_and(|a| a.workspace == self.workspace))
            && (self.text.is_empty() || {
                let t = self.text.to_lowercase();
                e.message.to_lowercase().contains(&t)
                    || e.agent.to_lowercase().contains(&t)
                    || ev.contains(&t)
            })
    }
}

pub struct App {
    store: Arc<Mutex<Store>>,
    procs: Arc<Mutex<Procs>>,
    wake: Wake,
    pinned: Arc<AtomicBool>,
    visible: Arc<AtomicBool>,
    quitting: Arc<AtomicBool>,
    shell: shell::Shell,
    page: Page,
    /// The page last shown in each section, so a tab returns to where you were.
    last: [Page; 5],
    filter: Filter,
    spec: Spec,
    err: Option<String>,
    confirm: Option<(String, Instant)>, // Stop pressed once; a second press within a few seconds stops
    restartable: HashSet<String>,
    pattern: String,
    autostart: bool,
    license_key: String,
    license_msg: Option<Result<String, String>>,
    hook_url: String,
    hook_kind: acc_core::webhook::Kind,
    hook_msg: Option<Result<String, String>>,
    /// Result of the last export: the file it wrote, or why it failed.
    export_msg: Option<Result<PathBuf, String>>,
    /// The last export came from the cost report, so its result shows on Settings > Pro.
    export_costs: bool,
    /// A Save as box is open; it answers with the file written (None when cancelled).
    export_job: Option<(Receiver<ExportAnswer>, Instant)>,
    /// A folder box is open for the export folder.
    folder_job: Option<(Receiver<Option<PathBuf>>, Instant)>,
}

/// One line of activity history; `with_agent` adds the agent name (global feed).
fn entry_row(ui: &mut egui::Ui, e: &Entry, now: u64, with_agent: bool) {
    let col = match entry_severity(&e.event) {
        Severity::Critical if e.event == "approval.required" => ORANGE,
        Severity::Critical => DANGER,
        Severity::Warning => VIOLET,
        Severity::Info if e.event.contains("completed") || e.event.contains("exited") => {
            status_color(Status::Done)
        }
        Severity::Info => ACCENT,
    };
    ui.horizontal_wrapped(|ui| {
        dot(ui, col);
        if with_agent {
            ui.label(RichText::new(&e.agent).font(theme::semibold(13.0)));
        }
        ui.label(
            RichText::new(e.event.replace("agent.", ""))
                .monospace()
                .size(11.0)
                .color(col),
        );
        ui.label(
            RichText::new(ago(now.saturating_sub(e.ts)))
                .monospace()
                .size(11.0)
                .color(DIM),
        );
    });
    if !e.message.is_empty() {
        ui.add(egui::Label::new(RichText::new(&e.message).size(12.0).color(DIM)).truncate());
    }
    ui.add_space(2.0);
}

impl App {
    pub fn new(
        store: Arc<Mutex<Store>>,
        procs: Arc<Mutex<Procs>>,
        wake: Wake,
        pinned: Arc<AtomicBool>,
        visible: Arc<AtomicBool>,
        quitting: Arc<AtomicBool>,
        shell: shell::Shell,
    ) -> Self {
        App {
            store,
            procs,
            wake,
            pinned,
            visible,
            quitting,
            shell,
            page: Page::Board,
            last: SECTIONS.map(|s| s.pages[0].0),
            filter: Filter::default(),
            spec: Spec::default(),
            err: None,
            confirm: None,
            restartable: HashSet::new(),
            pattern: String::new(),
            autostart: shell::autostart_enabled(),
            license_key: String::new(),
            license_msg: None,
            hook_url: String::new(),
            hook_kind: acc_core::webhook::Kind::Slack,
            hook_msg: None,
            export_msg: None,
            export_costs: false,
            export_job: None,
            folder_job: None,
        }
    }

    /// Apply queued actions. Lock order: procs, then store.
    fn run_acts(&mut self, acts: Vec<Act>) {
        if acts.is_empty() {
            return;
        }
        let mut p = self.procs.lock().unwrap();
        let mut restart = vec![];
        {
            let mut s = self.store.lock().unwrap();
            let mut save_cfg = false;
            for act in acts {
                match act {
                    Act::Clear => {
                        s.agents.retain(|_, a| !a.status.finished());
                        s.touch();
                    }
                    Act::Remove(id) => {
                        s.agents.remove(&id);
                        s.touch();
                    }
                    Act::Answer(id, ok) => s.answer(&id, ok),
                    Act::Choose(id, option) => s.choose(&id, &option),
                    Act::AllowAlways(id, action) => {
                        if !s.cfg.allow_patterns.contains(&action) {
                            s.cfg.allow_patterns.push(action);
                            save_cfg = true;
                        }
                        s.answer(&id, true);
                    }
                    Act::Control(id, sig) => {
                        if let Err(e) = procs::control(&mut s, &id, sig) {
                            self.err = Some(format!("{id}: {e}"));
                        }
                    }
                    Act::SignalPid(pid, sig) => {
                        // Only pids the scanner still lists: guards against a pid that was reused meanwhile.
                        if s.detected.iter().any(|d| d.pid == pid)
                            && !procs::signal(pid, false, sig)
                        {
                            self.err =
                                Some(format!("pid {pid}: the signal could not be delivered"));
                        }
                    }
                    Act::PauseAll(pause) => {
                        let sig = if pause { Sig::Pause } else { Sig::Resume };
                        let ids: Vec<String> = s
                            .agents
                            .iter()
                            .filter(|(_, a)| {
                                a.pid.is_some()
                                    && !a.status.finished()
                                    && (a.status == Status::Paused) != pause
                            })
                            .map(|(id, _)| id.clone())
                            .collect();
                        for id in ids {
                            let _ = procs::control(&mut s, &id, sig);
                        }
                        for d in s.detected.iter().filter(|d| d.paused != pause) {
                            procs::signal(d.pid, false, sig);
                        }
                    }
                    Act::Restart(id) => restart.extend(p.spec(&id).cloned()),
                    Act::Release(id) => s.release(&id),
                    Act::Mute(id, on) => {
                        s.cfg.muted_agents.retain(|m| *m != id);
                        if on {
                            s.cfg.muted_agents.push(id);
                        }
                        save_cfg = true;
                    }
                }
            }
            if save_cfg && let Err(e) = s.cfg.save() {
                s.problems.push(e);
            }
        }
        for spec in restart {
            if let Err(e) = p.spawn(&self.store, &self.wake, &spec) {
                self.err = Some(e);
            }
        }
    }

    /// Stop needs two presses: the first arms it for a few seconds.
    fn stop_button(&mut self, ui: &mut egui::Ui, key: &str) -> bool {
        let armed = self
            .confirm
            .as_ref()
            .is_some_and(|(k, t)| k == key && t.elapsed() < Duration::from_secs(4));
        if button(
            ui,
            if armed { "Confirm stop" } else { "Stop" },
            Kind::Danger,
        )
        .clicked()
        {
            if armed {
                self.confirm = None;
                return true;
            }
            self.confirm = Some((key.into(), Instant::now()));
        }
        false
    }

    fn controls(
        &mut self,
        ui: &mut egui::Ui,
        acts: &mut Vec<Act>,
        id: Option<&str>,
        pid: u32,
        paused: bool,
    ) {
        let act = |sig| match id {
            Some(id) => Act::Control(id.into(), sig),
            None => Act::SignalPid(pid, sig),
        };
        if CAN_PAUSE {
            let (label, sig) = if paused {
                ("Resume", Sig::Resume)
            } else {
                ("Pause", Sig::Pause)
            };
            if button(ui, label, Kind::Ghost).clicked() {
                acts.push(act(sig));
            }
        }
        if self.stop_button(ui, &format!("{}{pid}", id.unwrap_or("pid"))) {
            acts.push(act(Sig::Stop));
        }
    }

    fn agent_card(
        &mut self,
        ui: &mut egui::Ui,
        acts: &mut Vec<Act>,
        s: &Store,
        id: &str,
        a: &Agent,
    ) {
        let col = if a.conn == Conn::Lost {
            VIOLET
        } else {
            status_color(a.status)
        };
        card(ui, col, |ui| {
            title_row(
                ui,
                &a.name,
                if a.source == Source::Managed {
                    "managed"
                } else {
                    "api"
                },
                |ui| {
                    // Two separate facts: what it was doing, and whether we still hear from it.
                    match a.conn {
                        Conn::Lost => pill(ui, "lost contact", VIOLET),
                        Conn::Stale => pill(ui, "quiet", AMBER),
                        Conn::Connected => {}
                    }
                    match a.requested {
                        Some(Status::Paused) => pill(ui, "pausing…", status_color(Status::Paused)),
                        Some(_) => pill(ui, "resuming…", ACCENT),
                        None => pill(ui, a.status.label(), status_color(a.status)),
                    }
                },
            );
            if !a.task.is_empty() {
                ui.label(RichText::new(&a.task).color(DIM));
            }
            if !a.message.is_empty() {
                if a.troubled() || a.status == Status::Approval {
                    ui.label(RichText::new(&a.message).color(col));
                } else {
                    ui.label(RichText::new(&a.message).color(DIM).size(12.0));
                }
            }
            if pro::hold_note(ui, a) {
                acts.push(Act::Release(id.into()));
            }
            if a.progress > 0 || a.status == Status::Done {
                bar(ui, a.progress as f32, col);
            }
            if !a.log.is_empty() {
                well(ui, |ui| {
                    for l in a.log.iter().skip(a.log.len().saturating_sub(3)) {
                        dim_mono(ui, l);
                    }
                });
                egui::CollapsingHeader::new(
                    RichText::new(format!("Output ({} lines)", a.log.len()))
                        .size(12.0)
                        .color(DIM),
                )
                .id_salt(("out", id))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("outs", id))
                        .max_height(220.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for l in &a.log {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(l).monospace().size(11.0).color(DIM),
                                    )
                                    .wrap(),
                                );
                            }
                        });
                });
            }
            let mut meta = format!("seen {}", ago(a.seen.elapsed().as_secs()));
            if let Some(pid) = a.pid {
                meta += &format!(" · pid {pid}");
            }
            if !a.capabilities.is_empty() {
                meta += &format!(" · {}", a.capabilities.join(", "));
            }
            dim_mono(ui, meta);
            if !a.workspace.is_empty() {
                let git = s
                    .workspaces
                    .get(&a.workspace)
                    .filter(|w| w.git)
                    .map_or(String::new(), |w| {
                        format!(" · {} · {} changed", w.branch, w.changed.len())
                    });
                dim_mono(ui, format!("{}{git}", a.workspace));
            }
            if a.usage != Default::default() {
                dim_mono(
                    ui,
                    format!(
                        "{} in · {} out tokens · ${:.2}",
                        a.usage.tokens_in, a.usage.tokens_out, a.usage.cost_usd
                    ),
                );
            }
            let hist: Vec<&Entry> = s
                .history
                .iter()
                .rev()
                .filter(|e| e.agent_id == id)
                .take(40)
                .collect();
            if !hist.is_empty() {
                let now = now_secs();
                egui::CollapsingHeader::new(RichText::new("History").size(12.0).color(DIM))
                    .id_salt(("hist", id))
                    .show(ui, |ui| {
                        for e in &hist {
                            entry_row(ui, e, now, false);
                        }
                    });
            }
            ui.horizontal_wrapped(|ui| {
                if let Some(pid) = a.pid.filter(|_| !a.status.finished()) {
                    self.controls(ui, acts, Some(id), pid, a.status == Status::Paused);
                }
                if a.status.finished() {
                    if self.restartable.contains(id) && button(ui, "Restart", Kind::Ghost).clicked()
                    {
                        acts.push(Act::Restart(id.into()));
                    }
                    if button(ui, "Remove", Kind::Ghost).clicked() {
                        acts.push(Act::Remove(id.into()));
                    }
                }
                let muted = s.cfg.muted_agents.iter().any(|m| m == id);
                if button(ui, if muted { "Unmute" } else { "Mute" }, Kind::Ghost)
                    .on_hover_text("Muted agents still alert you for approvals and failures")
                    .clicked()
                {
                    acts.push(Act::Mute(id.into(), !muted));
                }
            });
        });
    }

    fn approval_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, ap: &Approval) {
        let col = if ap.options.is_empty() {
            risk_color(ap.risk).lerp_to_gamma(ORANGE, 0.35)
        } else {
            ORANGE
        };
        card(ui, col, |ui| {
            title_row(
                ui,
                &ap.agent,
                if ap.options.is_empty() {
                    "asks to run"
                } else {
                    "asks"
                },
                |ui| {
                    pill(
                        ui,
                        &format!("expires {}", remaining(ap.remaining().as_secs())),
                        ORANGE,
                    );
                    if ap.options.is_empty() {
                        pill(ui, ap.risk.label(), risk_color(ap.risk));
                    }
                },
            );
            if !ap.message.is_empty() {
                dim(ui, &ap.message);
            }
            if !ap.detail.is_empty() {
                well(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&ap.detail).monospace().size(12.0).color(FG),
                        )
                        .wrap(),
                    );
                });
            }
            if let Some(d) = &ap.diff {
                pro::diff_view(ui, d);
            }
            ui.horizontal_wrapped(|ui| {
                if !ap.options.is_empty() {
                    for o in &ap.options {
                        if button(ui, o, Kind::Ghost).clicked() {
                            acts.push(Act::Choose(ap.id.clone(), o.clone()));
                        }
                    }
                    return;
                }
                if button(ui, "Approve", Kind::Primary).clicked() {
                    acts.push(Act::Answer(ap.id.clone(), true));
                }
                if button(ui, "Deny", Kind::Danger).clicked() {
                    acts.push(Act::Answer(ap.id.clone(), false));
                }
                // High-risk actions are asked every time.
                if ap.risk < Risk::High
                    && button(ui, "Always allow this", Kind::Ghost)
                        .on_hover_text("Approve, and stop asking for this exact action. Manage rules in Settings.")
                        .clicked()
                {
                    acts.push(Act::AllowAlways(ap.id.clone(), ap.detail.clone()));
                }
            });
        });
    }

    fn detected_card(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, d: &Detected) {
        let st = if d.paused {
            Status::Paused
        } else {
            Status::Running
        };
        card(ui, status_color(st), |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&d.label).font(theme::semibold(14.5)));
                ui.label(RichText::new("detected").size(10.5).color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill(ui, st.label(), status_color(st))
                });
            });
            dim_mono(ui, &d.cmd);
            dim_mono(
                ui,
                format!("pid {} · cpu {:.0}% · {} MB", d.pid, d.cpu, d.mem_mb),
            );
            ui.horizontal(|ui| self.controls(ui, acts, None, d.pid, d.paused));
        });
    }

    fn counts(&self, ui: &mut egui::Ui, s: &Store) {
        ui.columns(4, |c| {
            for (i, (label, n, col)) in [
                (
                    "Running",
                    s.count(Status::Running),
                    status_color(Status::Running),
                ),
                (
                    "Waiting",
                    s.count(Status::Waiting),
                    status_color(Status::Waiting),
                ),
                ("Needs you", s.pending_approvals().count(), ORANGE),
                ("Failed / lost", s.troubled(), DANGER),
            ]
            .into_iter()
            .enumerate()
            {
                egui::Frame::new()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(&mut c[i], |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(n.to_string())
                                .monospace()
                                .size(20.0)
                                .color(if n > 0 { col } else { DIM }),
                        );
                        ui.label(RichText::new(label).size(11.0).color(DIM));
                    });
            }
        });
    }

    fn set_compact(&self, ctx: &egui::Context, compact: bool) {
        let (size, min) = if compact {
            (COMPACT, COMPACT_MIN)
        } else {
            (FULL, FULL_MIN)
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(min.into()));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size.into()));
        let mut s = self.store.lock().unwrap();
        s.cfg.compact = compact;
        if let Err(e) = s.cfg.save() {
            s.problems.push(e);
        }
    }

    fn go(&mut self, page: Page) {
        self.last[section_of(page)] = page;
        self.page = page;
    }

    /// Move to the next (1) or previous (-1) subtab of the current section.
    fn step_page(&mut self, d: isize) {
        let pages = SECTIONS[section_of(self.page)].pages;
        let i = pages.iter().position(|(p, _)| *p == self.page).unwrap_or(0) as isize;
        self.go(pages[(i + d).rem_euclid(pages.len() as isize) as usize].0);
    }

    fn badge(&self, s: &Store, page: Page) -> usize {
        match page {
            Page::Approvals => s.pending_approvals().count(),
            Page::Queue => self.procs.try_lock().map_or(0, |p| p.queue.len()),
            _ => 0,
        }
    }

    fn section_badge(&self, s: &Store, i: usize) -> usize {
        SECTIONS[i]
            .pages
            .iter()
            .map(|(p, _)| self.badge(s, *p))
            .sum()
    }

    fn status_line(s: &Store) -> (String, String) {
        let sys = if s.system.mem_total_mb > 0 {
            format!(
                "CPU {:.0}% · RAM {:.1}/{:.0} GB",
                s.system.cpu,
                s.system.mem_used_mb as f32 / 1024.0,
                s.system.mem_total_mb as f32 / 1024.0
            )
        } else {
            String::new()
        };
        (format!("Live on {}", s.cfg.addr), sys)
    }

    /// Pin and compact buttons. Returns Some(new compact state) when compact was toggled.
    fn window_buttons(&mut self, ui: &mut egui::Ui, compact: bool) -> Option<bool> {
        let mut toggle = None;
        ui.spacing_mut().item_spacing.x = 4.0;
        let pinned = self.pinned.load(Ordering::SeqCst);
        if icon_button(
            ui,
            if pinned {
                theme::icon::PIN
            } else {
                theme::icon::UNPIN
            },
            if pinned {
                "Pinned above other windows (click to unpin)"
            } else {
                "Keep the window above other windows"
            },
            pinned,
        )
        .clicked()
        {
            self.pinned.store(!pinned, Ordering::SeqCst);
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::WindowLevel(level(!pinned)));
        }
        if icon_button(
            ui,
            if compact {
                theme::icon::EXPAND
            } else {
                theme::icon::SHRINK
            },
            if compact {
                "Expand"
            } else {
                "Compact: only the counts and the next approval"
            },
            false,
        )
        .clicked()
        {
            toggle = Some(!compact);
        }
        toggle
    }

    /// Title row for the narrow layout and compact mode. Returns Some(new compact state) when toggled.
    fn top_bar(&mut self, ui: &mut egui::Ui, s: &Store) -> Option<bool> {
        let compact = s.cfg.compact;
        let mut toggle = None;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                toggle = self.window_buttons(ui, compact);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Agent Control Centre")
                                .font(theme::semibold(if compact { 14.0 } else { 18.0 })),
                        )
                        .truncate(),
                    );
                    if !compact {
                        let (live, sys) = Self::status_line(s);
                        ui.horizontal(|ui| {
                            dot(ui, ACCENT);
                            let t = if sys.is_empty() {
                                live
                            } else {
                                format!("{live} · {sys}")
                            };
                            ui.add(
                                egui::Label::new(RichText::new(t).size(11.5).color(DIM)).truncate(),
                            );
                        });
                    }
                });
            });
        });
        ui.add_space(if compact { 4.0 } else { 10.0 });
        toggle
    }

    /// Page title row for the wide layout (the app name is in the sidebar).
    fn page_bar(&mut self, ui: &mut egui::Ui, compact: bool) -> Option<bool> {
        let mut toggle = None;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                toggle = self.window_buttons(ui, compact);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(SECTIONS[section_of(self.page)].name)
                            .font(theme::semibold(19.0))
                            .color(DIM),
                    );
                    ui.label(RichText::new("/").font(theme::semibold(19.0)).color(BORDER));
                    ui.label(RichText::new(page_label(self.page)).font(theme::semibold(19.0)));
                });
            });
        });
        ui.add_space(10.0);
        toggle
    }

    /// Sections as a tab bar, then the current section's pages as a segmented control (narrow window).
    fn tab_bar(&mut self, ui: &mut egui::Ui, s: &Store) {
        let cur = section_of(self.page);
        let w = ui.available_width() / SECTIONS.len() as f32;
        let mut go = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, sec) in SECTIONS.iter().enumerate() {
                let tip = format!("{} (Ctrl+{})", sec.name, i + 1);
                if tab_item(
                    ui,
                    sec.icon,
                    sec.name,
                    self.section_badge(s, i),
                    i == cur,
                    w,
                    &tip,
                )
                .clicked()
                {
                    go = Some(i);
                }
            }
        });
        if let Some(i) = go {
            self.go(self.last[i]);
        }
        let pages = SECTIONS[section_of(self.page)].pages;
        let items: Vec<(&str, usize)> =
            pages.iter().map(|(p, l)| (*l, self.badge(s, *p))).collect();
        let sel = pages.iter().position(|(p, _)| *p == self.page).unwrap_or(0);
        ui.add_space(6.0);
        if let Some(i) = segmented(ui, "subtabs", &items, sel) {
            self.go(pages[i].0);
        }
        ui.add_space(4.0);
    }

    /// The sidebar (wide window): app name, live status, sections with the open one's pages under it.
    fn sidebar(&mut self, ui: &mut egui::Ui, s: &Store) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("Agent Control Centre").font(theme::semibold(15.0)));
        });
        let (live, sys) = Self::status_line(s);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            dot(ui, ACCENT);
            ui.add(egui::Label::new(RichText::new(live).size(11.0).color(DIM)).truncate());
        });
        if !sys.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.add(egui::Label::new(RichText::new(sys).size(11.0).color(DIM)).truncate());
            });
        }
        ui.add_space(14.0);
        let cur = section_of(self.page);
        let mut go = None;
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, sec) in SECTIONS.iter().enumerate() {
            let open = i == cur;
            let tip = format!("Ctrl+{}", i + 1);
            let badge = if open { 0 } else { self.section_badge(s, i) };
            if nav_item(ui, Some(sec.icon), sec.name, badge, open, &tip).clicked() {
                go = Some(self.last[i]);
            }
            if open {
                for (p, label) in sec.pages {
                    if nav_item(
                        ui,
                        None,
                        label,
                        self.badge(s, *p),
                        *p == self.page,
                        "Ctrl+Tab for the next one",
                    )
                    .clicked()
                    {
                        go = Some(*p);
                    }
                }
                ui.add_space(4.0);
            }
        }
        if let Some(p) = go {
            self.go(p);
        }
    }

    fn agents_tab(&mut self, ui: &mut egui::Ui, s: &Store, acts: &mut Vec<Act>) {
        let pending: Vec<&Approval> = s.pending_approvals().collect();
        if !pending.is_empty() {
            section(ui, "NEEDS YOUR DECISION", ORANGE);
            for ap in pending {
                self.approval_card(ui, acts, ap);
            }
        }
        if s.agents.is_empty() && s.detected.is_empty() {
            if s.scanned {
                empty(
                    ui,
                    "No agents yet",
                    "Start one from Run > Launch, hook up Claude Code\n(see README), or POST events to the API.",
                );
            } else {
                empty(ui, "Looking for running agents…", "");
            }
            return;
        }
        let controllable = s
            .agents
            .values()
            .any(|a| a.pid.is_some() && !a.status.finished())
            || !s.detected.is_empty();
        if CAN_PAUSE && controllable {
            ui.horizontal(|ui| {
                if button(ui, "Pause all", Kind::Ghost).clicked() {
                    acts.push(Act::PauseAll(true));
                }
                if button(ui, "Resume all", Kind::Ghost).clicked() {
                    acts.push(Act::PauseAll(false));
                }
            });
        }
        let mut list: Vec<_> = s.agents.iter().collect();
        list.sort_by_key(|(_, a)| match a.status {
            Status::Approval => 0,
            _ if a.troubled() => 1,
            Status::Waiting => 2,
            Status::Running | Status::Paused => 3,
            _ => 4,
        });
        for (id, a) in list {
            self.agent_card(ui, acts, s, id, a);
        }
        if !s.detected.is_empty() {
            section(ui, "DETECTED ON THIS MACHINE", DIM);
            for d in &s.detected {
                self.detected_card(ui, acts, d);
            }
        }
        if s.agents.values().any(|a| a.status.finished())
            && button(ui, "Clear finished", Kind::Ghost).clicked()
        {
            acts.push(Act::Clear);
        }
    }

    fn approvals_tab(&self, ui: &mut egui::Ui, s: &Store, acts: &mut Vec<Act>) {
        let pending: Vec<&Approval> = s.pending_approvals().collect();
        if s.approvals.is_empty() {
            empty(
                ui,
                "No approval requests yet",
                "When an agent asks before acting, the exact action shows here.\nNothing is ever approved by a timeout.",
            );
            return;
        }
        section(ui, "WAITING", ORANGE);
        if pending.is_empty() {
            dim(ui, "Nothing is waiting for you.");
        }
        for ap in pending {
            self.approval_card(ui, acts, ap);
        }
        section(ui, "DECISIONS", DIM);
        let now = now_secs();
        for ap in s.approvals.iter().rev().filter(|a| !a.pending()).take(100) {
            let (label, col) = match ap.status() {
                "denied" if ap.blocked.is_some() => {
                    (pro::blocked_label(ap.blocked.as_deref()), DANGER)
                }
                "approved" if ap.auto => ("allowed by rule", ACCENT),
                "approved" => ("approved", ACCENT),
                "denied" => ("denied", DANGER),
                "answered" => ("answered", status_color(Status::Done)),
                _ => ("expired", VIOLET),
            };
            ui.horizontal_wrapped(|ui| {
                dot(ui, col);
                ui.label(RichText::new(&ap.agent).font(theme::semibold(13.0)));
                ui.label(RichText::new(label).monospace().size(11.0).color(col));
                if let Some(c) = &ap.choice {
                    ui.label(RichText::new(c).monospace().size(11.0).color(FG));
                }
                ui.label(
                    RichText::new(ago(now.saturating_sub(ap.decided_ts)))
                        .monospace()
                        .size(11.0)
                        .color(DIM),
                );
            });
            ui.add(
                egui::Label::new(RichText::new(&ap.detail).monospace().size(11.0).color(DIM))
                    .truncate(),
            );
            ui.add_space(2.0);
        }
    }

    fn activity_tab(&mut self, ui: &mut egui::Ui, s: &Store) {
        let f = &mut self.filter;
        ui.horizontal_wrapped(|ui| {
            let selected = s
                .agents
                .get(&f.agent)
                .map_or("All agents".to_string(), |a| a.name.clone());
            egui::ComboBox::from_id_salt("f_agent")
                .selected_text(selected)
                .width(150.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.agent, String::new(), "All agents");
                    for (id, a) in &s.agents {
                        ui.selectable_value(&mut f.agent, id.clone(), &a.name);
                    }
                });
            egui::ComboBox::from_id_salt("f_kind")
                .selected_text(KINDS[f.kind])
                .width(130.0)
                .show_ui(ui, |ui| {
                    for (i, k) in KINDS.iter().enumerate() {
                        ui.selectable_value(&mut f.kind, i, *k);
                    }
                });
            egui::ComboBox::from_id_salt("f_sev")
                .selected_text(SEVERITIES[f.severity])
                .width(120.0)
                .show_ui(ui, |ui| {
                    for (i, k) in SEVERITIES.iter().enumerate() {
                        ui.selectable_value(&mut f.severity, i, *k);
                    }
                });
            egui::ComboBox::from_id_salt("f_range")
                .selected_text(RANGES[f.range].0)
                .width(110.0)
                .show_ui(ui, |ui| {
                    for (i, k) in RANGES.iter().enumerate() {
                        ui.selectable_value(&mut f.range, i, k.0);
                    }
                });
            if !s.workspaces.is_empty() {
                let label = if f.workspace.is_empty() {
                    "Any workspace"
                } else {
                    f.workspace.rsplit('/').next().unwrap_or("")
                };
                egui::ComboBox::from_id_salt("f_ws")
                    .selected_text(label)
                    .width(130.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut f.workspace, String::new(), "Any workspace");
                        for w in s.workspaces.keys() {
                            ui.selectable_value(&mut f.workspace, w.clone(), w);
                        }
                    });
            }
        });
        ui.add(
            egui::TextEdit::singleline(&mut f.text)
                .hint_text("Search activity")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
        let now = now_secs();
        let mut shown = 0;
        for e in s
            .history
            .iter()
            .rev()
            .filter(|e| f.matches(e, s, now))
            .take(300)
        {
            entry_row(ui, e, now, true);
            shown += 1;
        }
        if shown == 0 {
            if s.history.is_empty() {
                empty(ui, "Nothing has happened yet", "");
            } else {
                empty(ui, "Nothing matches these filters", "");
            }
        }
    }

    fn alerts_tab(&mut self, ui: &mut egui::Ui, s: &Store, cfg: &mut Config) {
        let now = now_secs();
        ui.horizontal_wrapped(|ui| {
            if now < cfg.snooze_until {
                pill(
                    ui,
                    &format!("snoozed for {}", remaining(cfg.snooze_until - now)),
                    AMBER,
                );
                if button(ui, "Resume alerts", Kind::Ghost).clicked() {
                    cfg.snooze_until = 0;
                }
            } else {
                for (label, secs) in [("Snooze 30 min", 1800), ("Snooze 2 h", 7200)] {
                    if button(ui, label, Kind::Ghost).clicked() {
                        cfg.snooze_until = now + secs;
                    }
                }
            }
        });
        dim(ui, "Snooze and mute never hide approvals or failures.");
        ui.add_space(4.0);
        if s.notes.is_empty() {
            empty(
                ui,
                "No notifications yet",
                "Everything the HUD has alerted you about is listed here.",
            );
            return;
        }
        for n in s.notes.iter().rev().take(200) {
            let col = severity_color(n.severity);
            ui.horizontal_wrapped(|ui| {
                dot(ui, col);
                ui.label(RichText::new(&n.title).font(theme::semibold(13.0)));
                ui.label(
                    RichText::new(n.severity.label())
                        .monospace()
                        .size(11.0)
                        .color(col),
                );
                if !n.shown {
                    ui.label(RichText::new("silenced").monospace().size(11.0).color(DIM));
                }
                ui.label(
                    RichText::new(ago(now.saturating_sub(n.ts)))
                        .monospace()
                        .size(11.0)
                        .color(DIM),
                );
            });
            if !n.body.is_empty() {
                ui.add(egui::Label::new(RichText::new(&n.body).size(12.0).color(DIM)).truncate());
            }
            ui.add_space(2.0);
        }
    }

    fn resources_tab(&self, ui: &mut egui::Ui, s: &Store) {
        if !s.scanned {
            empty(ui, "Measuring…", "");
            return;
        }
        section(ui, "THIS MACHINE", DIM);
        if s.system.mem_total_mb == 0 {
            dim(ui, "System load is not available on this platform.");
        } else {
            ui.label(format!("CPU {:.0}%", s.system.cpu));
            bar(
                ui,
                s.system.cpu,
                if s.system.cpu > 85.0 { DANGER } else { ACCENT },
            );
            let pct = s.system.mem_used_mb as f32 * 100.0 / s.system.mem_total_mb as f32;
            ui.label(format!(
                "Memory {:.1} of {:.1} GB",
                s.system.mem_used_mb as f32 / 1024.0,
                s.system.mem_total_mb as f32 / 1024.0
            ));
            bar(ui, pct, if pct > 90.0 { DANGER } else { ACCENT });
        }
        section(ui, "AGENT PROCESSES, BUSIEST FIRST", DIM);
        let mut procs: Vec<&Detected> = s.detected.iter().collect();
        procs.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem_mb.cmp(&a.mem_mb)));
        if procs.is_empty() {
            dim(ui, "No agent processes detected.");
        }
        for d in procs {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&d.label).font(theme::semibold(13.0)));
                ui.label(
                    RichText::new(format!(
                        "pid {} · cpu {:.0}% · {} MB",
                        d.pid, d.cpu, d.mem_mb
                    ))
                    .monospace()
                    .size(11.0)
                    .color(DIM),
                );
            });
        }
        section(ui, "REPORTED USAGE, MOST EXPENSIVE FIRST", DIM);
        let mut used: Vec<&Agent> = s
            .agents
            .values()
            .filter(|a| a.usage != Default::default())
            .collect();
        used.sort_by(|a, b| {
            b.usage
                .cost_usd
                .total_cmp(&a.usage.cost_usd)
                .then(b.usage.tokens_out.cmp(&a.usage.tokens_out))
        });
        if used.is_empty() {
            dim(
                ui,
                "No agent has reported tokens or cost. Agents report them with the resource.updated event.",
            );
        } else {
            let total: f64 = used.iter().map(|a| a.usage.cost_usd).sum();
            let budget = if s.cfg.budget_usd > 0.0 {
                format!(" · budget ${:.2} per agent", s.cfg.budget_usd)
            } else {
                String::new()
            };
            dim(ui, format!("Total ${total:.2}{budget}"));
        }
        for a in used {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&a.name).font(theme::semibold(13.0)));
                ui.label(
                    RichText::new(format!(
                        "${:.2} · {} in · {} out · {} ms",
                        a.usage.cost_usd, a.usage.tokens_in, a.usage.tokens_out, a.usage.latency_ms
                    ))
                    .monospace()
                    .size(11.0)
                    .color(DIM),
                );
            });
        }
    }

    fn workspaces_tab(&self, ui: &mut egui::Ui, s: &Store) {
        let now = now_secs();
        if !s.conflicts.is_empty() {
            section(ui, "SAME FILE CHANGED BY TWO AGENTS", AMBER);
            for c in s.conflicts.iter().rev().take(20) {
                ui.horizontal_wrapped(|ui| {
                    dot(ui, AMBER);
                    ui.label(
                        RichText::new(format!("{} and {}", c.first, c.second))
                            .font(theme::semibold(13.0)),
                    );
                    ui.label(
                        RichText::new(ago(now.saturating_sub(c.ts)))
                            .monospace()
                            .size(11.0)
                            .color(DIM),
                    );
                });
                dim_mono(ui, &c.path);
            }
        }
        let dirs: HashSet<&str> = s
            .agents
            .values()
            .map(|a| a.workspace.as_str())
            .filter(|w| !w.is_empty())
            .collect();
        if dirs.is_empty() {
            empty(
                ui,
                "No workspaces yet",
                "Agents report the directory they work in.\nClaude Code hooks and launched agents do it automatically.",
            );
            return;
        }
        let mut dirs: Vec<&str> = dirs.into_iter().collect();
        dirs.sort();
        for d in dirs {
            let here: Vec<&Agent> = s.agents.values().filter(|a| a.workspace == d).collect();
            let active = here
                .iter()
                .filter(|a| !a.status.finished() && a.conn != Conn::Lost)
                .count();
            card(ui, if active > 1 { AMBER } else { ACCENT }, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(d.rsplit(['/', '\\']).next().unwrap_or(d))
                            .font(theme::semibold(14.5)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if active > 1 {
                            pill(ui, &format!("{active} agents active here"), AMBER);
                        }
                    });
                });
                dim_mono(ui, d);
                dim(
                    ui,
                    here.iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                );
                match s.workspaces.get(d) {
                    None => dim(ui, "Reading git status…"),
                    Some(w) if !w.git => dim(ui, "Not a git repository."),
                    Some(w) => {
                        dim(
                            ui,
                            format!(
                                "Branch {} · {} uncommitted change(s)",
                                w.branch,
                                w.changed.len()
                            ),
                        );
                        for f in w.changed.iter().take(8) {
                            dim_mono(ui, f);
                        }
                        if w.changed.len() > 8 {
                            dim(ui, format!("and {} more", w.changed.len() - 8));
                        }
                    }
                }
            });
        }
    }

    fn tasks_tab(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        let mut p = self.procs.lock().unwrap();
        group(ui, "", |ui| {
            row(
                ui,
                "Run at the same time",
                &format!(
                    "{} of {} slots in use. Queued tasks start as slots free up.",
                    p.running(),
                    cfg.max_parallel
                ),
                |ui| {
                    ui.add(egui::DragValue::new(&mut cfg.max_parallel).range(1..=64));
                },
            );
        });
        if p.queue.is_empty() {
            empty(
                ui,
                "The queue is empty",
                "Use “Add to queue” on Run > Launch.",
            );
            return;
        }
        let mut remove = None;
        let cpu = self.store.lock().unwrap().system.cpu;
        let running = p.running_names();
        let queue: Vec<&Spec> = p.queue.iter().collect();
        for (i, t) in p.queue.iter().enumerate() {
            let waiting = acc_core::procs::waiting_for(t, &queue[..i], &running, cpu);
            card(ui, DIM, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if t.name.is_empty() { &t.cmd } else { &t.name })
                            .font(theme::semibold(14.0)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, "Remove", Kind::Ghost).clicked() {
                            remove = Some(i);
                        }
                        pill(ui, &format!("#{}", i + 1), DIM);
                    });
                });
                dim_mono(ui, &t.cmd);
                pro::queue_note(ui, t, waiting.clone());
            });
        }
        if let Some(i) = remove {
            p.queue.remove(i);
        }
    }

    fn launch_tab(&mut self, ui: &mut egui::Ui) {
        let (mut start, mut queue) = (false, false);
        let spec = &mut self.spec;
        group(ui, "NEW AGENT", |ui| {
            block(ui, |ui| {
                ui.label(RichText::new("Name").font(theme::semibold(13.0)));
                ui.add(
                    egui::TextEdit::singleline(&mut spec.name)
                        .hint_text("e.g. Nightly research")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                ui.label(RichText::new("Command").font(theme::semibold(13.0)));
                let r = ui.add(
                    egui::TextEdit::singleline(&mut spec.cmd)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("e.g. python agent.py --task refactor")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                ui.label(RichText::new("Working directory").font(theme::semibold(13.0)));
                ui.add(
                    egui::TextEdit::singleline(&mut spec.dir)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("optional; defaults to where the HUD was started")
                        .desired_width(f32::INFINITY),
                );
                pro::queue_options(ui, spec, acc_core::license::current().pro());
                ui.add_space(8.0);
                start = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    start |= button(ui, "Start agent", Kind::Primary).clicked();
                    queue = button(ui, "Add to queue", Kind::Ghost).clicked();
                });
            });
        });
        if start {
            let started = self
                .procs
                .lock()
                .unwrap()
                .spawn(&self.store, &self.wake, &self.spec);
            match started {
                Ok(_) => {
                    self.err = None;
                    self.spec.name.clear();
                    self.spec.cmd.clear();
                    self.go(Page::Board);
                }
                Err(e) => self.err = Some(e),
            }
        } else if queue {
            if self.spec.cmd.trim().is_empty() {
                self.err = Some("Enter a command to run".into());
            } else {
                self.procs
                    .lock()
                    .unwrap()
                    .queue
                    .push_back(self.spec.clone());
                self.err = None;
                self.spec.name.clear();
                self.spec.cmd.clear();
                self.go(Page::Queue);
            }
        }
        group(ui, "TIPS", |ui| {
            block(ui, |ui| {
                dim(
                    ui,
                    "The command runs in your shell. Its output streams into the agent card, and it can report progress with:",
                );
                dim_mono(
                    ui,
                    "acc emit agent.progress $ACC_AGENT_ID --progress 40 --task \"Indexing\"",
                );
                ui.add_space(4.0);
                dim(
                    ui,
                    "To watch a command you start in your own terminal instead:",
                );
                dim_mono(ui, "acc run --name \"Codex\" -- codex");
            });
        });
    }

    fn general_page(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        group(ui, "WINDOW", |ui| {
            row(
                ui,
                "Start hidden in the tray",
                "Open from the tray icon or the hotkey.",
                |ui| {
                    toggle(ui, &mut cfg.start_hidden, "Start hidden in the tray");
                },
            );
            row(ui, "Start when I log in", "", |ui| {
                if toggle(ui, &mut self.autostart, "Start when I log in").changed()
                    && let Err(e) = shell::set_autostart(self.autostart)
                {
                    self.err = Some(format!("Autostart: {e}"));
                    self.autostart = shell::autostart_enabled();
                }
            });
            row(
                ui,
                "Opacity",
                "Applies the next time the HUD starts. Needs a compositing desktop.",
                |ui| {
                    ui.add(
                        egui::Slider::new(&mut cfg.opacity, 0.3..=1.0)
                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                    );
                },
            );
            row(
                ui,
                "Show / hide hotkey",
                "For example ctrl+alt+KeyA. Applies the next time the HUD starts.",
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut cfg.hotkey)
                            .desired_width(140.0)
                            .font(egui::TextStyle::Monospace),
                    );
                },
            );
        });
        group(ui, "NOTIFICATIONS", |ui| {
            row(
                ui,
                "Show notifications from",
                "Approvals and failures are always shown. Mute single agents from their card.",
                |ui| {
                    egui::ComboBox::from_id_salt("min-sev")
                        .width(100.0)
                        .selected_text(cfg.min_severity.label())
                        .show_ui(ui, |ui| {
                            for s in [Severity::Info, Severity::Warning, Severity::Critical] {
                                ui.selectable_value(&mut cfg.min_severity, s, s.label());
                            }
                        });
                },
            );
        });
        group(ui, "SYSTEM", |ui| {
            let (tray_ok, tray) = match &self.shell.tray {
                Ok(()) => (
                    true,
                    "Closing the window hides it to the tray; quit from the tray menu.".to_string(),
                ),
                Err(e) => (
                    false,
                    format!("Unavailable ({e}). Closing the window quits."),
                ),
            };
            row(ui, "Tray icon", &tray, |ui| {
                pill(
                    ui,
                    if tray_ok { "active" } else { "off" },
                    if tray_ok { ACCENT } else { AMBER },
                );
            });
            let (hk_ok, hk) = match &self.shell.hotkey {
                Ok(l) => (true, format!("{l} is registered.")),
                Err(e) => (false, e.clone()),
            };
            row(ui, "Hotkey", &hk, |ui| {
                pill(
                    ui,
                    if hk_ok { "active" } else { "off" },
                    if hk_ok { ACCENT } else { AMBER },
                );
            });
        });
    }

    fn alert_rules_page(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        dim(
            ui,
            "Get an alert when an agent goes past a limit. 0 turns a limit off.",
        );
        group(ui, "LIMITS PER AGENT", |ui| {
            row(
                ui,
                "CPU",
                "Percent of one core used by one agent process.",
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut cfg.cpu_alert)
                            .range(0.0..=6400.0)
                            .suffix(" %"),
                    );
                },
            );
            row(ui, "Memory", "Used by one agent process.", |ui| {
                ui.add(
                    egui::DragValue::new(&mut cfg.mem_alert_mb)
                        .range(0..=1_000_000)
                        .suffix(" MB"),
                );
            });
            row(ui, "Run time", "How long an agent may run.", |ui| {
                ui.add(
                    egui::DragValue::new(&mut cfg.runaway_mins)
                        .range(0..=100_000)
                        .suffix(" min"),
                );
            });
            row(ui, "Spend", "What an agent may report spending.", |ui| {
                ui.add(
                    egui::DragValue::new(&mut cfg.budget_usd)
                        .range(0.0..=100_000.0)
                        .speed(0.1)
                        .prefix("$"),
                );
            });
        });
    }

    fn approval_rules_page(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        group(ui, "CLAUDE CODE", |ui| {
            row(
                ui,
                "Ask before",
                "Default gate for acc hook: which tool calls wait for your answer.",
                |ui| {
                    egui::ComboBox::from_id_salt("gate")
                        .width(100.0)
                        .selected_text(cfg.gate.as_str())
                        .show_ui(ui, |ui| {
                            for g in ["off", "bash", "mutating", "all"] {
                                ui.selectable_value(&mut cfg.gate, g.to_string(), g);
                            }
                        });
                },
            );
            row(
                ui,
                "Wait for my answer",
                "Nothing is ever approved by a timeout.",
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut cfg.gate_timeout)
                            .range(5..=3600)
                            .suffix(" s"),
                    );
                },
            );
        });
        group(ui, "ALLOWED WITHOUT ASKING", |ui| {
            block(ui, |ui| {
                dim(
                    ui,
                    "Actions that match a rule are approved at once (* matches anything). High-risk actions are always asked.",
                );
                let mut drop = None;
                for (i, p) in cfg.allow_patterns.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, theme::icon::TRASH, "Remove this rule", false)
                                .clicked()
                            {
                                drop = Some(i);
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    dim_mono(ui, p);
                                },
                            );
                        });
                    });
                }
                if let Some(i) = drop {
                    cfg.allow_patterns.remove(i);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let add = button(ui, "Add rule", Kind::Ghost).clicked();
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.pattern)
                                .hint_text("$ cargo test*")
                                .desired_width(f32::INFINITY)
                                .font(egui::TextStyle::Monospace),
                        );
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (add || enter) && !self.pattern.trim().is_empty() {
                            cfg.allow_patterns
                                .push(std::mem::take(&mut self.pattern).trim().to_string());
                        }
                    });
                });
            });
        });
        let pro = acc_core::license::current().pro();
        pro_panel(ui, |ui| pro::deny_rules(ui, cfg, pro));
        pro_panel(ui, |ui| pro::rule_packs(ui, cfg, pro));
    }

    fn pro_page(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        let status = acc_core::license::current();
        group(ui, "LICENCE", |ui| {
            row(ui, "Status", &status.label(), |ui| {
                pill(
                    ui,
                    if status.pro() { "Pro" } else { "Free" },
                    if status.pro() { ACCENT } else { AMBER },
                );
            });
            if !matches!(status, acc_core::license::Status::Community) {
                block(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if matches!(status, acc_core::license::Status::Licensed(_))
                                && button(ui, "Remove", Kind::Ghost).clicked()
                            {
                                self.license_msg =
                                    Some(acc_core::license::deactivate().map(|()| {
                                        "Licence removed from this computer.".to_string()
                                    }));
                            }
                            if button(ui, "Activate", Kind::Primary).clicked() {
                                self.license_msg = Some(
                                    acc_core::license::activate(self.license_key.trim())
                                        .map(|s| s.label()),
                                );
                                self.license_key.clear();
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut self.license_key)
                                    .hint_text("Licence key, ACC1-…")
                                    .desired_width(f32::INFINITY)
                                    .font(egui::TextStyle::Monospace),
                            );
                        });
                    });
                    note(ui, &self.license_msg);
                });
            }
        });

        // Pro feature panels from src/ui/pro.rs go here, each in its own card, between the licence and the
        // webhooks. Each panel draws its own heading.
        pro_panel(ui, |ui| pro::automatic_actions(ui, cfg, status.pro()));
        pro_panel(ui, |ui| pro::protected_files(ui, cfg, status.pro()));
        let locks = self.store.lock().unwrap().live_locks();
        pro_panel(ui, |ui| pro::file_locks(ui, cfg, &locks, status.pro()));
        let spaces: Vec<String> = self
            .store
            .lock()
            .unwrap()
            .agents
            .values()
            .map(|a| a.workspace.clone())
            .filter(|w| !w.is_empty() && !acc_core::remote::scoped_path(w))
            .collect();
        pro_panel(ui, |ui| pro::undo_points(ui, cfg, &spaces, status.pro()));
        let remotes = self.store.lock().unwrap().remote_state.clone();
        pro_panel(ui, |ui| {
            pro::remote_machines(ui, cfg, &remotes, status.pro())
        });
        let mut link = self.store.lock().unwrap().phone_link.clone();
        let had = link.clone();
        pro_panel(ui, |ui| {
            pro::phone_approvals(ui, cfg, &mut link, status.pro())
        });
        if link != had {
            self.store.lock().unwrap().phone_link = link;
        }

        group(ui, "WEBHOOKS", |ui| {
            block(ui, |ui| {
                dim(
                    ui,
                    "Send notifications to Slack, Discord, ntfy (phone push) or any JSON endpoint.",
                );
                if !status.pro() && !cfg.webhooks.is_empty() {
                    ui.label(
                        RichText::new("Webhooks are paused until a Pro licence is active.")
                            .size(12.0)
                            .color(AMBER),
                    );
                }
            });
            let mut drop = None;
            for (i, h) in cfg.webhooks.iter_mut().enumerate() {
                block(ui, |ui| {
                    ui.horizontal(|ui| {
                        toggle(ui, &mut h.enabled, "Webhook on");
                        ui.label(
                            RichText::new(format!("{:?}", h.kind)).font(theme::semibold(13.0)),
                        );
                        dim_mono(ui, acc_core::webhook::host_of(&h.url));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, theme::icon::TRASH, "Remove this webhook", false)
                                .clicked()
                            {
                                drop = Some(i);
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        dim(ui, "Send from");
                        egui::ComboBox::from_id_salt(("hook-sev", i))
                            .width(90.0)
                            .selected_text(h.min_severity.label())
                            .show_ui(ui, |ui| {
                                for s in [Severity::Info, Severity::Warning, Severity::Critical] {
                                    ui.selectable_value(&mut h.min_severity, s, s.label());
                                }
                            });
                        ui.checkbox(&mut h.include_details, "Include details").on_hover_text(
                            "Include the action text (commands, paths). Off keeps them on this computer.",
                        );
                    });
                });
            }
            if let Some(i) = drop {
                cfg.webhooks.remove(i);
            }
            block(ui, |ui| {
                ui.label(RichText::new("Add a webhook").font(theme::semibold(13.0)));
                ui.horizontal(|ui| {
                    use acc_core::webhook::Kind as K;
                    egui::ComboBox::from_id_salt("hook-kind")
                        .width(90.0)
                        .selected_text(format!("{:?}", self.hook_kind))
                        .show_ui(ui, |ui| {
                            for k in [K::Slack, K::Discord, K::Ntfy, K::Json] {
                                ui.selectable_value(&mut self.hook_kind, k, format!("{k:?}"));
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.hook_url)
                            .hint_text("https://hooks.slack.com/…")
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace),
                    );
                });
                ui.horizontal(|ui| {
                    let hook = acc_core::webhook::Webhook {
                        url: self.hook_url.trim().to_string(),
                        kind: self.hook_kind,
                        ..Default::default()
                    };
                    let ok = acc_core::webhook::valid_url(&hook.url);
                    if button(ui, "Add webhook", Kind::Primary).clicked() {
                        if ok {
                            cfg.webhooks.push(hook.clone());
                            self.hook_url.clear();
                            self.hook_msg = None;
                        } else {
                            self.hook_msg = Some(Err(
                                "Use an https:// address (http only to this computer).".into(),
                            ));
                        }
                    }
                    if button(ui, "Send test", Kind::Ghost).clicked() {
                        // one short request; the HUD pauses for at most the 8 s timeout
                        self.hook_msg = Some(
                            acc_core::webhook::send(&hook, &acc_core::webhook::sample())
                                .map(|()| "Test alert delivered.".to_string()),
                        );
                    }
                });
                note(ui, &self.hook_msg);
            });
        });
        pro_panel(ui, |ui| pro::daily_digest(ui, cfg, status.pro()));
        pro_panel(ui, |ui| pro::schedules(ui, cfg, status.pro()));
        let mut costs = None;
        pro_panel(ui, |ui| {
            costs = pro::cost_report(ui, status.pro());
            if self.export_costs {
                self.export_status(ui);
            }
        });
        if let Some(csv) = costs {
            self.start_export(ui.ctx(), cfg, Export::Costs(csv));
        }
    }

    fn data_page(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        let ctx = ui.ctx().clone();
        group(ui, "EXPORTS", |ui| {
            let folder = cfg.export_folder();
            let shown = folder
                .as_ref()
                .map_or("no data directory".to_string(), |d| d.display().to_string());
            row(
                ui,
                "Save exports to",
                if cfg.export_dir.trim().is_empty() {
                    "Default folder"
                } else {
                    "Your folder"
                },
                |ui| {
                    let busy = self.folder_job.is_some();
                    if icon_button(ui, theme::icon::FOLDER, "Choose a folder", false).clicked()
                        && !busy
                    {
                        self.pick_folder(&ctx, folder.clone());
                    }
                    if !cfg.export_dir.trim().is_empty()
                        && icon_button(ui, theme::icon::CLOSE, "Back to the default folder", false)
                            .clicked()
                    {
                        cfg.export_dir.clear();
                    }
                },
            );
            block(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut cfg.export_dir)
                        .hint_text(shown)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                )
                .on_hover_text(
                    "Type or paste a folder, or use the folder button. Empty = the default folder.",
                );
            });
            row(
                ui,
                "Ask where to save each time",
                "Shows a Save as box that starts in the folder above.",
                |ui| {
                    toggle(ui, &mut cfg.ask_export_path, "Ask where to save each time");
                },
            );
            row(
                ui,
                "Diagnostic report",
                "Agents, approvals, history and notifications as one JSON file. Credentials are redacted.",
                |ui| {
                    if button(ui, "Export", Kind::Ghost).clicked() {
                        self.start_export(&ctx, cfg, Export::Report);
                    }
                },
            );
            let pro = acc_core::license::current().pro();
            row(
                ui,
                "Audit log",
                if pro {
                    "Every approval, denial, answer and control, with its risk level, as CSV."
                } else {
                    "Every approval, denial, answer and control, as CSV. Part of Pro."
                },
                |ui| {
                    if button(ui, "Export", Kind::Ghost).clicked() {
                        self.start_export(&ctx, cfg, Export::Audit);
                    }
                },
            );
            if !self.export_costs {
                self.export_status(ui);
            }
        });
        group(ui, "HISTORY", |ui| {
            row(ui, "Keep history for", "", |ui| {
                ui.add(
                    egui::DragValue::new(&mut cfg.retention_days)
                        .range(1..=3650)
                        .suffix(" days"),
                );
            });
            row(
                ui,
                "Remove finished agents after",
                "0 keeps them on the board.",
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut cfg.stale_hours)
                            .range(0..=8760)
                            .suffix(" h"),
                    );
                },
            );
            if let Some(d) = acc_core::config::data_dir() {
                row(
                    ui,
                    "Data and settings folder",
                    &d.display().to_string(),
                    |ui| {
                        if icon_button(ui, theme::icon::OPEN, "Open this folder", false).clicked()
                            && let Err(e) = open_folder(&d)
                        {
                            self.err = Some(e);
                        }
                    },
                );
            }
        });
        group(ui, "LOCAL API", |ui| {
            row(
                ui,
                "Listen address",
                "Loopback only. Applies the next time the HUD starts.",
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut cfg.addr)
                            .desired_width(140.0)
                            .font(egui::TextStyle::Monospace),
                    );
                },
            );
            if !cfg
                .addr
                .parse::<std::net::SocketAddr>()
                .is_ok_and(|a| a.ip().is_loopback())
            {
                block(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Not a loopback address such as 127.0.0.1:7777. It will not be saved.",
                        )
                        .size(12.0)
                        .color(DANGER),
                    );
                });
            }
            row(
                ui,
                "Only registered agents",
                "Accept events only from ids handed out by POST /register.",
                |ui| {
                    toggle(ui, &mut cfg.require_registration, "Only registered agents");
                },
            );
            row(ui, "Requests per second", "", |ui| {
                ui.add(egui::DragValue::new(&mut cfg.rate_limit).range(1..=100_000));
            });
        });
    }

    /// While a file box is open, an always-on-top HUD could cover it: drop to a normal window until it closes.
    fn dialog_opened(&self, ctx: &egui::Context) {
        if self.pinned.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level(false)));
        }
    }

    fn dialog_closed(&self, ctx: &egui::Context) {
        if self.pinned.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level(true)));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    fn pick_folder(&mut self, ctx: &egui::Context, start: Option<PathBuf>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx2 = ctx.clone();
        self.dialog_opened(ctx);
        run_dialog(move || {
            let mut d = rfd::FileDialog::new().set_title("Save exports to");
            if let Some(s) = start.filter(|s| s.is_dir()) {
                d = d.set_directory(s);
            }
            let _ = tx.send(d.pick_folder());
            ctx2.request_repaint();
        });
        self.folder_job = Some((rx, Instant::now()));
    }

    /// Where an export stands: waiting for the Save as box, saved (with Show in folder), or failed.
    fn export_status(&mut self, ui: &mut egui::Ui) {
        if self.export_job.is_some() || self.export_msg.is_some() {
            block(ui, |ui| {
                if self.export_job.is_some() {
                    dim(ui, "Waiting for the Save as box…");
                }
                match &self.export_msg {
                    Some(Ok(p)) => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(theme::icon::OK)
                                    .font(theme::icons(14.0))
                                    .color(ACCENT),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("Saved {}", p.display()))
                                        .monospace()
                                        .size(11.0)
                                        .color(DIM),
                                )
                                .truncate(),
                            );
                        });
                        let dir = p.parent().map(|d| d.to_path_buf());
                        if let Some(dir) = dir
                            && button(ui, "Show in folder", Kind::Ghost).clicked()
                            && let Err(e) = open_folder(&dir)
                        {
                            self.export_msg = Some(Err(e));
                        }
                    }
                    Some(Err(e)) => {
                        ui.label(
                            RichText::new(format!("Export failed: {e}"))
                                .size(12.0)
                                .color(DANGER),
                        );
                    }
                    None => {}
                }
            });
        }
    }

    /// Export the diagnostic report, or (Pro) the audit log or cost report: to the export folder, or through a Save as box.
    fn start_export(&mut self, ctx: &egui::Context, cfg: &Config, what: Export) {
        if self.export_job.is_some() {
            return;
        }
        self.export_costs = matches!(what, Export::Costs(_));
        let audit = matches!(what, Export::Audit);
        let body = if let Export::Costs(csv) = what {
            csv
        } else if audit {
            if !acc_core::license::current().pro() {
                self.export_msg = Some(Err("the audit log export is part of Pro.".into()));
                return;
            }
            match acc_core::audit::csv() {
                Ok(b) => b,
                Err(e) => {
                    self.export_msg = Some(Err(e));
                    return;
                }
            }
        } else {
            self.store.lock().unwrap().export_json()
        };
        let (stem, ext, kind, title) = match (audit, self.export_costs) {
            (true, _) => ("audit", "csv", "CSV", "Export audit log"),
            (_, true) => ("costs", "csv", "CSV", "Export cost report"),
            _ => ("report", "json", "JSON", "Export diagnostic report"),
        };
        let name = acc_core::store::export_name(stem, ext);
        let Some(dir) = cfg.export_folder() else {
            self.export_msg = Some(Err("no data directory".into()));
            return;
        };
        if !cfg.ask_export_path {
            self.export_msg = Some(acc_core::config::write_export(&dir.join(name), &body));
            return;
        }
        let _ = std::fs::create_dir_all(&dir); // so the box can open there
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx2 = ctx.clone();
        self.dialog_opened(ctx);
        self.export_msg = None;
        run_dialog(move || {
            let file = rfd::FileDialog::new()
                .set_title(title)
                .set_directory(&dir)
                .set_file_name(&name)
                .add_filter(kind, &[ext])
                .save_file();
            let _ = tx.send(
                file.map(|f| acc_core::config::write_export(&f, &body))
                    .transpose(),
            );
            ctx2.request_repaint();
        });
        self.export_job = Some((rx, Instant::now()));
    }

    /// Collect answers from file boxes that were open.
    fn poll_dialogs(&mut self, ctx: &egui::Context, cfg: &mut Config) {
        // A box that "closes" within a moment without an answer most likely never opened
        // (for example Linux without an xdg-desktop-portal).
        const NO_BOX: &str = "No Save as box could open on this desktop. Turn off \"Ask where to save each time\" to save straight to the folder above, or type a folder there.";
        if let Some((rx, t)) = &self.export_job {
            let quick = t.elapsed() < Duration::from_millis(700);
            match rx.try_recv() {
                Ok(r) => {
                    self.export_msg = match r.transpose() {
                        None if quick => Some(Err(NO_BOX.into())),
                        m => m, // None: cancelled
                    };
                    self.export_job = None;
                    self.dialog_closed(ctx);
                }
                Err(TryRecvError::Disconnected) => {
                    self.export_job = None;
                    self.dialog_closed(ctx);
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some((rx, t)) = &self.folder_job {
            let quick = t.elapsed() < Duration::from_millis(700);
            match rx.try_recv() {
                Ok(pick) => {
                    match pick {
                        Some(d) => cfg.export_dir = d.display().to_string(),
                        None if quick => {
                            self.export_msg = Some(Err(
                                "No folder box could open on this desktop. Type or paste the folder instead.".into(),
                            ))
                        }
                        None => {}
                    }
                    self.folder_job = None;
                    self.dialog_closed(ctx);
                }
                Err(TryRecvError::Disconnected) => {
                    self.folder_job = None;
                    self.dialog_closed(ctx);
                }
                Err(TryRecvError::Empty) => {}
            }
        }
    }
}

impl App {
    /// Ctrl+1..5 open a section (at its last page), Ctrl+Tab / Ctrl+Shift+Tab step through its pages.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) {
                self.step_page(-1);
            } else if i.consume_key(Modifiers::CTRL, Key::Tab) {
                self.step_page(1);
            }
            for (n, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5]
                .into_iter()
                .enumerate()
            {
                if i.consume_key(Modifiers::COMMAND, k) {
                    self.go(self.last[n]);
                }
            }
        });
    }

    /// Problems card, then the open page. Returns true when the problems were dismissed.
    fn content(
        &mut self,
        ui: &mut egui::Ui,
        store: &Arc<Mutex<Store>>,
        cfg: &mut Config,
        acts: &mut Vec<Act>,
    ) -> bool {
        let mut dismiss = false;
        {
            let s = store.lock().unwrap();
            if section_of(self.page) == 0 {
                self.counts(ui, &s);
                ui.add_space(8.0);
            }
            let mut problems: Vec<String> = s.problems.clone();
            problems.extend(self.err.clone());
            if !problems.is_empty() {
                card(ui, DANGER, |ui| {
                    for p in &problems {
                        ui.label(
                            RichText::new(p)
                                .size(12.0)
                                .color(Color32::from_rgb(0xFC, 0xA5, 0xA5)),
                        );
                    }
                    dismiss = button(ui, "Dismiss", Kind::Ghost).clicked();
                });
            }
        }
        egui::ScrollArea::vertical()
            .id_salt(self.page)
            .auto_shrink([false, false])
            .show(ui, |ui| match self.page {
                Page::Board => self.agents_tab(ui, &store.lock().unwrap(), acts),
                Page::Approvals => self.approvals_tab(ui, &store.lock().unwrap(), acts),
                Page::Feed => self.activity_tab(ui, &store.lock().unwrap()),
                Page::Alerts => self.alerts_tab(ui, &store.lock().unwrap(), cfg),
                Page::Replay => pro::replay(ui, acc_core::license::current().pro()),
                Page::Launch => self.launch_tab(ui),
                Page::Queue => self.tasks_tab(ui, cfg),
                Page::Resources => self.resources_tab(ui, &store.lock().unwrap()),
                Page::Workspaces => self.workspaces_tab(ui, &store.lock().unwrap()),
                Page::General => self.general_page(ui, cfg),
                Page::AlertRules => self.alert_rules_page(ui, cfg),
                Page::ApprovalRules => self.approval_rules_page(ui, cfg),
                Page::Pro => self.pro_page(ui, cfg),
                Page::Data => self.data_page(ui, cfg),
            });
        dismiss
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        let o = self.store.lock().unwrap().cfg.opacity;
        let [r, g, b, _] = theme::BG.to_normalized_gamma_f32();
        [r * o, g * o, b * o, o] // premultiplied
    }

    /// Window size and position are written soon after they change, so they survive a kill or a logout.
    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(5)
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        crate::shutdown(&self.store, &self.procs);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.ctx().request_repaint_after(Duration::from_secs(1)); // keep ages and countdowns fresh while visible
        let store = self.store.clone();
        // Closing the window hides it to the tray, but only if a tray really exists (else the user could never get back).
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested())
            && self.shell.tray.is_ok()
            && !self.quitting.load(Ordering::SeqCst)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.visible.store(false, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        self.restartable = self.procs.lock().unwrap().restartable();

        let mut acts = vec![];
        let mut toggle = None;
        let mut dismiss = false;
        let before = store.lock().unwrap().cfg.clone();
        let mut cfg = before.clone();
        self.poll_dialogs(&ctx, &mut cfg);
        let full = ui.max_rect();
        if before.compact {
            egui::Frame::new()
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    let s = store.lock().unwrap();
                    toggle = self.top_bar(ui, &s);
                    self.counts(ui, &s);
                    if let Some(ap) = s.pending_approvals().next() {
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{} asks: {}", ap.agent, ap.detail))
                                    .size(12.0)
                                    .color(ORANGE),
                            )
                            .truncate(),
                        );
                    }
                });
        } else if full.width() >= SIDEBAR_FROM {
            self.shortcuts(&ctx);
            let side =
                egui::Rect::from_min_max(full.min, egui::pos2(full.min.x + SIDEBAR_W, full.max.y));
            ui.painter().rect_filled(side, 0.0, theme::SIDEBAR);
            ui.painter()
                .vline(side.max.x, side.y_range(), Stroke::new(1.0, BORDER));
            {
                let s = store.lock().unwrap();
                let mut nav = ui.new_child(
                    egui::UiBuilder::new().max_rect(side.shrink2(egui::vec2(10.0, 14.0))),
                );
                self.sidebar(&mut nav, &s);
            }
            let main = egui::Rect::from_min_max(egui::pos2(side.max.x, full.min.y), full.max)
                .shrink2(egui::vec2(18.0, 14.0));
            let mut body = ui.new_child(egui::UiBuilder::new().max_rect(main));
            toggle = self.page_bar(&mut body, false);
            dismiss = self.content(&mut body, &store, &mut cfg, &mut acts);
        } else {
            self.shortcuts(&ctx);
            egui::Frame::new()
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    {
                        let s = store.lock().unwrap();
                        toggle = self.top_bar(ui, &s);
                        self.tab_bar(ui, &s);
                    }
                    ui.add_space(6.0);
                    dismiss = self.content(ui, &store, &mut cfg, &mut acts);
                });
        }
        if dismiss {
            store.lock().unwrap().problems.clear();
            self.err = None;
        }
        if cfg != before {
            let mut s = store.lock().unwrap();
            let ok_addr = cfg
                .addr
                .parse::<std::net::SocketAddr>()
                .is_ok_and(|a| a.ip().is_loopback());
            s.cfg = cfg.clone();
            // Never write an address that would expose the API beyond this machine.
            let to_save = if ok_addr {
                cfg
            } else {
                Config {
                    addr: before.addr.clone(),
                    ..cfg
                }
            };
            if let Err(e) = to_save.save() {
                s.problems.push(e);
            }
        }
        self.run_acts(acts);
        if let Some(c) = toggle {
            self.set_compact(&ctx, c);
        }
    }
}
