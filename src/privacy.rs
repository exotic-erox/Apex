//! Privacy & security page, storage usage and quality presets.
use crate::*;
use eframe::egui::{self, vec2, Sense, Stroke, Ui};
use player::{GREEN, LINE};
use std::os::unix::fs::PermissionsExt;

/// An on/off setting stored as one small file.
fn toggle(ui: &mut Ui, msg: &mut String, key: &str, name: &str, hint: &str, def: &str) {
    ui::row(ui, name, hint, |ui| {
        let on = extra::opt(key, def) == "on";
        if ui::switch(ui, on) { if let Err(e) = extra::set_opt(key, if on { "off" } else { "on" }) { *msg = e } }
    });
}
fn size(dir: &str) -> u64 { fs::read_dir(clips_dir().join(dir)).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum() }
pub fn usage(ui: &mut Ui) {
    let parts = [("Clips", "Clips"), ("Screenshots", "Screenshots"), ("GIFs", "GIFs"), ("Trash", ".trash")].map(|(n, d)| (n, size(d)));
    let total: u64 = parts.iter().map(|p| p.1).sum();
    for (name, bytes) in parts {
        ui.label(format!("{name}  ·  {:.1} MB", bytes as f64 / 1e6));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
        ui.painter().rect_filled(r, 3, LINE);
        let mut fill = r;
        fill.set_width(r.width() * bytes as f32 / total.max(1) as f32);
        ui.painter().rect_filled(fill, 3, GREEN);
    }
}
impl App {
    pub fn presets(&mut self, ui: &mut Ui, c: &mut Cfg) {
        let all = [("Light", "720p · 30 FPS", "1280x720", 30, "medium"), ("Standard", "1080p · 60 FPS", "1920x1080", 60, "high"), ("Max", "Native · 60 FPS", "native", 60, "very_high")];
        ui.columns(3, |cols| for (ui, (name, hint, size, fps, q)) in cols.iter_mut().zip(all) {
            let on = c.size == size && c.fps == fps && c.quality == q;
            let text = egui::RichText::new(format!("{name}\n{hint}"));
            if ui.add_sized([ui.available_width(), 56.0], egui::Button::new(text).stroke(Stroke::new(1.5_f32, if on { GREEN } else { LINE }))).clicked() { (c.size, c.fps, c.quality) = (size.into(), fps, q.into()) }
        });
    }
    pub fn privacy(&mut self, ui: &mut Ui, c: &mut Cfg) {
        ui::card(ui, "What gets captured", |ui| {
            ui.add_enabled_ui(self.rec.is_none(), |ui| for (dev, name, hint, def) in [(&mut c.mic, "Record microphone", "Off keeps your voice out of new clips", "default_input"), (&mut c.desktop, "Record desktop sound", "Includes calls and music", "default_output")] {
                ui::row(ui, name, hint, |ui| if ui::switch(ui, dev != "off") { *dev = if dev == "off" { def.into() } else { "off".into() } });
            });
            toggle(ui, &mut self.msg, "cursor", "Show mouse cursor", "Applies next time capture starts", "on");
        });
        ui::card(ui, "What others see", |ui| {
            toggle(ui, &mut self.msg, "discord", "Discord activity", "Show that you are using Apex", "on");
            toggle(ui, &mut self.msg, "discord_game", "Show game on Discord", "Game name and picture", "on");
            toggle(ui, &mut self.msg, "clean", "Strip metadata from exports", "Removes recorder and date details", "on");
        });
        ui::card(ui, "On this computer", |ui| {
            toggle(ui, &mut self.msg, "tags", "Remember games on clips", "Kept in a local file only", "on");
            ui::row(ui, "Forget game history", "Removes all game labels", |ui| if ui.button("Clear").clicked() {
                self.msg = fs::write(conf().with_file_name("games"), "").err().map_or("Game history cleared".into(), |e| e.to_string());
                self.scanned = None;
            });
            ui::row(ui, "Private clips folder", "Other users on this PC cannot open it", |ui| {
                let dir = clips_dir();
                let on = fs::metadata(&dir).is_ok_and(|m| m.permissions().mode() & 0o077 == 0);
                if ui::switch(ui, on) { if let Err(e) = fs::set_permissions(&dir, fs::Permissions::from_mode(if on { 0o755 } else { 0o700 })) { self.msg = e.to_string() } }
            });
        });
    }
}
