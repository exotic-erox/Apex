//! Welcome screen, account card and app-wide options.
use crate::{*, extra::*, style::*};
use crate::ui::{card, row, switch};
use eframe::egui::{RichText, Ui};
use std::os::unix::fs::MetadataExt;

fn autostart() -> PathBuf { home().join(".config/autostart/apex.desktop") }
fn set_autostart(on: bool) -> Result<(), String> {
    let p = autostart();
    if !on { return fs::remove_file(p).map_err(|e| e.to_string()) }
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(p, format!("[Desktop Entry]\nType=Application\nName=Apex\nExec=\"{}\"\nIcon=apex\n", exe.display()))).map_err(|e| e.to_string())
}
/// Applies the trash age and storage limits. Favorites are never moved.
pub fn tidy() {
    let trash = clips_dir().join(".trash");
    let days: i64 = opt("trash_days", "0").parse().unwrap_or(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    if days > 0 {
        for e in fs::read_dir(&trash).into_iter().flatten().flatten() {
            // ctime changes when a file is moved, so this is time spent in the trash
            if e.metadata().is_ok_and(|m| m.is_file() && now - m.ctime() > days * 86_400) { let _ = fs::remove_file(e.path()); }
        }
    }
    let limit: u64 = opt("cap_gb", "0").parse().unwrap_or(0);
    if limit == 0 { return }
    let keep = fs::read_to_string(conf().with_file_name("favs")).unwrap_or_default();
    let mut clips: Vec<_> = fs::read_dir(folders::sub("Clips")).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok().map(|m| (m.mtime(), m.len(), e.path()))).collect();
    clips.sort();
    let mut total: u64 = clips.iter().map(|c| c.1).sum();
    for (_, size, path) in clips {
        if total <= limit * 1_000_000_000 { break }
        let Some(name) = path.file_name() else { continue };
        if keep.lines().any(|k| name.to_str() == Some(k)) || trash.join(name).exists() { continue }
        if fs::create_dir_all(&trash).and_then(|_| fs::rename(&path, trash.join(name))).is_ok() { total -= size; }
    }
}

impl App {
    fn newest_clip() -> Option<(std::time::SystemTime, PathBuf)> {
        fs::read_dir(folders::sub("Clips")).into_iter().flatten().flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "mp4"))
            .filter_map(|e| e.metadata().ok()?.modified().ok().map(|t| (t, e.path())))
            .max()
    }
    pub(crate) fn extras_tick(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::L)) {
            if let Some((_, p)) = Self::newest_clip() { (self.page, self.filter, self.viewing) = (0, 0, None); self.open(&p); }
        }
        if self.checked.is_some_and(|t| t.elapsed().as_secs() < 2) { return }
        self.checked = Some(std::time::Instant::now());
        if opt("autocopy", "off") != "on" { self.copied = None; return }
        let Some((at, path)) = Self::newest_clip() else { return };
        // wait until the recorder has stopped writing, and never copy a clip from before this was turned on
        if at.elapsed().map_or(true, |d| d.as_secs() < 2) { return }
        if self.copied.replace(at).is_some_and(|old| at > old) && path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Replay")) {
            self.msg = match copy_file(&path) { Ok(()) => "New clip copied".into(), Err(e) => e };
        }
    }
    pub(crate) fn sign_in(&mut self) {
        if self.linking.is_none() { self.linking = Some(account::link()); self.msg = "Finish signing in in your browser".into(); }
    }
    pub(crate) fn account_tick(&mut self, ctx: &egui::Context) {
        let Some(done) = self.linking.as_ref().and_then(|r| r.try_recv().ok()) else {
            if self.linking.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(200)); }
            return
        };
        self.linking = None;
        match done { Ok(()) => { self.msg = "Discord profile updated".into(); if self.welcome { self.finish_welcome() } } Err(e) => self.msg = e }
        self.load_profile(ctx);
    }
    pub(crate) fn load_profile(&mut self, ctx: &egui::Context) {
        self.profile = account::profile();
        self.avatar = self.profile.as_ref().and_then(|p| p.avatar.as_ref()).and_then(|p| image::open(p).ok()).map(|i| {
            let i = i.to_rgba8();
            let img = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
            ctx.load_texture("avatar", img, Default::default())
        });
    }
    pub(crate) fn face(&self, ui: &mut Ui, size: f32) -> egui::Response {
        let (r, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
        match &self.avatar {
            Some(t) => { egui::Image::new(t).corner_radius((size / 2.0) as u8).paint_at(ui, r); }
            None => {
                let letter = self.profile.as_ref().and_then(|p| p.name.chars().next()).unwrap_or('G').to_uppercase().to_string();
                ui.painter().circle_filled(r.center(), size / 2.0, RAISED);
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, letter, medium(size * 0.45), TEXT);
            }
        }
        resp
    }
    fn finish_welcome(&mut self) {
        self.welcome = false;
        if let Err(e) = set_opt("welcome", "1") { self.msg = e }
        if opt("toured", "0") != "1" { self.tour = Some(0) }
    }
    pub(crate) fn welcome_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| { egui::ScrollArea::vertical().show(ui, |ui| ui.vertical_centered(|ui| {
            ui.add_space((ui.ctx().screen_rect().height() * 0.14).min(110.0));
            if let Some(l) = &self.logo { ui.add(egui::Image::new(l).fit_to_exact_size(egui::vec2(72.0, 72.0))); }
            ui.add_space(8.0);
            ui.label(RichText::new("Welcome to Apex").font(head(26.0)).color(TEXT));
            ui.label(RichText::new("Use it on its own, or link Discord to show your name and picture.").color(DIM));
            ui.add_space(20.0);
            let wide = ui.available_width().min(320.0);
            let label = if self.linking.is_some() { "Waiting for the browser…" } else { "Link Discord" };
            if ui.add_enabled(self.linking.is_none(), primary(label).min_size(egui::vec2(wide, 38.0))).clicked() { self.sign_in() }
            if ui.add(egui::Button::new("Continue as guest").min_size(egui::vec2(wide, 38.0))).clicked() { self.linking = None; self.finish_welcome() }
            ui.add_space(12.0);
            ui.set_max_width(460.0);
            ui.label(RichText::new("Apex only reads your name and picture. You can unlink at any time in Settings.").small().color(DIM));
            if !self.msg.is_empty() { ui.label(RichText::new(&self.msg).small().color(TEXT)); }
        })); });
    }
    pub(crate) fn general(&mut self, ui: &mut Ui) {
        card(ui, "Account", |ui| {
            ui.horizontal(|ui| {
                self.face(ui, 52.0);
                ui.vertical(|ui| {
                    let (name, sub) = self.profile.as_ref().map_or(("Guest".into(), "Not linked to Discord".into()), |p| (p.name.clone(), format!("@{}", p.username)));
                    ui.label(RichText::new(name).font(head(16.0)).color(TEXT));
                    ui.label(RichText::new(sub).small().color(DIM));
                });
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if account::linked() {
                    if ui.button("Refresh profile").clicked() && self.linking.is_none() { self.linking = Some(account::refresh()) }
                    if ui.button("Unlink").clicked() { account::unlink(); self.load_profile(ui.ctx()); self.msg = "Discord unlinked".into(); }
                } else if ui.add_enabled(self.linking.is_none(), primary("Link Discord")).clicked() { self.sign_in() }
            });
        });
        self.updates_card(ui);
        card(ui, "App", |ui| {
            row(ui, "Open at login", "Uses XDG autostart. On plain Hyprland add exec-once = apex", |ui| {
                let on = autostart().exists();
                if switch(ui, on) { if let Err(e) = set_autostart(!on) { self.msg = e } }
            });
            row(ui, "Launch animation", "Shown when Apex opens", |ui| {
                let on = opt("intro", "on") == "on";
                if switch(ui, on) { if let Err(e) = set_opt("intro", if on { "off" } else { "on" }) { self.msg = e } }
            });
            let ctx = ui.ctx().clone();
            row(ui, "Interface size", "Makes text and controls bigger or smaller", |ui| {
                let sizes = ["0.9", "1", "1.15", "1.3"];
                let now = opt("zoom", "1");
                if let Some(i) = segmented(ui, "zoom", sizes.iter().position(|s| *s == now), &["90%", "100%", "115%", "130%"], None) {
                    if let Err(e) = set_opt("zoom", sizes[i]) { self.msg = e }
                    ctx.set_zoom_factor(sizes[i].parse().unwrap_or(1.0));
                }
            });
        });
        card(ui, "Clips", |ui| {
            for (name, label, hint) in [("autocopy", "Copy new clips", "Paste straight into a chat with Ctrl+V. Needs wl-clipboard"), ("restart", "Restart replay after a crash", "Starts the recorder again, at most once every 30 seconds")] {
                row(ui, label, hint, |ui| {
                    let on = opt(name, "off") == "on";
                    if switch(ui, on) { if let Err(e) = set_opt(name, if on { "off" } else { "on" }) { self.msg = e } }
                });
            }
        });
        card(ui, "Cleanup", |ui| {
            for (name, label, hint, values, shown) in [("trash_days", "Empty old trash", "Deletes permanently when Apex opens", ["0", "7", "30"], ["Never", "7 days", "30 days"]), ("cap_gb", "Clip storage limit", "When Apex opens, moves the oldest non-favorites to trash", ["0", "20", "50"], ["Off", "20 GB", "50 GB"])] {
                row(ui, label, hint, |ui| {
                    let now = opt(name, "0");
                    if let Some(i) = segmented(ui, name, values.iter().position(|v| *v == now), &shown, None) { if let Err(e) = set_opt(name, values[i]) { self.msg = e } }
                });
            }
        });
    }
}
