use crate::update;
use crate::*;
use crate::extra::*;
#[allow(unused_imports)]
use crate::player::{GREEN, LINE, RED};
use crate::clipping::*;
use eframe::egui::{Align2, FontId, Rect, Sense, Stroke, Ui, vec2, pos2};
use crate::style::*;
use crate::{style, edit, library, panels};
use crate::icons::{self, Icon};
fn auto_file() -> PathBuf { conf().with_file_name("auto") }

pub(crate) fn card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    panel(ui, 18, |ui| {
        ui.horizontal(|ui| {
            if let Some(i) = card_icon(title) {
                let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                chamfer(ui.painter(), r, 8.0, RAISED, Stroke::NONE);
                icons::draw(ui.painter(), i, r.center(), GREEN);
            }
            ui.label(RichText::new(title.to_uppercase()).font(head(14.0)).color(TEXT));
        });
        ui.add_space(8.0);
        add(ui);
    });
    ui.add_space(10.0);
}
fn card_icon(title: &str) -> Option<Icon> {
    Some(match title {
        "Help" => Icon::Help, "Games" => Icon::Game, "Discord activity" => Icon::Chat, "Recording mode" => Icon::Replay,
        "Capture" => Icon::Record, "Clipping" => Icon::Cursor, "Quality" => Icon::Quality, "Audio tracks" | "Levels" => Icon::Audio,
        "Mic test" | "Trigger settings" => Icon::Voice, "Where clips are saved" => Icon::Folder, "Global keybinds (Hyprland)" | "Shortcuts" => Icon::Keys,
        "Account" => Icon::User, "App" => Icon::General, "Clips" => Icon::Clips, "Cleanup" => Icon::Clean, "Getting started" => Icon::Info, "Now" => Icon::Game,
        "What gets captured" => Icon::Record, "Game profiles" => Icon::Game, "Voice history" => Icon::Voice, "Last 14 days" => Icon::Quality, "What others see" => Icon::Eye, "On this computer" => Icon::Drive,
        _ => return None,
    })
}
/// A context-menu entry with its icon in front.
fn item(ui: &mut Ui, icon: Icon, text: &str, color: Color32) -> bool {
    let r = ui.add(egui::Button::new(RichText::new(format!("       {text}")).color(color)).min_size(vec2(210.0, 28.0)));
    icons::draw(ui.painter(), icon, pos2(r.rect.left() + 16.0, r.rect.center().y), color);
    r.clicked()
}
fn section(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(name).font(medium(12.0)).color(DIM));
    ui.horizontal_wrapped(add);
    ui.add_space(12.0);
}
fn key(ui: &mut Ui, k: &str, what: &str) {
    for part in k.split([',', ' ']).filter(|p| !p.is_empty()) {
        egui::Frame::new().fill(RAISED).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(5).inner_margin(egui::Margin::symmetric(7, 2)).show(ui, |ui| ui.label(RichText::new(part).monospace().size(11.0)));
    }
    ui.label(RichText::new(what).color(DIM)); ui.add_space(10.0);
}
pub(crate) fn row(ui: &mut Ui, name: &str, hint: &str, add: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let text = |ui: &mut Ui| { ui.spacing_mut().item_spacing.y = 2.0; ui.label(name); ui.label(RichText::new(hint).small().color(DIM)); };
    if w < 500.0 { ui.vertical(text); ui.horizontal_wrapped(add); } else {
        ui.horizontal(|ui| {
            ui.vertical(|ui| { ui.set_width(w * 0.45); text(ui) });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
        });
    }
    ui.add_space(8.0);
}
pub(crate) fn switch(ui: &mut Ui, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, on, 0.16);
    ui.painter().rect_filled(r, 10, Color32::from_rgb(36, 38, 42).lerp_to_gamma(GREEN, t));
    ui.painter().circle_filled(pos2(r.left() + 10.0 + 16.0 * t, r.center().y), 7.5, Color32::WHITE.lerp_to_gamma(Color32::BLACK, t));
    if resp.has_focus() { ui.painter().rect_stroke(r.expand(2.0), 11, Stroke::new(1.0_f32, GREEN), egui::StrokeKind::Outside); }
    resp.clicked()
}
fn pick(ui: &mut Ui, id: &str, val: &mut String, opts: &[String]) {
    egui::ComboBox::from_id_salt(id).width(ui.available_width().min(220.0)).truncate().selected_text(val.as_str()).show_ui(ui, |ui| for o in opts { ui.selectable_value(val, o.clone(), o); });
}
fn save_cfg(c: &Cfg) -> Result<(), String> {
    let t = [c.secs.to_string(), c.fps.to_string(), c.monitor.clone(), c.codec.clone(), c.desktop.clone(), c.mic.clone(), c.quality.clone(), c.size.clone(), c.split.clone(), c.trigger.clone(), c.mic_vol.to_string(), c.desk_vol.to_string()].join("\n");
    fs::create_dir_all(conf().parent().unwrap()).and_then(|_| fs::write(conf(), t)).map_err(|e| e.to_string())
}
pub(crate) fn spawn_self(args: &[&str], msg: &mut String) {
    match env::current_exe().and_then(|e| Command::new(e).args(args).spawn()) { Ok(mut c) => { std::thread::spawn(move || c.wait()); } Err(e) => *msg = e.to_string() }
}

/// drawtext filters reading from files, so typed text never has to be escaped into the filter graph.
fn captions(text: &[String; 2]) -> Vec<String> {
    let dir = home().join(".cache/apex");
    let font = dir.join("caption.ttf");
    text.iter().zip([("top", "h*0.06"), ("bottom", "h-th-h*0.06")]).filter(|(t, _)| !t.trim().is_empty()).filter_map(|(t, (name, y))| {
        let file = dir.join(format!("caption-{name}.txt"));
        fs::create_dir_all(&dir).and_then(|_| fs::write(&font, include_bytes!("../fonts/ChakraPetch-SemiBold.ttf"))).and_then(|_| fs::write(&file, t.trim())).ok()?;
        // ponytail: size is estimated from the letter count (about 0.75 em each); very wide text may still touch the edges
        let n = t.trim().chars().count().max(1);
        Some(format!("drawtext=fontfile='{}':textfile='{}':expansion=none:fontcolor=white:borderw=2:bordercolor=black:fontsize='min(h/12,w*1.25/{n})':x=(w-tw)/2:y={y}", font.display(), file.display()))
    }).collect()
}

impl App {
    fn poll(&mut self, ctx: &egui::Context) {
        let clipped = self.ripple.is_some_and(|t| t.elapsed().as_secs() < 15);
        let (secs, fps) = self.cfg.as_ref().map_or((60, 60), |c| (c.secs, c.fps));
        let count = || format!("{} in library", self.cache.len());
        let (top, line) = match (&self.rec, self.manual) {
            _ if clipped => ("Apex clipping", format!("Saved the last {secs} seconds")),
            (Some(_), true) => ("Apex recording", format!("{} bookmarks · {fps} FPS", self.marks.len())),
            (Some(_), false) => ("Apex clipping", format!("{secs}s instant replay · {fps} FPS")),
            _ if self.editing.is_some() => ("Editing a screenshot", "Apex image editor".into()),
            _ if self.player.is_some() => ("Watching clips", "Reviewing and trimming".into()),
            _ if self.viewing.is_some() => ("Viewing screenshots", count()),
            _ if ctx.input(|i| !i.focused) => ("Idle", "On the home screen".into()),
            _ if self.page == 1 => ("In settings", "Tuning capture".into()),
            _ => (["Browsing clips", "Browsing favorites", "Managing trash", "Browsing screenshots"][self.filter as usize], count()),
        };
        if self.game_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || while tx.send(games::current()).is_ok() { ctx.request_repaint(); std::thread::sleep(std::time::Duration::from_secs(5)); });
            self.game_rx = Some(rx);
        }
        if let Some(game) = self.game_rx.as_ref().and_then(|r| r.try_recv().ok()) {
            let new = game.is_some() && game.as_ref().map(|g| &g.name) != self.game.as_ref().map(|g| &g.name);
            let old = self.game.as_ref().map(|g| g.name.clone());
            let appeared = game.is_some() && self.game.is_none();
            self.game = game;
            if new && self.rec.is_some() && !self.manual {
                if let Some(c) = &self.cfg {
                    if panels::effective(c, old.as_deref()) != panels::effective(c, self.game.as_ref().map(|g| g.name.as_str())) { self.stop(); self.start(false) }
                }
            }
            // start only when a game first appears, so Stop stays stopped
            if appeared && self.rec.is_none() && opt("auto_game", "off") == "on" { self.start(false) }
        }
        if self.disk_at.is_none_or(|t| t.elapsed().as_secs() >= 30) {
            self.disk_at = Some(std::time::Instant::now());
            let low = library::free_gb(&clips_dir()).filter(|g| *g < 5.0);
            if let (Some(g), None) = (low, self.low) { toast("Disk space is low", &format!("{g:.1} GB left where clips are saved")); }
            self.low = low;
        }
        let saved = match self.clips_saved { 0 => String::new(), 1 => " · 1 clip this session".into(), n => format!(" · {n} clips this session") };
        self.discord.tick(match self.game.as_ref().filter(|_| opt("discord_game", "on") == "on") {
            Some(g) => (format!("Playing {}", g.name), format!("{}{saved}", if self.rec.is_none() { "Apex ready" } else if self.manual { "Recording" } else { "Instant replay on" }), g.logo.clone(), g.name.clone()),
            None => (top.into(), format!("{line}{saved}"), "apex".into(), "Apex · game clipping for Linux".into()),
        });
        if let Ok(c) = fs::read_to_string(cmd_file()) {
            let _ = fs::remove_file(cmd_file());
            if c == "bookmark" { self.bookmark() } else if self.rec.is_some() && self.manual == (c == "record") { self.stop() } else if self.rec.is_none() { self.start(c == "record") } else { self.msg = "Stop the current capture first".into() }
        }
        if let Some(c) = &mut self.rec {
            if let Ok(Some(s)) = c.try_wait() { self.msg = format!("Recorder exited: {s}"); self.rec = None; let _ = fs::remove_file(pid_file());
                if !self.manual && opt("restart", "off") == "on" && self.restarted.is_none_or(|t| t.elapsed().as_secs() >= 30) {
                    self.restarted = Some(std::time::Instant::now());
                    self.start(false);
                }
            }
        }
        if let Some(v) = &mut self.voice {
            if let Ok(Some(_)) = v.try_wait() { self.voice = None; self.msg = "Mic stopped: run `apex listen` in a terminal to see why".into(); }
        }
        if let Some(c) = &mut self.job {
            if let Ok(Some(s)) = c.try_wait() { self.msg = if s.success() { "Export finished".into() } else if s.code().is_none() { "Export cancelled".into() } else { format!("Export failed: {}", export_error()) }; self.job = None; }
        }
        while let Some(l) = self.mic_rx.as_ref().and_then(|r| r.try_recv().ok()) {
            if let Some(v) = l.strip_prefix("L ") { self.level = v.parse::<f32>().unwrap_or(0.0) / 32768.0; self.wave.push(self.level); if self.wave.len() > 64 { self.wave.remove(0); } } else if let Some(t) = l.strip_prefix("H ") { if t.starts_with("clip trigger") { self.hit = Some(std::time::Instant::now()); self.clips_saved += 1 } self.heard = t.into() }
        }
        while let Some((p, i, d)) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = self.pending.saturating_sub(1);
            match i {
                Some(i) => { let t = ctx.load_texture(p.to_string_lossy(), i, Default::default()); self.thumbs.insert(p, Some((t, d))); }
                None => { self.bad.insert(p); }
            }
        }
    }
    /// Seconds of footage so far; paused time is left out.
    fn elapsed(&self) -> f64 { self.since.map_or(0.0, |s| self.paused_at.map_or_else(std::time::Instant::now, |p| p).duration_since(s).as_secs_f64()) }
    fn bookmark(&mut self) {
        if self.rec.is_none() || !self.manual { self.msg = "Bookmarks work during a long recording".into(); return }
        let t = self.elapsed();
        self.marks.push(t);
        toast("Bookmarked", &format!("At {}:{:02}", t as u64 / 60, t as u64 % 60));
    }
    fn clips(&mut self) -> Vec<PathBuf> {
        let dir = match self.filter { 2 => clips_dir().join(".trash"), 3 => folders::sub("Screenshots"), _ => folders::sub("Clips") };
        if self.scanned.is_none_or(|t| t.elapsed().as_secs() >= 2) {
            let ext = if self.filter == 3 { "png" } else { "mp4" };
            let found: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == ext))
                .filter_map(|e| { let m = e.metadata().ok()?; Some((e.path(), (m.len(), m.modified().ok()?))) }).collect();
            self.cache = found.iter().map(|f| f.0.clone()).collect();
            self.meta = found.into_iter().collect();
            self.tags = games::tags(&self.cache);
            self.favs = favs();
            self.scanned = Some(std::time::Instant::now());
            if self.thumb_tx.is_none() { let (tx, rx) = library::thumbs(); (self.thumb_tx, self.rx) = (Some(tx), Some(rx)); }
            for p in &self.cache {
                if self.thumbs.contains_key(p) { continue }
                if self.thumb_tx.as_ref().is_some_and(|t| t.send(p.clone()).is_ok()) { self.thumbs.insert(p.clone(), None); self.pending += 1; }
            }
        }
        let mut v = self.cache.clone();
        if self.by_size { v.sort_by_key(|p| std::cmp::Reverse(self.meta.get(p).map(|m| m.0))) } else { v.sort_by_key(|p| std::cmp::Reverse(self.meta.get(p).map(|m| m.1))) }
        if self.oldest && !self.by_size { v.reverse() }
        let (q, f) = (self.query.to_lowercase(), &self.favs);
        v.retain(|p| { let n = p.file_name().unwrap_or_default().to_string_lossy(); (n.to_lowercase().contains(&q) || self.tags.get(p).is_some_and(|g| g.to_lowercase().contains(&q))) && (self.filter != 1 || f.iter().any(|x| *x == n)) });
        v
    }
    pub(crate) fn open(&mut self, p: &PathBuf) {
        self.rename = p.file_stem().unwrap_or_default().to_string_lossy().into();
        self.confirm = false;
        self.player = Some(Player::open(p, duration(p)));
    }
    fn grid(&mut self, ui: &mut Ui, list: Vec<PathBuf>) {
        if list.is_empty() { ui.add_space(30.0); ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            if let Some(l) = &self.logo {
                let (r, _) = ui.allocate_exact_size(vec2(110.0, 110.0), Sense::hover());
                let t = ui.input(|i| i.time) as f32;
                bird::draw(ui.painter(), l.id(), r.center() + vec2(0.0, 4.0 * (t * 2.0).sin()), 96.0, false, 0.0, t * 6.0, Color32::from_white_alpha(110));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            }
            ui.label(RichText::new("Nothing here yet").size(18.0));
            ui.label(RichText::new("Start replay, then press your clip key").color(DIM));
        }); }
        let room = ui.available_width() - 12.0;
        let cols = (((room + 12.0) / 244.0) as usize).max(1);
        let cw = (room - 12.0 * (cols - 1) as f32) / cols as f32;
        let ph = cw * 9.0 / 16.0;
        let f = self.favs.clone();
        let meta = self.meta.clone();
        let mut over: Option<PathBuf> = None;
        let mut day = "";
        let age = |p: &PathBuf| meta.get(p).and_then(|m| m.1.elapsed().ok()).map_or(0, |d| d.as_secs());
        let group = |p: &PathBuf, by_size: bool| if by_size { "By size" } else if age(p) < 86_400 { "Last 24 hours" } else if age(p) < 604_800 { "This week" } else { "Older" };
        let mut i = 0;
        while i < list.len() {
            let g = group(&list[i], self.by_size);
            if g != day {
                day = g;
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let (m, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
                    chamfer(ui.painter(), m, 4.0, GREEN, Stroke::NONE);
                    ui.label(RichText::new(g.to_uppercase()).font(head(13.0)).color(DIM));
                });
            }
            let row: Vec<_> = list[i..].iter().take(cols).take_while(|p| group(p, self.by_size) == g).cloned().collect();
            i += row.len();
            ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 12.0; for p in &row {
                let (r, resp) = ui.allocate_exact_size(vec2(cw, ph + 54.0), Sense::click());
                if !ui.is_rect_visible(r) { continue }
                let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), 0.18);
                let pic = Rect::from_min_size(r.min, vec2(cw, ph));
                if resp.hovered() && self.filter != 3 { over = Some(p.clone()) }
                chamfer(ui.painter(), r, 16.0, SURFACE.lerp_to_gamma(RAISED, h), Stroke::NONE);
                if let Some(Some((t, d))) = self.thumbs.get(p) {
                    let live = self.hover.as_ref().filter(|x| &x.path == p).and_then(|x| x.tex.as_ref());
                    egui::Image::new(live.unwrap_or(t)).paint_at(ui, pic);
                    if self.filter != 3 {
                        let badge = Rect::from_min_size(pic.right_bottom() - vec2(52.0, 27.0), vec2(44.0, 20.0));
                        chamfer(ui.painter(), badge, 7.0, Color32::from_black_alpha(215), Stroke::NONE);
                        ui.painter().text(badge.center(), Align2::CENTER_CENTER, format!("{}:{:02}", *d as u64 / 60, *d as u64 % 60), FontId::monospace(11.0), Color32::WHITE);
                    }
                } else if self.bad.contains(p) { ui.painter().text(pic.center(), Align2::CENTER_CENTER, "No preview", medium(12.0), DIM); }
                else { spinner(ui.painter(), pic.center(), ui.input(|i| i.time) as f32); }
                let paint = ui.painter();
                clip_top(paint, pic, 16.0, Color32::BLACK);
                paint.hline(r.left()..=r.left() + cw * h, pic.bottom(), Stroke::new(2.0_f32, GREEN));
                let game = self.tags.get(p).map_or("", String::as_str);
                fitted(paint, r.left_bottom() + vec2(12.0, -36.0), &p.file_stem().unwrap_or_default().to_string_lossy(), medium(14.0), TEXT, cw - 24.0);
                fitted(paint, r.left_bottom() + vec2(12.0, -16.0), &format!("{:.1} MB   {game}", meta.get(p).map_or(0.0, |m| m.0 as f64 / 1e6)), FontId::proportional(12.0), DIM, cw - 30.0);
                let mut edge = facet(r, 16.0);
                edge.push(edge[0]);
                paint.add(egui::Shape::line(edge, Stroke::new(1.0_f32, LINE.lerp_to_gamma(GREEN, h))));
                if let Some(n) = self.picked.iter().position(|x| x == p) {
                    let mut sel = facet(r.shrink(1.0), 16.0);
                    sel.push(sel[0]);
                    paint.add(egui::Shape::line(sel, Stroke::new(2.0_f32, GREEN)));
                    paint.circle_filled(pic.right_top() + vec2(-16.0, 16.0), 10.0, GREEN);
                    paint.text(pic.right_top() + vec2(-16.0, 16.0), Align2::CENTER_CENTER, n + 1, medium(11.0), Color32::BLACK);
                }
                if resp.clicked() && self.filter < 2 && (ui.input(|i| i.modifiers.command) || !self.picked.is_empty()) {
                    match self.picked.iter().position(|x| x == p) { Some(n) => { self.picked.remove(n); } None => self.picked.push(p.clone()) }
                }
                else if resp.clicked() { if self.filter == 3 { self.view(ui.ctx(), p); } else { self.open(p); } }
                let file = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let fav = f.contains(&file);
                if fav { icons::draw(ui.painter(), Icon::Star, pic.left_top() + vec2(18.0, 18.0), GREEN); }
                resp.context_menu(|ui| {
                    let (trashed, shot) = (self.filter == 2, self.filter == 3);
                    if !shot && !trashed && item(ui, Icon::Clips, "Select (or Ctrl+click)", TEXT) { if !self.picked.contains(p) { self.picked.push(p.clone()) } ui.close_menu(); }
                    if !shot && !trashed && item(ui, Icon::Star, if fav { "Remove favorite" } else { "Add to favorites" }, TEXT) { if let Err(e) = toggle_fav(&file) { self.msg = e } self.scanned = None; ui.close_menu(); }
                    if item(ui, Icon::Copy, "Copy file (paste in Discord)", TEXT) { self.msg = copy_file(p).err().unwrap_or("Copied. Paste with Ctrl+V".into()); ui.close_menu(); }
                    if item(ui, Icon::Copy, "Copy file path", TEXT) { ui.ctx().copy_text(p.display().to_string()); self.msg = "Path copied".into(); ui.close_menu(); }
                    if !shot && !trashed && self.job.is_none() && item(ui, Icon::Shrink, "Shrink to 10 MB", TEXT) {
                        let len = self.thumbs.get(p).and_then(Option::as_ref).map_or_else(|| duration(p), |t| t.1);
                        match shrink(p, len) { Ok(c) => { self.job = Some(c); self.msg = "Shrinking…".into() } Err(e) => self.msg = e }
                        ui.close_menu();
                    }
                    if item(ui, Icon::Folder, "Show in folder", TEXT) { if let Some(d) = p.parent() { if let Err(e) = Command::new("xdg-open").arg(d).spawn() { self.msg = e.to_string(); } } ui.close_menu(); }
                    if item(ui, Icon::Rename, "Rename", TEXT) { self.renaming = Some((p.clone(), p.file_stem().unwrap_or_default().to_string_lossy().into())); ui.close_menu(); }
                    if trashed && item(ui, Icon::Restore, "Restore", GREEN) {
                        let dest = folders::sub(if p.extension().is_some_and(|x| x == "png") { "Screenshots" } else { "Clips" }).join(&file);
                        if dest.exists() { self.msg = "A file with that name is already there".into() } else if let Err(e) = fs::rename(p, dest) { self.msg = e.to_string() }
                        self.scanned = None; ui.close_menu();
                    }
                    if item(ui, Icon::Trash, if trashed { "Delete permanently" } else { "Move to trash" }, RED) {
                        let bin = clips_dir().join(".trash");
                        let dest = bin.join(&file);
                        let done = if trashed { fs::remove_file(p) } else if dest.exists() { Err(std::io::ErrorKind::AlreadyExists.into()) } else { fs::create_dir_all(&bin).and_then(|_| fs::rename(p, dest)) };
                        if let Err(e) = done { self.msg = e.to_string(); } self.scanned = None; ui.close_menu();
                    }
                });
            } });
            ui.add_space(4.0);
        }
        if self.hover.as_ref().map(|x| &x.path) != over.as_ref() { self.hover = over.map(|p| library::Hover::new(&p)); }
        if let Some(h) = &mut self.hover { h.tick(ui.ctx()) }
    }
    fn selection_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} selected", self.picked.len())).font(medium(13.0)).color(GREEN));
            if ui.add_enabled(self.job.is_none() && self.picked.len() > 1, primary("Merge into montage")).on_hover_text("Joined in the order you picked them").clicked() {
                // montage() expects newest first and reverses it
                let order: Vec<PathBuf> = self.picked.iter().rev().cloned().collect();
                match montage(&order) { Ok(c) => { self.job = Some(c); self.msg = "Building montage…".into(); self.picked.clear() } Err(e) => self.msg = e }
            }
            if ui.button("Favorite").clicked() {
                let have = favs();
                for n in self.picked.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy()) {
                    if !have.iter().any(|x| *x == n) { if let Err(e) = toggle_fav(&n) { self.msg = e } }
                }
                self.picked.clear();
                self.scanned = None;
            }
            if ui.button(RichText::new("Move to trash").color(RED)).clicked() {
                let bin = clips_dir().join(".trash");
                if let Err(e) = fs::create_dir_all(&bin) { self.msg = e.to_string() }
                for p in std::mem::take(&mut self.picked) {
                    let Some(n) = p.file_name() else { continue };
                    let dest = bin.join(n);
                    // never overwrite something already in the trash
                    if dest.exists() { self.msg = "Some files stayed: same name already in trash".into() }
                    else if let Err(e) = fs::rename(&p, dest) { self.msg = e.to_string() }
                }
                self.scanned = None;
            }
            if ui.button("Clear").clicked() { self.picked.clear() }
        });
    }
    fn view(&mut self, ctx: &egui::Context, p: &PathBuf) {
        match image::open(p) {
            Ok(i) => {
                let i = i.to_rgba8();
                let img = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
                self.viewing = Some((p.clone(), ctx.load_texture("view", img, Default::default())));
                self.confirm = false;
            }
            Err(e) => self.msg = format!("Cannot open picture: {e}"),
        }
    }
    fn viewer(&mut self, ui: &mut Ui) {
        let Some((p, tex)) = self.viewing.clone() else { return };
        let list = self.clips();
        let at = list.iter().position(|x| *x == p);
        let (left, right, esc) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::Escape)));
        let mut go = None;
        let mut close = esc;
        ui.horizontal_wrapped(|ui| {
            close |= ui.button("Back").clicked();
            if ui.button("Previous").clicked() || left { go = at.and_then(|i| i.checked_sub(1)); }
            if ui.button("Next").clicked() || right { go = at.map(|i| i + 1); }
            ui.separator();
            if ui.add(primary("Edit")).clicked() { match fs::read(&p).map_err(|e| e.to_string()).and_then(|b| snip::Snip::new(&b, true)) { Ok(s) => self.editing = Some(s), Err(e) => self.msg = e } }
            if ui.button("Copy").clicked() {
                let ok = fs::File::open(&p).and_then(|f| Command::new("wl-copy").args(["--type", "image/png"]).stdin(f).spawn()).is_ok();
                self.msg = if ok { "Picture copied. Paste with Ctrl+V".into() } else { "Could not copy (is wl-clipboard installed?)".into() };
            }
            ui.selectable_value(&mut self.actual, false, "Fit");
            ui.selectable_value(&mut self.actual, true, "100%");
            if ui.button(RichText::new(if self.confirm { "Click again to delete" } else { "Delete" }).color(RED)).clicked() {
                if self.confirm { match fs::remove_file(&p) { Ok(_) => { close = true; self.scanned = None } Err(e) => self.msg = e.to_string() } }
                self.confirm = !self.confirm;
            }
        });
        let size = tex.size_vec2();
        ui.label(RichText::new(format!("{}  ·  {} × {}", p.file_name().unwrap_or_default().to_string_lossy(), size.x, size.y)).color(DIM));
        if self.actual {
            egui::ScrollArea::both().show(ui, |ui| ui.add(egui::Image::new(&tex).fit_to_exact_size(size / ui.ctx().pixels_per_point())));
        } else {
            ui.centered_and_justified(|ui| ui.add(egui::Image::new(&tex).shrink_to_fit()));
        }
        if close { self.viewing = None; }
        if let Some(n) = go.and_then(|i| list.get(i)) { self.view(ui.ctx(), n); }
    }
    fn editor(&mut self, ui: &mut Ui) {
        let Some(pl) = &mut self.player else { return };
        let p = pl.path.clone();
        let (a, b, tracks, vol) = (pl.start, pl.end, pl.tracks, pl.vol);
        let total: f64 = edit::plan((a, b), &pl.edit).iter().map(edit::Seg::secs).sum();
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut back = false;
        ui.horizontal(|ui| {
            back = ui.button("Back").clicked();
            ui.add_sized([(ui.available_width() - 130.0).max(60.0), 30.0], |ui: &mut Ui| ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(RichText::new(&name).font(head(15.0))).truncate())).inner);
            ui.label(RichText::new(format!("Export length {total:.1}s")).font(medium(12.5)).color(GREEN));
        });
        if back { self.player = None; return }
        ui.add_space(6.0);
        let frame = egui::Frame::new().fill(SURFACE).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(12).inner_margin(12);
        let (w, h) = (ui.available_width(), ui.available_height());
        let tools = |ui: &mut Ui| { self.tools(ui, &p, &name, a, b, tracks, vol) };
        if w >= 720.0 || h < 520.0 {
            egui::SidePanel::right("tools").exact_width((w * 0.3).clamp(230.0, 340.0)).resizable(false).frame(frame).show_separator_line(false).show_inside(ui, tools);
        } else {
            egui::TopBottomPanel::bottom("tools-low").exact_height((h * 0.3).clamp(100.0, 220.0)).frame(frame).show_separator_line(false).show_inside(ui, tools);
        }
        egui::TopBottomPanel::bottom("timeline").frame(frame).show_separator_line(false).show_inside(ui, |ui| if let Some(pl) = &mut self.player { pl.timeline(ui) });
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(6)).show_inside(ui, |ui| if let Some(pl) = &mut self.player { pl.preview(ui) });
    }
    fn settings(&mut self, ui: &mut Ui) {
        let before = self.cfg.clone().unwrap();
        let mut c = before.clone();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut devs = s(&["off"]); devs.extend(self.devices.clone());
        if self.rec.is_some() { ui.colored_label(RED, "Stop recording to change capture settings"); }
        let (title, about) = [("Recording", "How Apex captures your gameplay"), ("Audio", "What you hear in your clips"), ("Voice clipping", "Say a phrase or clap to save a clip"), ("Storage", "Where clips and screenshots are kept"), ("Keybinds", "Control Apex from inside any game"), ("Privacy & security", "Choose what Apex captures, shares and remembers"), ("General", "Account, startup and cleanup")][self.tab as usize];
        style::title(ui, title, about);
        match self.tab {
            0 => {
                card(ui, "Help", |ui| row(ui, "Tutorial mode", "A short walkthrough of the app", |ui| if ui.button("Replay tour").clicked() { self.tour = Some(0) }));
                card(ui, "Games", |ui| row(ui, "Start replay when a game opens", "Steam, Roblox (Sober), Minecraft and more", |ui| {
                    let on = opt("auto_game", "off") == "on";
                    if switch(ui, on) { if let Err(e) = set_opt("auto_game", if on { "off" } else { "on" }) { self.msg = e } }
                }));
                card(ui, "Discord activity", |ui| row(ui, "Show on Discord", "Lets friends see what you are doing in Apex", |ui| {
                    let on = opt("discord", "on") == "on";
                    if switch(ui, on) { if let Err(e) = set_opt("discord", if on { "off" } else { "on" }) { self.msg = e } }
                }));
                card(ui, "Recording mode", |ui| row(ui, "Start replay when Apex opens", "Off means you start it yourself", |ui| {
                    let on = auto_file().exists();
                    if switch(ui, on) { let r = if on { fs::remove_file(auto_file()) } else { fs::create_dir_all(conf().parent().unwrap()).and_then(|_| fs::write(auto_file(), "")) }; if let Err(e) = r { self.msg = e.to_string(); } }
                }));
                self.profiles_card(ui);
                ui.add_enabled_ui(self.rec.is_none(), |ui| {
                    card(ui, "Capture", |ui| {
                        row(ui, "Screen", "What gets recorded", |ui| pick(ui, "mon", &mut c.monitor, &self.monitors));
                        slider(ui, "Replay length", "How much a clip saves", egui::Slider::new(&mut c.secs, 5..=1200).suffix(" s"));
                    });
                    card(ui, "Clipping", |ui| for (name, def, label, hint) in [("cursor", "on", "Show mouse cursor", "Applies next time capture starts"), ("fresh", "off", "Fresh buffer after each clip", "Stops two clips repeating the same moment")] {
                        row(ui, label, hint, |ui| { let on = opt(name, def) == "on"; if switch(ui, on) { if let Err(e) = set_opt(name, if on { "off" } else { "on" }) { self.msg = e } } });
                    });
                    card(ui, "Quality", |ui| {
                        self.presets(ui, &mut c);
                        row(ui, "Resolution", "native keeps your screen size", |ui| pick(ui, "size", &mut c.size, &s(&["native", "1920x1080", "1280x720"])));
                        slider(ui, "Frame rate", "", egui::Slider::new(&mut c.fps, 15..=240).suffix(" fps"));
                        row(ui, "Quality", "Higher makes bigger files", |ui| pick(ui, "q", &mut c.quality, &s(&["medium", "high", "very_high", "ultra"])));
                        row(ui, "Codec", "auto is safest", |ui| pick(ui, "k", &mut c.codec, &s(&["auto", "h264", "hevc", "av1"])));
                    });
                });
            }
            1 => {
                ui.add_enabled_ui(self.rec.is_none(), |ui| card(ui, "Audio tracks", |ui| {
                    row(ui, "Desktop audio", "Game and system sound", |ui| pick(ui, "desk", &mut c.desktop, &devs));
                    row(ui, "Microphone", "Your voice", |ui| pick(ui, "mic", &mut c.mic, &devs));
                    row(ui, "Separate audio tracks", "Keep mic and game apart", |ui| if switch(ui, c.split == "on") { c.split = if c.split == "on" { "off" } else { "on" }.into() });
                }));
                card(ui, "Levels", |ui| for (label, val, dev, fallback) in [("Mic volume", &mut c.mic_vol, &c.mic, "@DEFAULT_SOURCE@"), ("Desktop capture volume", &mut c.desk_vol, &c.desktop, "@DEFAULT_MONITOR@")] {
                    let r = slider(ui, label, "Changes the system volume", egui::Slider::new(val, 0..=150).suffix("%"));
                    if (r.drag_stopped() || r.lost_focus()) && dev != "off" {
                        let d = if dev.starts_with("default_") { fallback } else { dev.as_str() };
                        if !Command::new("pactl").args(["set-source-volume", d, &format!("{val}%")]).status().is_ok_and(|s| s.success()) { self.msg = "Could not set volume".into(); }
                    }
                });
                card(ui, "Mic test", |ui| {
                    if ui.button(if self.voice.is_some() { "Stop test" } else { "Start test" }).clicked() { self.toggle_voice() }
                    self.scope(ui);
                });
            }
            2 => {
                self.scope(ui);
                ui.add_space(12.0);
                card(ui, "Trigger settings", |ui| {
                    let on = self.voice.is_some();
                    row(ui, "Listen for a trigger", "Replay must be running to save", |ui| if switch(ui, on) { self.toggle_voice(); if !on && self.rec.is_none() { self.start(false) } });
                    row(ui, "Trigger", "Say “Apex, clip that”, or clap twice", |ui| pick(ui, "t", &mut c.trigger, &s(&["phrase", "clap"])));
                    if on { ui.label(format!("Last heard: {}", self.heard)); }
                    row(ui, "Sensitivity", "Needs 90% (High), 94% or 97% (Low) certainty, plus a second check", |ui| {
                        let ids = ["high", "normal", "low"];
                        let now = opt("sens", "normal");
                        if let Some(i) = segmented(ui, "sens", ids.iter().position(|x| *x == now), &["High", "Normal", "Low"], None) { if let Err(e) = set_opt("sens", ids[i]) { self.msg = e } if on { self.toggle_voice(); self.toggle_voice(); } }
                    });
                    ui.label("Phrases");
                    self.chips(ui);
                    for (name, label, def, hint) in [("post", "Keep recording after trigger", "3", ""), ("cooldown", "Cooldown", "8", "Wait between voice clips")] {
                        let mut v: u32 = opt(name, def).parse().unwrap_or(0);
                        if slider(ui, label, hint, egui::Slider::new(&mut v, 0..=30).suffix(" s")).changed() { if let Err(e) = set_opt(name, &v.to_string()) { self.msg = e } }
                    }
                    row(ui, "Clip sound", "Short beep when a clip saves", |ui| { let on = opt("sound", "on") == "on"; if switch(ui, on) { if let Err(e) = set_opt("sound", if on { "off" } else { "on" }) { self.msg = e } } });
                    row(ui, "Clip popup", "Show a popup when a clip saves", |ui| { let on = opt("notify", "on") == "on"; if switch(ui, on) { if let Err(e) = set_opt("notify", if on { "off" } else { "on" }) { self.msg = e } } });
                });
                self.voice_history(ui);
            }
            5 => self.privacy(ui, &mut c),
            3 => card(ui, "Where clips are saved", |ui| {
                ui.label(RichText::new(clips_dir().display().to_string()).color(GREEN));
                privacy::usage(ui);
                ui.add_enabled_ui(self.rec.is_none(), |ui| ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.folder).hint_text("/full/path/to/folder").desired_width(ui.available_width().min(340.0)));
                    if ui.button("Browse").clicked() { if let Some(d) = browse() { self.folder = d } }
                    if ui.button("Use folder").clicked() { match set_dir(&self.folder) { Ok(_) => { folders::organize(); self.scanned = None; self.msg = "Folder changed. Old clips stay where they were".into() } Err(e) => self.msg = e } }
                }));
            }),
            6 => self.general(ui),
            _ => card(ui, "Global keybinds (Hyprland)", |ui| {
                for (i, d) in DEFAULT_KEYS.iter().enumerate() {
                    row(ui, d.0, "Click Bind, then press the keys. Esc cancels", |ui| {
                        let waiting = self.capture == Some(i);
                        let text = if waiting { "Press keys…".into() } else { self.keys[i].trim_start_matches(", ").replace(", ", " + ") };
                        if ui.add(egui::Button::new(if waiting { "Cancel" } else { "Bind" })).clicked() { self.capture = (!waiting).then_some(i); if !waiting { unbind(&self.keys[i]) } else { let _ = bind(&self.keys); } }
                        ui.label(RichText::new(text).monospace().color(if waiting { GREEN } else { Color32::WHITE }));
                    });
                }
                let pressed = ui.input(|inp| inp.events.iter().find_map(|e| match e { egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)), _ => None }));
                if let (Some(i), Some((k, m))) = (self.capture, pressed) {
                    if k != egui::Key::Escape {
                        let mods: Vec<&str> = [(m.ctrl, "CTRL"), (m.alt, "ALT"), (m.shift, "SHIFT")].iter().filter(|x| x.0).map(|x| x.1).collect();
                        self.keys[i] = format!("{}, {}", mods.join(" "), k.name());
                    }
                    self.capture = None;
                    self.msg = bind(&self.keys).err().unwrap_or("Keybind saved".into());
                }
            }),
        }
        if c != before {
            if let Err(e) = save_cfg(&c) { self.msg = e }
            let restart = self.voice.is_some() && (c.trigger != before.trigger || c.mic != before.mic);
            self.cfg = Some(c);
            if restart { self.toggle_voice(); self.toggle_voice(); }
        }
    }
}

impl App {
    fn info(&mut self, ui: &mut Ui) {
        style::title(ui, "Info", &format!("Version {}", update::VERSION));
        card(ui, "Getting started", |ui| for t in ["1. Press Start replay.", "2. Play your game.", "3. Press your clip key. The clip appears in All clips."] { ui.label(t); });
        card(ui, "Shortcuts", |ui| {
            ui.horizontal_wrapped(|ui| { for (k, d) in self.keys.iter().zip(DEFAULT_KEYS) { key(ui, k, d.0) } });
            ui.label(RichText::new("In app: Ctrl+K commands · Ctrl+F search · Ctrl+L latest clip · Ctrl+B sidebar · Space play · I / O trim · arrows step frames").color(DIM));
        });
        card(ui, "Now", |ui| {
            ui.label(format!("Game detected: {}", self.game.as_ref().map_or("none", |g| g.name.as_str())));
            ui.label(format!("Clips folder: {}", clips_dir().display()));
            if ui.button("Replay the tour").clicked() { self.tour = Some(0) }
        });
    }
    fn splash(&self, ctx: &egui::Context, t: f32) {
        ctx.request_repaint();
        let screen = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::new("splash")));
        let out = 1.0 - ease((t - 1.5) / 0.45);
        p.rect_filled(screen, 0, Color32::BLACK.gamma_multiply(out));
        let c = screen.center();
        let zoom = 1.0 + 0.06 * (1.0 - out);
        let rise = ease(t / 0.7);
        if let Some(l) = &self.logo {
            let flap = (t * 16.0).sin() * (1.0 - ease(t / 1.2));
            bird::draw(&p, l.id(), c + vec2(0.0, -48.0 + 22.0 * (1.0 - rise)), 112.0 * zoom * (0.9 + 0.1 * rise), false, 0.0, flap * 1.6, Color32::WHITE.gamma_multiply(rise * out));
        }
        let grow = ease((t - 0.25) / 0.6);
        let calm = ease((t - 0.75) / 0.6);
        for i in 0..41 {
            let d = (i as f32 - 20.0) / 20.0;
            if d.abs() > grow { continue }
            let h = 1.5 + 20.0 * (1.0 - calm) * (1.0 - d * d) * (0.35 + 0.65 * (i as f32 * 1.9 - t * 11.0).sin().abs());
            p.rect_filled(Rect::from_center_size(c + vec2(d * 90.0, 62.0), vec2(2.5 + 2.0 * calm, h)), 1, GREEN.gamma_multiply(out * (1.0 - 0.6 * d.abs())));
        }
        for (i, ch) in ["A", "P", "E", "X"].iter().enumerate() {
            let k = ease((t - 0.45 - i as f32 * 0.08) / 0.45);
            p.text(c + vec2((i as f32 - 1.5) * 30.0, 30.0 + 12.0 * (1.0 - k)), Align2::CENTER_CENTER, ch, head(28.0), TEXT.gamma_multiply(k * out));
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // idle apps repaint rarely
        ctx.request_repaint_after(std::time::Duration::from_millis(if self.voice.is_some() || self.pending > 0 { 80 } else { 500 }));
        self.poll(ctx);
        self.account_tick(ctx);
        self.extras_tick(ctx);
        self.update_tick();
        let age = self.born.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32();
        if age < 1.95 && opt("intro", "on") == "on" {
            if ctx.input(|i| i.pointer.any_click() || !i.keys_down.is_empty()) { self.born = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(2)); }
            self.splash(ctx, age);
            if age < 1.5 { return }
        }
        if self.welcome { self.welcome_screen(ctx); return }
        if let Some(s) = &mut self.editing {
            s.draw(ctx);
            if s.done { (self.editing, self.viewing, self.scanned) = (None, None, None); }
            return;
        }
        if let Some((path, mut name)) = self.renaming.take() {
            let (mut keep, mut ok) = (true, false);
            egui::Window::new("Rename clip").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                let r = ui.text_edit_singleline(&mut name);
                ok = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| { ok |= ui.button("Save").clicked(); if ui.button("Cancel").clicked() { keep = false } });
            });
            if ok { match rename(&path, &name) { Ok(_) => { keep = false; self.scanned = None } Err(e) => self.msg = e } }
            if keep { self.renaming = Some((path, name)) }
        }
        if self.page != 0 || self.player.is_some() || self.viewing.is_some() || self.editing.is_some() { self.hover = None }
        self.palette(ctx);
        let width = ctx.screen_rect().width();
        let narrow = width < 720.0;
        let bar = |x: i8, y: i8| egui::Frame::new().fill(Color32::BLACK).inner_margin(egui::Margin::symmetric(x, y));
        self.spots[3] = egui::TopBottomPanel::bottom("status").frame(bar(14, 5)).show(ctx, |ui| ui.horizontal(|ui| {
            if self.missing_at.is_none_or(|t| t.elapsed().as_secs() >= 5) { self.missing_at = Some(std::time::Instant::now()); self.missing = missing(); }
            if self.missing && ui.button("Install missing parts").clicked() { if let Err(e) = setup() { self.msg = e; } }
            if let Some(g) = self.low { ui.label(RichText::new(format!("Low disk space: {g:.1} GB left")).small().color(RED)); }
            if self.voice.is_some() {
                let (r, _) = ui.allocate_exact_size(vec2(34.0, 14.0), Sense::hover());
                let t = ui.input(|i| i.time) as f32;
                for k in 0..7 {
                    let h = 2.0 + 12.0 * self.level.sqrt() * (0.55 + 0.45 * (t * 11.0 + k as f32 * 1.7).sin());
                    ui.painter().rect_filled(Rect::from_center_size(pos2(r.left() + 2.0 + k as f32 * 5.0, r.center().y), vec2(2.5, h)), 1, GREEN);
                }
                ui.label(RichText::new("Listening").small().color(GREEN));
            }
            ui.add(egui::Label::new(RichText::new(if self.msg.is_empty() { "Ready" } else { &self.msg }).small().color(DIM)).truncate());
        })).response.rect;
        self.spots[0] = egui::TopBottomPanel::top("top").frame(bar(14, 10)).show(ctx, |ui| ui.horizontal(|ui| {
            if let Some(l) = &self.logo { ui.add(egui::Image::new(l).fit_to_exact_size(vec2(26.0, 26.0))); }
            if !narrow { ui.label(RichText::new("APEX").font(head(19.0)).color(TEXT)); ui.add_space(10.0); }
            if update::VERSION.contains("-beta.") { ui.label(RichText::new("BETA").font(medium(10.5)).color(Color32::BLACK).background_color(GREEN)); ui.add_space(6.0); }
            let (t, col) = match (self.rec.is_some(), self.manual, self.paused) { (false, ..) => ("Not capturing", DIM), (_, false, _) => ("Replay ready", GREEN), (_, _, true) => ("Paused", DIM), _ => ("Recording", crate::player::RED) };
            let (dot, hover) = ui.allocate_exact_size(vec2(8.0, 30.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.5, col);
            hover.on_hover_text(t);
            if width > 860.0 { ui.label(RichText::new(t).font(medium(12.5)).color(col)); }
            if self.keys.len() > 1 && width > 1340.0 && self.rec.is_none() { ui.add_space(14.0); key(ui, &self.keys[0], "Clip"); key(ui, &self.keys[1], "Record"); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let who = self.profile.as_ref().map_or("Guest".to_string(), |p| p.name.clone());
                if self.face(ui, 28.0).on_hover_text(&who).clicked() { (self.page, self.tab, self.player, self.viewing) = (1, 6, None, None); }
                self.update_badge(ui);
                if width > 1250.0 { ui.add(egui::Label::new(RichText::new(who).font(medium(12.5))).truncate()); }
                ui.add_space(4.0);
                if ui.button(if narrow { "Shot" } else { "Screenshot" }).on_hover_text("Freezes the screen after 3 seconds").clicked() { spawn_self(&["shot", "3"], &mut self.msg); }
                let secs = self.cfg.as_ref().map_or(60, |c| if self.rec.is_some() { opt("active_secs", "60").parse().unwrap_or(c.secs) } else { c.secs });
                if self.rec.is_none() {
                    if ui.button(RichText::new(if narrow { "Record" } else { "Long recording" }).color(RED)).clicked() { self.start(true) }
                    let go = ui.add(primary("Start replay"));
                    self.spots[7] = go.rect;
                    if go.clicked() { self.start(false) }
                    const LENGTHS: [u32; 5] = [15, 30, 60, 120, 300];
                    let mut chosen = None;
                    if width >= 920.0 {
                        ui.add_space(6.0);
                        chosen = segmented(ui, "len", LENGTHS.iter().position(|n| *n == secs), &["15s", "30s", "1m", "2m", "5m"], None);
                    } else if !narrow {
                        egui::ComboBox::from_id_salt("len-small").width(56.0).selected_text(format!("{secs}s")).show_ui(ui, |ui| for (i, n) in LENGTHS.iter().enumerate() { if ui.selectable_label(secs == *n, format!("{n}s")).clicked() { chosen = Some(i) } });
                    }
                    if let (Some(i), Some(c)) = (chosen, &mut self.cfg) { c.secs = LENGTHS[i]; if let Err(e) = save_cfg(c) { self.msg = e } }
                } else {
                    if ui.button(RichText::new("Stop").color(RED)).clicked() { self.stop() }
                    if self.manual && ui.button(if self.paused { "Resume" } else { "Pause" }).clicked() {
                        if let Some(c) = &self.rec { if Command::new("kill").args(["-USR2", &c.id().to_string()]).status().is_ok_and(|s| s.success()) {
                            self.paused = !self.paused;
                            if self.paused { self.paused_at = Some(std::time::Instant::now()) } else if let (Some(p), Some(s)) = (self.paused_at.take(), self.since) { self.since = Some(s + p.elapsed()) }
                        } }
                    }
                    if !self.manual {
                        let b = ui.add(primary(&format!("Clip {secs}s")));
                        for n in [30, 10] { if width > 1000.0 && secs > n && ui.button(format!("{n}s")).on_hover_text(format!("Clip only the last {n} seconds")).clicked() { self.msg = save_last(n).map_or_else(|e| e, |_| { self.clips_saved += 1; format!("Saving the last {n} seconds…") }) } }
                        if b.clicked() { match save() { Ok(_) => { self.ripple = Some(std::time::Instant::now()); self.clips_saved += 1; self.msg = "Saving clip…".into() } Err(e) => self.msg = e } }
                        if let Some(t) = self.ripple.map(|r| r.elapsed().as_secs_f32() / 0.5).filter(|t| *t < 1.0) {
                            ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("ring"))).rect_stroke(b.rect.expand(14.0 * ease(t)), 4, Stroke::new(2.0_f32, GREEN.gamma_multiply(1.0 - t)), egui::StrokeKind::Outside);
                            ui.ctx().request_repaint();
                        }
                    } else if ui.button("Bookmark").clicked() { self.bookmark() }
                    let t = self.elapsed() as u64;
                    ui.monospace(format!("{:02}:{:02}", t / 60, t % 60));
                }
            });
        })).response.rect;
        let edge = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::background()).hline(edge.x_range(), self.spots[0].bottom(), Stroke::new(1.0_f32, LINE));
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::B)) { self.mini = !self.mini }
        let folded = self.mini || width < 920.0;
        let open = ease(ctx.animate_bool_with_time(egui::Id::new("side"), !folded, 0.24));
        self.spots[1] = egui::SidePanel::left("side").exact_width(46.0 + 152.0 * open).resizable(false).frame(bar(8, 8)).show(ctx, |ui| {
            const ITEMS: [(u8, u8, Icon, &str); 13] = [(0, 0, Icon::Clips, "All clips"), (0, 1, Icon::Star, "Favorites"), (0, 3, Icon::Shots, "Screenshots"), (0, 2, Icon::Trash, "Trash"), (1, 0, Icon::Record, "Recording"), (1, 1, Icon::Audio, "Audio"), (1, 2, Icon::Voice, "Voice clipping"), (1, 3, Icon::Folder, "Storage"), (1, 4, Icon::Keys, "Keybinds"), (1, 5, Icon::Shield, "Privacy"), (1, 6, Icon::General, "General"), (3, 0, Icon::Quality, "Stats"), (2, 0, Icon::Info, "Info")];
            let foot = if width < 920.0 { 0.0 } else { 34.0 };
            let h = ((ui.available_height() - foot - 66.0) / 13.0).clamp(23.0, 36.0);
            egui::ScrollArea::vertical().max_height(ui.available_height() - foot).auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let cur = match self.page { 0 => [0, 1, 3, 2][self.filter as usize], 1 => self.tab as usize + 4, 3 => 11, _ => 12 };
                let gap = |i: usize| if i == 0 || i == 4 { 24.0 } else if i == 11 { 14.0 } else { 0.0 };
                let target: f32 = (0..=cur).map(gap).sum::<f32>() + cur as f32 * h;
                let y = ui.ctx().animate_value_with_time(egui::Id::new("nav-pill"), target, 0.2);
                let origin = ui.cursor().min;
                let w = ui.available_width();
                let pill = Rect::from_min_size(origin + vec2(0.0, y), vec2(w, h - 2.0));
                chamfer(ui.painter(), pill, 11.0, RAISED, Stroke::NONE);
                ui.painter().line_segment([pos2(pill.left(), pill.top() + 11.0), pos2(pill.left() + 11.0, pill.top())], Stroke::new(2.0_f32, GREEN));
                ui.painter().line_segment([pos2(pill.right() - 11.0, pill.bottom()), pos2(pill.right(), pill.bottom() - 11.0)], Stroke::new(2.0_f32, GREEN));
                for (i, (page, id, ic, name)) in ITEMS.into_iter().enumerate() {
                    if gap(i) > 0.0 {
                        let (r, _) = ui.allocate_exact_size(vec2(w, gap(i)), Sense::hover());
                        if open > 0.6 && i < 11 { ui.painter().text(r.left_center() + vec2(10.0, 1.0), Align2::LEFT_CENTER, if page == 0 { "LIBRARY" } else { "SETTINGS" }, head(11.0), DIM); }
                        else { ui.painter().hline(r.left() + 8.0..=r.right() - 8.0, r.center().y, Stroke::new(1.0_f32, LINE)); }
                    }
                    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), 0.14);
                    let r = Rect::from_min_size(r.min, vec2(w, h - 2.0));
                    let p = ui.painter().with_clip_rect(r);
                    chamfer(&p, r, 11.0, Color32::from_white_alpha((7.0 * hov) as u8), Stroke::NONE);
                    let tint = DIM.lerp_to_gamma(TEXT, if i == cur { 1.0 } else { hov });
                    icons::draw(&p, ic, r.left_center() + vec2(15.0, 0.0), if i == cur { GREEN } else { tint });
                    if open > 0.6 { p.text(r.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, name, medium(14.5), tint.gamma_multiply(open)); }
                    match (page, id) { (0, 0) => self.spots[4] = r, (1, 0) => self.spots[5] = r, (2, _) => self.spots[6] = r, _ => {} }
                    let resp = if open < 0.6 { resp.on_hover_text(name) } else { resp };
                    if resp.clicked() {
                        match page { 0 => { (self.page, self.filter) = (0, id); self.scanned = None } 1 => (self.page, self.tab) = (1, id), _ => self.page = page }
                        self.player = None; self.viewing = None; self.confirm = false;
                    }
                }
            });
            if foot > 0.0 && ui.add_sized([ui.available_width(), 28.0], egui::Button::new(RichText::new(if self.mini { "»" } else { "Collapse" }).color(DIM)).frame(false)).clicked() { self.mini = !self.mini }
        }).response.rect;
        self.spots[2] = egui::CentralPanel::default().frame(bar(if narrow { 10 } else { 20 }, 12)).show(ctx, |ui| {
            let view = (self.page, self.filter, self.tab, self.player.is_some(), self.viewing.is_some());
            let now = ui.input(|i| i.time);
            let since = ui.data_mut(|d| { let v = d.get_temp_mut_or_insert_with(egui::Id::new("view-at"), || (view, now)); if v.0 != view { *v = (view, now) } v.1 });
            let t = ease(((now - since) / 0.22) as f32);
            if t < 1.0 { ui.ctx().request_repaint(); }
            ui.multiply_opacity(t);
            ui.add_space(10.0 * (1.0 - t));
            if self.page != 0 {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let w = (ui.available_width() - 10.0).min(700.0);
                    let side = ((ui.available_width() - w) / 2.0).max(0.0);
                    ui.horizontal(|ui| { ui.add_space(side); ui.vertical(|ui| { ui.set_width(w); match self.page { 2 => self.info(ui), 3 => self.stats(ui), _ => self.settings(ui) } }); });
                });
            }
            else if self.player.is_some() { self.editor(ui); }
            else if self.viewing.is_some() { self.viewer(ui) }
            else {
                let list = self.clips();
                let bytes: u64 = list.iter().filter_map(|p| self.meta.get(p)).map(|m| m.0).sum();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(["ALL CLIPS", "FAVORITES", "TRASH", "SCREENSHOTS"][self.filter as usize]).font(head(24.0)).color(TEXT));
                    if ui.available_width() > 320.0 { ui.label(RichText::new(format!("{} items · {:.1} MB", list.len(), bytes as f64 / 1e6)).small().color(DIM)); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Open folder").clicked() { if let Err(e) = Command::new("xdg-open").arg(clips_dir()).spawn() { self.msg = e.to_string(); } }
                        if self.filter == 1 && list.len() > 1 && ui.add_enabled(self.job.is_none(), egui::Button::new("Make montage")).clicked() {
                            match montage(&list) { Ok(c) => { self.job = Some(c); self.msg = "Building montage…".into() } Err(e) => self.msg = e }
                        }
                        if self.filter == 2 && !list.is_empty() && ui.button(RichText::new(if self.confirm { "Click again to empty" } else { "Empty trash" }).color(RED)).clicked() {
                            if self.confirm { for p in &list { if let Err(e) = fs::remove_file(p) { self.msg = e.to_string(); } } self.scanned = None; }
                            self.confirm = !self.confirm;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let q = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search clips or games (Ctrl+F)").margin(egui::Margin::symmetric(10, 7)).desired_width(ui.available_width().min(300.0)));
                    if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) { q.request_focus() }
                    if let Some(i) = segmented(ui, "sort", Some(if self.by_size { 2 } else { self.oldest as usize }), &["Newest", "Oldest", "Largest"], None) { (self.oldest, self.by_size) = (i == 1, i == 2) }
                });
                let mut names: Vec<String> = self.tags.values().cloned().collect();
                names.sort(); names.dedup();
                if !names.is_empty() { ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(self.query.is_empty(), "All games").clicked() { self.query.clear() }
                    for g in names { if ui.selectable_label(self.query == g, &g).clicked() { self.query = g } }
                }); }
                self.picked.retain(|p| list.contains(p));
                if !self.picked.is_empty() { self.selection_bar(ui) }
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.grid(ui, list));
            }
        }).response.rect;
        if age >= 1.95 || opt("intro", "on") != "on" { self.guide(ctx); }
    }
}

pub fn run() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../apex.png")).expect("bundled icon");
    let logo = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    let viewport = egui::ViewportBuilder::default().with_app_id("apex").with_icon(icon).with_inner_size([1100.0, 700.0]).with_min_inner_size([640.0, 440.0]);
    let cfg = parse(&fs::read_to_string(conf()).unwrap_or_default());
    eframe::run_native("Apex", eframe::NativeOptions { viewport, ..Default::default() }, Box::new(move |cc| {
        crate::style::theme(&cc.egui_ctx);
        let _ = crate::extra::set_opt("active_secs", &cfg.secs.to_string());
        let mut app = App::default();
        app.signature = opt("signature", "on") == "on";
        app.logo = Some(cc.egui_ctx.load_texture("logo", logo, Default::default()));
        app.cfg = Some(cfg);
        app.spots = vec![Rect::NOTHING; 8];
        folders::organize();
        crate::general::tidy();
        cc.egui_ctx.set_zoom_factor(opt("zoom", "1").parse().unwrap_or(1.0));
        app.load_profile(&cc.egui_ctx);
        if account::linked() { app.linking = Some(account::refresh()); }
        app.welcome = opt("welcome", "0") != "1" && !account::linked();
        app.keys = keys();
        app.phrases = opt("phrases", "apex clip that, apex clip kaat de, apex ise record karde");
        if !app.welcome && opt("toured", "0") != "1" { app.tour = Some(0) }
        if auto_file().exists() { app.start(false) }
        if let Err(e) = bind(&app.keys) { app.msg = e; }
        app.monitors = std::iter::once("screen".into()).chain(list("--list-capture-options").into_iter().filter(|m| m != "screen")).collect();
        app.devices = list("--list-audio-devices");
        Ok(Box::new(app))
    }))
}

impl App {
    fn job_for(&mut self, p: &PathBuf, out: PathBuf, gif: bool, msg: &str) {
        let Some(pl) = &self.player else { return };
        let (size, fps) = edit::probe(p);
        let sig = home().join(".cache/apex/signature.png");
        let signed = self.signature && fs::create_dir_all(home().join(".cache/apex")).and_then(|_| fs::write(&sig, include_bytes!("../fonts/signature.png"))).is_ok();
        let args = edit::args(&edit::Job { src: p, out: &out, range: (pl.start, pl.end), edit: &pl.edit, size, fps, tracks: pl.tracks, vol: pl.vol, mute: self.mute,
            aspect: self.aspect, res: self.res, speed: self.speed, fade: self.fade, precise: self.precise, clean: opt("clean", "on") == "on", gif, captions: captions(&self.caption), signature: signed.then_some(sig.as_path()) });
        match Command::new("ffmpeg").args(["-n", "-v", "error"]).args(args).stderr(errors_to_log()).spawn() {
            Ok(c) => { self.job = Some(c); self.msg = msg.into() }
            Err(e) => self.msg = e.to_string(),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn tools(&mut self, ui: &mut Ui, p: &PathBuf, name: &str, a: f64, b: f64, tracks: usize, vol: [u32; 2]) {
        ui.spacing_mut().slider_width = 130.0;
        if let Some(i) = segmented(ui, "etab", Some(self.etab as usize), &["Cut", "Effects", "Sound", "Export", "File"], Some(ui.available_width())) { self.etab = i as u8 }
        ui.add_space(6.0);
        let ready = self.job.is_none() && b > a;
        if self.job.is_some() {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                spinner(ui.painter(), r.center(), ui.input(|i| i.time) as f32);
                if ui.button("Cancel").clicked() { if let Some(c) = &mut self.job { let _ = c.kill(); } }
            });
        } else if ui.add_enabled_ui(ready, |ui| ui.add_sized([ui.available_width(), 36.0], primary("Export video"))).inner.clicked() {
            let out = free(folders::sub("Clips").join(format!("{}_edit.mp4", self.rename)));
            self.job_for(p, out, false, "Exporting…");
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let Some(pl) = &mut self.player else { return };
            match self.etab {
                0 => {
                    section(ui, "Quick cuts", |ui| {
                        if ui.button("Whole clip").clicked() { (pl.start, pl.end) = (0.0, pl.len) }
                        for s in [10.0, 15.0, 30.0, 60.0] { if ui.button(format!("Last {s}s")).clicked() { (pl.start, pl.end) = ((pl.len - s).max(0.0), pl.len); pl.seek(pl.start) } }
                    });
                    section(ui, "Multi-cut", |ui| {
                        if ui.button("+ Keep selected range").on_hover_text("Set in and out, keep it, then pick the next part").clicked() { pl.edit.parts.push((pl.start, pl.end)); }
                    });
                    let mut drop = None;
                    for (i, (from, to)) in pl.edit.parts.iter().enumerate() {
                        ui.horizontal(|ui| { ui.label(format!("Part {}   {from:.1}s to {to:.1}s", i + 1)); if ui.small_button("×").clicked() { drop = Some(i) } });
                    }
                    if let Some(i) = drop { pl.edit.parts.remove(i); }
                    if !pl.edit.parts.is_empty() { ui.label(RichText::new("Export joins these parts, oldest first").small().color(DIM)); ui.add_space(10.0); }
                    section(ui, "Highlights", |ui| {
                        if ui.button("Find highlights").on_hover_text("Marks the loudest moments").clicked() {
                            pl.marks = highlights(p);
                            self.msg = if pl.marks.is_empty() { "No loud moments found".into() } else { format!("{} highlights marked", pl.marks.len()) };
                            if let Err(e) = save_marks(p, &pl.marks) { self.msg = e }
                        }
                        if ui.add_enabled(!pl.marks.is_empty(), egui::Button::new("Cut around next mark")).clicked() {
                            if let Some(m) = pl.marks.iter().copied().find(|m| *m > pl.pos + 0.1).or_else(|| pl.marks.first().copied()) {
                                pl.pause();
                                (pl.start, pl.end) = ((m - 8.0).max(0.0), (m + 4.0).min(pl.len));
                                pl.seek(m);
                            }
                        }
                    });
                }
                1 => {
                    ui.label(RichText::new("Move the playhead to the moment, then add an effect there.").small().color(DIM));
                    ui.add_space(8.0);
                    let at = pl.pos;
                    section(ui, "Moment", |ui| for (label, kind, len) in [("Punch-in", edit::Kind::Zoom, 1.5), ("Slow-mo", edit::Kind::Slow, 2.0), ("Freeze frame", edit::Kind::Freeze, 1.5)] {
                        if ui.button(label).clicked() { pl.edit.fx.push(edit::Fx { kind, at, len }); }
                    });
                    ui.label(RichText::new("Timed text").font(medium(13.0)).color(DIM));
                    ui.add(egui::TextEdit::singleline(&mut self.text_new).hint_text("Words to show").char_limit(60).desired_width(ui.available_width()));
                    ui.horizontal_wrapped(|ui| {
                        if let Some(i) = segmented(ui, "tpos", Some(self.text_pos), &["Top", "Middle", "Bottom"], None) { self.text_pos = i }
                        if ui.add_enabled(!self.text_new.trim().is_empty(), egui::Button::new("Add text")).clicked() {
                            pl.edit.fx.push(edit::Fx { kind: edit::Kind::Text(std::mem::take(&mut self.text_new), self.text_pos), at, len: 2.0 });
                        }
                    });
                    ui.add_space(12.0);
                    let mut drop = None;
                    for (i, f) in pl.edit.fx.iter_mut().enumerate() {
                        let label = match &f.kind { edit::Kind::Zoom => "Punch-in".to_string(), edit::Kind::Slow => "Slow-mo".into(), edit::Kind::Freeze => "Freeze".into(), edit::Kind::Text(t, _) => format!("“{t}”") };
                        ui.horizontal(|ui| {
                            if ui.small_button("×").clicked() { drop = Some(i) }
                            ui.add(egui::DragValue::new(&mut f.len).range(0.3..=30.0).speed(0.1).suffix(" s").max_decimals(1));
                            ui.add(egui::Label::new(format!("{label} at {:.1}s", f.at)).truncate());
                        });
                    }
                    if let Some(i) = drop { pl.edit.fx.remove(i); }
                    if !pl.edit.fx.is_empty() { ui.label(RichText::new("Effects show in the exported video, not this preview. Ones outside the kept parts are skipped.").small().color(DIM)); }
                }
                2 => section(ui, "Volume", |ui| {
                    let names: &[&str] = match tracks { 0 => &[], 1 => &["All sound"], _ => &["Internal sound", "Microphone"] };
                    let mut changed = false;
                    ui.vertical(|ui| for (name, v) in names.iter().zip(&mut pl.vol) {
                        let r = slider(ui, name, "", egui::Slider::new(v, 0..=200).suffix("%"));
                        changed |= r.drag_stopped() || r.lost_focus();
                    });
                    if tracks == 1 { ui.label(RichText::new("For separate mic and game sliders, turn on Separate audio tracks in Audio settings").small().color(DIM)); }
                    if changed && pl.playing() { pl.seek(pl.pos) }
                }),
                3 => {
                    for (label, id, val, opts) in [("Format", "fmt", &mut self.aspect, &["Original", "9:16", "1:1", "4:3"][..]), ("Quality", "res", &mut self.res, &["Source", "1080p", "720p"][..]), ("Speed", "spd", &mut self.speed, &["1x", "0.5x", "2x"][..])] {
                        section(ui, label, |ui| if let Some(i) = segmented(ui, id, Some(*val as usize), opts, None) { *val = i as u8 });
                    }
                    if ui.checkbox(&mut self.signature, "Apex signature in the corner").changed() { if let Err(e) = set_opt("signature", if self.signature { "on" } else { "off" }) { self.msg = e } }
                    ui.checkbox(&mut self.fade, "Fade in and out");
                    ui.checkbox(&mut self.mute, "No sound");
                    ui.checkbox(&mut self.precise, "Frame exact (slower)");
                    ui.add_space(10.0);
                    ui.label(RichText::new("Captions for the whole video").font(medium(13.0)).color(DIM));
                    for (text, hint) in self.caption.iter_mut().zip(["Top text", "Bottom text"]) {
                        ui.add(egui::TextEdit::singleline(text).hint_text(hint).char_limit(60).desired_width(ui.available_width()));
                    }
                    ui.add_space(12.0);
                    let pos = pl.pos;
                    section(ui, "Other formats", |ui| {
                        if ui.add_enabled(ready, egui::Button::new("GIF")).on_hover_text("Includes your cuts and effects").clicked() {
                            let out = free(folders::sub("GIFs").join(format!("{}_{a:.2}-{b:.2}.gif", self.rename)));
                            self.job_for(p, out, true, "Making GIF…");
                        }
                        if ui.add_enabled(ready, egui::Button::new("MP3")).on_hover_text("Sound of the selected range").clicked() {
                            let out = free(folders::sub("Clips").join(format!("{}_{a:.2}-{b:.2}.mp3", self.rename)));
                            match Command::new("ffmpeg").args(["-n", "-v", "error", "-ss", &a.to_string(), "-to", &b.to_string(), "-i"]).arg(p).args((tracks > 1).then(|| ["-filter_complex".to_string(), format!("[0:a:0]volume={}[d];[0:a:1]volume={}[m];[d][m]amix=inputs=2:normalize=0", vol[0] as f32 / 100.0, vol[1] as f32 / 100.0)]).into_iter().flatten()).args(["-vn", "-q:a", "2"]).arg(out).stderr(errors_to_log()).spawn() {
                                Ok(c) => { self.job = Some(c); self.msg = "Saving audio to your clips folder…".into() } Err(e) => self.msg = e.to_string() }
                        }
                        if ui.button("Still image").clicked() {
                            let out = free(folders::sub("Screenshots").join(format!("{}_frame_{pos:.2}.png", self.rename)));
                            let ok = Command::new("ffmpeg").args(["-n", "-v", "error", "-ss", &pos.to_string(), "-i"]).arg(p).args(["-frames:v", "1"]).arg(out).status().is_ok_and(|s| s.success());
                            self.msg = if ok { "Frame saved to Screenshots".into() } else { "Could not save frame".into() };
                        }
                    });
                }
                _ => {
                    let len = pl.len;
                    section(ui, "Share", |ui| {
                        if ui.button("Copy file").clicked() { self.msg = copy_file(p).err().unwrap_or("Copied. Paste with Ctrl+V".into()); }
                        if ui.add_enabled(self.job.is_none(), egui::Button::new("Shrink to 10 MB")).clicked() {
                            match shrink(p, len) { Ok(c) => { self.job = Some(c); self.msg = "Shrinking…".into() } Err(e) => self.msg = e }
                        }
                    });
                    ui.label(RichText::new("Name").font(medium(13.0)).color(DIM));
                    ui.add(egui::TextEdit::singleline(&mut self.rename).desired_width(ui.available_width()));
                    section(ui, "", |ui| {
                        if ui.button("Rename").clicked() {
                            if self.rename.is_empty() { self.msg = "Choose a new, unused name".into() }
                            else { match rename(p, &self.rename) { Ok(_) => { self.player = None; self.scanned = None } Err(e) => self.msg = e } }
                        }
                        if ui.selectable_label(favs().contains(&name.to_string()), "Favorite").clicked() { if let Err(e) = toggle_fav(name) { self.msg = e } self.scanned = None; }
                    });
                    let trashed = self.filter == 2;
                    section(ui, "Remove", |ui| {
                        if ui.button(RichText::new(if trashed { "Restore" } else { "Move to trash" }).color(if trashed { GREEN } else { RED })).clicked() {
                            let dir = if trashed { folders::sub("Clips") } else { clips_dir().join(".trash") };
                            let dest = dir.join(name);
                            if dest.exists() { self.msg = "A file with that name is already there".into() }
                            else { match fs::create_dir_all(&dir).and_then(|_| fs::rename(p, dest)) { Ok(_) => { self.player = None; self.scanned = None } Err(e) => self.msg = e.to_string() } }
                        }
                        if ui.button(RichText::new(if self.confirm { "Click again: delete forever" } else { "Delete permanently" }).color(RED)).clicked() {
                            if self.confirm { match fs::remove_file(p) { Ok(_) => { self.player = None; self.scanned = None } Err(e) => self.msg = e.to_string() } }
                            self.confirm = !self.confirm;
                        }
                    });
                }
            }
        });
    }
}
