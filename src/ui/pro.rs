//! Settings panels for Pro features. Kept apart from the main layout so each one is a single
//! call from `ui.rs`.
use super::{AMBER, DIM, Kind, button, dim, dim_mono, section};
use acc_core::config::Config;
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
