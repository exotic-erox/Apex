use crate::update;
use crate::*;
use crate::extra::*;
#[allow(unused_imports)]
use crate::player::{GREEN, LINE, RED};
use crate::clipping::*;
use eframe::egui::{Align2, FontId, Rect, Sense, Stroke, Ui, vec2, pos2};
use crate::style::*;
use crate::icons::{self, Icon};
fn auto_file() -> PathBuf { conf().with_file_name("auto") }

pub(crate) fn card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(SURFACE).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(12).inner_margin(18).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if let Some(i) = card_icon(title) {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icons::draw(ui.painter(), i, r.center(), GREEN);
            }
            ui.label(RichText::new(title).font(head(14.5)).color(TEXT));
        });
        ui.add_space(6.0);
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
        "What gets captured" => Icon::Record, "What others see" => Icon::Eye, "On this computer" => Icon::Drive,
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
fn spawn_self(args: &[&str], msg: &mut String) {
    match env::current_exe().and_then(|e| Command::new(e).args(args).spawn()) { Ok(mut c) => { std::thread::spawn(move || c.wait()); } Err(e) => *msg = e.to_string() }
}

/// drawtext filters reading from files, so typed text never has to be escaped into the filter graph.
fn captions(text: &[String; 2]) -> Vec<String> {
    let dir = home().join(".cache/apex");
    let font = dir.join("caption.ttf");
    text.iter().zip([("top", "h*0.06"), ("bottom", "h-th-h*0.06")]).filter(|(t, _)| !t.trim().is_empty()).filter_map(|(t, (name, y))| {
        let file = dir.join(format!("caption-{name}.txt"));
        fs::create_dir_all(&dir).and_then(|_| fs::write(&font, include_bytes!("../fonts/Geist-SemiBold.ttf"))).and_then(|_| fs::write(&file, t.trim())).ok()?;
        // ponytail: size is estimated from the letter count (about 0.75 em each); very wide text may still touch the edges
        let n = t.trim().chars().count().max(1);
        Some(format!("drawtext=fontfile='{}':textfile='{}':expansion=none:fontcolor=white:borderw=2:bordercolor=black:fontsize='min(h/12,w*1.25/{n})':x=(w-tw)/2:y={y}", font.display(), file.display()))
    }).collect()
}

/// Captions go on after scaling, so they are sized for the GIF itself, and before the palette, so it includes them.
fn gif_filter(text: &[String; 2]) -> String {
    let mut v = vec!["fps=15".to_string(), "scale=640:-2:flags=lanczos".into()];
    v.extend(captions(text));
    v.push("split[x][y];[x]palettegen[pal];[y][pal]paletteuse".into());
    v.join(",")
}
#[test]
fn gif_captions_sit_between_scale_and_palette() {
    let f = gif_filter(&["hello".into(), String::new()]);
    assert!(f.find("scale=").unwrap() < f.find("drawtext=").unwrap() && f.find("drawtext=").unwrap() < f.find("palettegen").unwrap());
    assert!(!gif_filter(&Default::default()).contains("drawtext"));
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
        if self.looked.is_none_or(|t| t.elapsed().as_secs() >= 5) {
            self.looked = Some(std::time::Instant::now());
            let game = games::current();
            // start only when a game first appears, so Stop stays stopped
            if game.is_some() && self.game.is_none() && self.rec.is_none() && opt("auto_game", "off") == "on" { self.start(false) }
            self.game = game;
        }
        self.discord.tick(match self.game.as_ref().filter(|_| opt("discord_game", "on") == "on") {
            Some(g) => (g.name.clone(), if self.rec.is_some() { format!("Using Apex · {line}") } else { "Using Apex".into() }, g.logo.clone(), g.name.clone()),
            None => (top.into(), format!("Using Apex · {line}"), "apex".into(), "Apex".into()),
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
            if let Some(v) = l.strip_prefix("L ") { self.level = v.parse::<f32>().unwrap_or(0.0) / 32768.0; self.wave.push(self.level); if self.wave.len() > 64 { self.wave.remove(0); } } else if let Some(t) = l.strip_prefix("H ") { if t.starts_with("clip trigger") { self.hit = Some(std::time::Instant::now()) } self.heard = t.into() }
        }
        while let Some((p, i, d)) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            let t = ctx.load_texture(p.to_string_lossy(), i, Default::default());
            self.thumbs.insert(p, Some((t, d)));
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
        if self.scanned.is_none_or(|t| t.elapsed().as_secs() >= 1) {
            self.cache = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x|  x == if self.filter == 3 { "png" } else { "mp4" })).collect();
            self.scanned = Some(std::time::Instant::now());
        }
        let mut v: Vec<PathBuf> = self.cache.iter().filter(|p| p.exists()).cloned().collect();
        let meta = |p: &PathBuf| fs::metadata(p).ok();
        if self.by_size { v.sort_by_key(|p| std::cmp::Reverse(meta(p).map(|m| m.len()))) } else { v.sort_by_key(|p| std::cmp::Reverse(meta(p).and_then(|m| m.modified().ok()))) }
        if self.oldest && !self.by_size { v.reverse() }
        let new: Vec<PathBuf> = v.iter().filter(|p| !self.thumbs.contains_key(*p)).cloned().collect();
        if !new.is_empty() {
            let (tx, rx) = mpsc::channel();
            // only replace the channel once the previous batch is done
            if self.rx.is_none() || self.thumbs.values().all(Option::is_some) {
                for p in &new { self.thumbs.insert(p.clone(), None); }
                std::thread::spawn(move || for p in new { if let Some(i) = thumb(&p) { let d = duration(&p); if tx.send((p, i, d)).is_err() { break } } });
                self.rx = Some(rx);
            }
        }
        self.tags = games::tags(&v);
        let (q, f) = (self.query.to_lowercase(), favs());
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
        let f = favs();
        let mut day = "";
        let age = |p: &PathBuf| fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs());
        let group = |p: &PathBuf, by_size: bool| if by_size { "By size" } else if age(p) < 86_400 { "Last 24 hours" } else if age(p) < 604_800 { "This week" } else { "Older" };
        let mut i = 0;
        while i < list.len() {
            let g = group(&list[i], self.by_size);
            if g != day { day = g; ui.add_space(8.0); ui.label(RichText::new(g).font(medium(12.5)).color(DIM)); }
            let row: Vec<_> = list[i..].iter().take(cols).take_while(|p| group(p, self.by_size) == g).cloned().collect();
            i += row.len();
            ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 12.0; for p in &row {
                let (r, resp) = ui.allocate_exact_size(vec2(cw, ph + 54.0), Sense::click());
                if !ui.is_rect_visible(r) { continue }
                let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), 0.18);
                let pic = Rect::from_min_size(r.min, vec2(cw, ph));
                ui.painter().rect_filled(r, 12, SURFACE.lerp_to_gamma(RAISED, h));
                if let Some(Some((t, d))) = self.thumbs.get(p) {
                    let z = 0.025 * h;
                    egui::Image::new(t).uv(Rect::from_min_max(pos2(z, z), pos2(1.0 - z, 1.0 - z))).corner_radius(egui::CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 }).paint_at(ui, pic);
                    if self.filter != 3 {
                        let badge = Rect::from_min_size(pic.right_bottom() - vec2(50.0, 26.0), vec2(42.0, 18.0));
                        ui.painter().rect_filled(badge, 5, Color32::from_black_alpha(210));
                        ui.painter().text(badge.center(), Align2::CENTER_CENTER, format!("{}:{:02}", *d as u64 / 60, *d as u64 % 60), FontId::monospace(11.0), Color32::WHITE);
                    }
                } else { spinner(ui.painter(), pic.center(), ui.input(|i| i.time) as f32); }
                let paint = ui.painter();
                fitted(paint, r.left_bottom() + vec2(12.0, -34.0), &p.file_stem().unwrap_or_default().to_string_lossy(), medium(13.0), TEXT, cw - 24.0);
                fitted(paint, r.left_bottom() + vec2(12.0, -15.0), &format!("{:.1} MB   {}", fs::metadata(p).map_or(0.0, |m| m.len() as f64 / 1e6), self.tags.get(p).map_or("", String::as_str)), FontId::proportional(11.0), DIM, cw - 24.0);
                paint.rect_stroke(r, 12, Stroke::new(1.0_f32, LINE.lerp_to_gamma(GREEN, h)), egui::StrokeKind::Inside);
                if let Some(n) = self.picked.iter().position(|x| x == p) {
                    paint.rect_stroke(r, 12, Stroke::new(2.0_f32, GREEN), egui::StrokeKind::Inside);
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
                    if !shot && !trashed && item(ui, Icon::Star, if fav { "Remove favorite" } else { "Add to favorites" }, TEXT) { if let Err(e) = toggle_fav(&file) { self.msg = e } ui.close_menu(); }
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
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut back = false;
        ui.horizontal(|ui| {
            back = ui.button("Back").clicked();
            ui.add_sized([(ui.available_width() - 130.0).max(60.0), 30.0], |ui: &mut Ui| ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(RichText::new(&name).font(head(15.0))).truncate())).inner);
            ui.label(RichText::new(format!("{:.1}s selected", b - a)).font(medium(12.5)).color(GREEN));
        });
        if back { self.player = None; return }
        ui.add_space(6.0);
        let frame = egui::Frame::new().fill(SURFACE).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(12).inner_margin(12);
        let (w, h) = (ui.available_width(), ui.available_height());
        let tools = |ui: &mut Ui| { egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().slider_width = 130.0;
            if let Some(i) = segmented(ui, "etab", Some(self.etab as usize), &["Trim", "Sound", "Export", "File"], Some(ui.available_width())) { self.etab = i as u8 }
            ui.add_space(12.0);
            if self.etab == 0 {
                let Some(pl) = &mut self.player else { return };
                section(ui, "Highlights", |ui| {
            if ui.button("Find highlights").on_hover_text("Marks the loudest moments").clicked() {
                pl.marks = highlights(&p);
                self.msg = if pl.marks.is_empty() { "No loud moments found".into() } else { format!("{} highlights marked", pl.marks.len()) };
                if let Err(e) = save_marks(&p, &pl.marks) { self.msg = e }
            }
            if ui.add_enabled(!pl.marks.is_empty(), egui::Button::new("Cut around next mark")).clicked() {
                if let Some(m) = pl.marks.iter().copied().find(|m| *m > pl.pos + 0.1).or_else(|| pl.marks.first().copied()) {
                    pl.pause();
                    (pl.start, pl.end) = ((m - 8.0).max(0.0), (m + 4.0).min(pl.len));
                    pl.seek(m);
                }
            }
        });
                section(ui, "Quick cuts", |ui| {
                    if ui.button("Whole clip").clicked() { (pl.start, pl.end) = (0.0, pl.len) }
                    for s in [10.0, 15.0, 30.0, 60.0] { if ui.button(format!("Last {s}s")).clicked() { (pl.start, pl.end) = ((pl.len - s).max(0.0), pl.len); pl.seek(pl.start) } }
                });
            }
            if self.etab == 1 {
                let Some(pl) = &mut self.player else { return };
        section(ui, "Volume", |ui| {
            let names: &[&str] = match pl.tracks { 0 => &[], 1 => &["All sound"], _ => &["Internal sound", "Microphone"] };
            let mut changed = false;
            ui.vertical(|ui| for (name, v) in names.iter().zip(&mut pl.vol) {
                let r = slider(ui, name, "", egui::Slider::new(v, 0..=200).suffix("%"));
                changed |= r.drag_stopped() || r.lost_focus();
            });
            if pl.tracks == 1 { ui.label(RichText::new("For separate mic and game sliders, turn on Separate audio tracks in Audio settings").small().color(DIM)); }
            if changed && pl.playing() { pl.seek(pl.pos) }
        });
            }
            if self.etab == 2 {
            if ui.add_enabled_ui(self.job.is_none() && b > a, |ui| ui.add_sized([ui.available_width(), 34.0], primary("Export trim"))).inner.clicked() {
                let out = free(folders::sub("Clips").join(format!("{}_trim_{a:.2}-{b:.2}.mp4", self.rename)));
                match Command::new("ffmpeg").args(["-n", "-v", "error", "-ss", &a.to_string(), "-to", &b.to_string(), "-i"]).arg(&p).args(self.filters(tracks, vol, b - a)).args((opt("clean", "on") == "on").then_some(["-map_metadata", "-1"]).into_iter().flatten()).args(self.mute.then_some("-an")).arg(out).stderr(errors_to_log()).spawn() {
                    Ok(c) => { self.job = Some(c); self.msg = "Exporting…".into() } Err(e) => self.msg = e.to_string() }
            }
            if self.job.is_some() && ui.button("Cancel").clicked() { if let Some(c) = &mut self.job { let _ = c.kill(); } }
            ui.add_space(10.0);
        section(ui, "Options", |ui| {
            let w = &mut ui.visuals_mut().widgets;
            for state in [&mut w.inactive, &mut w.hovered, &mut w.active] { state.corner_radius = 4.into() }
            ui.checkbox(&mut self.precise, "Frame exact (slower)");
            ui.checkbox(&mut self.mute, "No sound");
            ui.checkbox(&mut self.fade, "Fade in and out");
        });
        ui.label(RichText::new("Captions").font(medium(12.0)).color(DIM));
        for (text, hint) in self.caption.iter_mut().zip(["Top text", "Bottom text"]) {
            ui.add(egui::TextEdit::singleline(text).hint_text(hint).char_limit(60).desired_width(ui.available_width()));
        }
        ui.add_space(12.0);
        for (label, id, val, opts) in [("Format", "fmt", &mut self.aspect, &["Original", "9:16", "1:1", "4:3"][..]), ("Quality", "res", &mut self.res, &["Source", "1080p", "720p"][..]), ("Speed", "spd", &mut self.speed, &["1x", "0.5x", "2x"][..])] {
            section(ui, label, |ui| if let Some(i) = segmented(ui, id, Some(*val as usize), opts, None) { *val = i as u8 });
        }
        section(ui, "Share", |ui| {
            if ui.add_enabled(self.job.is_none() && b > a, egui::Button::new("Export GIF")).on_hover_text("Trimmed range, saved to your clips folder").clicked() {
                let out = free(folders::sub("GIFs").join(format!("{}_{a:.2}-{b:.2}.gif", self.rename)));
                match Command::new("ffmpeg").args(["-n", "-v", "error", "-ss", &a.to_string(), "-to", &b.to_string(), "-i"]).arg(&p).args(["-vf", &gif_filter(&self.caption)]).arg(out).stderr(errors_to_log()).spawn() {
                    Ok(c) => { self.job = Some(c); self.msg = "Making GIF…".into() } Err(e) => self.msg = e.to_string() }
            }
            if ui.add_enabled(self.job.is_none() && b > a, egui::Button::new("Export MP3")).on_hover_text("Sound of the trimmed range").clicked() {
                let out = free(folders::sub("Clips").join(format!("{}_{a:.2}-{b:.2}.mp3", self.rename)));
                match Command::new("ffmpeg").args(["-n", "-v", "error", "-ss", &a.to_string(), "-to", &b.to_string(), "-i"]).arg(&p).args((tracks > 1).then_some(["-filter_complex", "amix=inputs=2"]).into_iter().flatten()).args(["-vn", "-q:a", "2"]).arg(out).stderr(errors_to_log()).spawn() {
                    Ok(c) => { self.job = Some(c); self.msg = "Saving audio to your clips folder…".into() } Err(e) => self.msg = e.to_string() }
            }
            if ui.button("Save frame").clicked() {
                if let Some(at) = self.player.as_ref().map(|x| x.pos) {
                    let out = free(folders::sub("Screenshots").join(format!("{}_frame_{at:.2}.png", self.rename)));
                    let ok = Command::new("ffmpeg").args(["-n", "-v", "error", "-ss", &at.to_string(), "-i"]).arg(&p).args(["-frames:v", "1"]).arg(out).status().is_ok_and(|s| s.success());
                    self.msg = if ok { "Frame saved to Screenshots".into() } else { "Could not save frame".into() };
                }
            }
            if self.job.is_some() { let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover()); spinner(ui.painter(), r.center(), ui.input(|i| i.time) as f32); }
            if ui.button("Copy file").clicked() { self.msg = copy_file(&p).err().unwrap_or("Copied. Paste with Ctrl+V".into()); }
            if ui.add_enabled(self.job.is_none(), egui::Button::new("Shrink to 10 MB")).clicked() {
                let len = self.player.as_ref().map_or(0.0, |x| x.len);
                match shrink(&p, len) { Ok(c) => { self.job = Some(c); self.msg = "Shrinking…".into() } Err(e) => self.msg = e }
            }
        });
            }
            if self.etab == 3 {
        section(ui, "Clip", |ui| {
            if ui.selectable_label(favs().contains(&name), "Favorite").clicked() { if let Err(e) = toggle_fav(&name) { self.msg = e } }
            ui.add(egui::TextEdit::singleline(&mut self.rename).desired_width(200.0));
            let to = p.with_file_name(format!("{}.mp4", self.rename));
            if ui.button("Rename").clicked() {
                // never overwrite or escape the folder
                if self.rename.is_empty() || self.rename.contains('/') || to.exists() { self.msg = "Choose a new, unused name".into() }
                else { match rename(&p, &self.rename) { Ok(_) => self.player = None, Err(e) => self.msg = e.to_string() } }
            }
            let trashed = self.filter == 2;
            if ui.add(egui::Button::new(RichText::new(if self.confirm { "Click again: delete forever" } else { "Delete permanently" }).color(Color32::WHITE)).fill(Color32::from_rgb(130, 24, 34))).clicked() {
                if self.confirm { match fs::remove_file(&p) { Ok(_) => self.player = None, Err(e) => self.msg = e.to_string() } }
                self.confirm = !self.confirm;
            }
            if ui.button(RichText::new(if trashed { "Restore" } else { "Move to trash" }).color(if trashed { GREEN } else { RED })).clicked() {
                let dir = if trashed { folders::sub("Clips") } else { clips_dir().join(".trash") };
                let dest = dir.join(&name);
                if dest.exists() { self.msg = "A file with that name is already there".into() }
                else { match fs::create_dir_all(&dir).and_then(|_| fs::rename(&p, dest)) { Ok(_) => self.player = None, Err(e) => self.msg = e.to_string() } }
            }
        });
            }
        }); };
        if w >= 720.0 || h < 520.0 {
            egui::SidePanel::right("tools").exact_width((w * 0.3).clamp(190.0, 320.0)).resizable(false).frame(frame).show_separator_line(false).show_inside(ui, tools);
        } else {
            egui::TopBottomPanel::bottom("tools-low").exact_height((h * 0.3).clamp(100.0, 220.0)).frame(frame).show_separator_line(false).show_inside(ui, tools);
        }
        egui::TopBottomPanel::bottom("timeline").frame(frame).show_separator_line(false).show_inside(ui, |ui| if let Some(pl) = &mut self.player { pl.timeline(ui) });
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(6)).show_inside(ui, |ui| if let Some(pl) = &mut self.player { pl.preview(ui) });
    }
    /// ffmpeg arguments for the editor options. With nothing changed this is a plain stream copy.
    fn filters(&self, tracks: usize, vol: [u32; 2], len: f64) -> Vec<String> {
        let (mut v, mut a) = (Vec::new(), Vec::new());
        if let Some(r) = [None, Some("9/16"), Some("1"), Some("4/3")][self.aspect as usize] { v.push(format!("crop='trunc(min(iw,ih*{r})/2)*2':'trunc(min(ih,iw/({r}))/2)*2'")); }
        if self.res != 0 { v.push(format!("scale=-2:'min(ih,{})'", if self.res == 1 { 1080 } else { 720 })); }
        if self.speed != 0 { let k = if self.speed == 1 { 0.5 } else { 2.0 }; v.push(format!("setpts=PTS/{k}")); a.push(format!("atempo={k}")); }
        if self.fade {
            let end = (len / [1.0, 0.5, 2.0][self.speed as usize] - 0.5).max(0.0);
            v.push(format!("fade=t=in:d=0.5,fade=t=out:st={end}:d=0.5")); a.push(format!("afade=t=in:d=0.5,afade=t=out:st={end}:d=0.5"));
        }
        // last, so captions sit on the cropped and scaled frame
        v.extend(captions(&self.caption));
        let mix = tracks > 1 && !self.mute;
        if !mix && vol[0] != 100 { a.push(format!("volume={}", vol[0] as f32 / 100.0)); }
        let plain = v.is_empty() && a.is_empty() && !mix && !self.precise;
        let mut out: Vec<String> = Vec::new();
        let mut arg = |x: &[&str]| out.extend(x.iter().map(|s| s.to_string()));
        if mix {
            a.insert(0, "amix=inputs=2:normalize=0".into());
            let graph = format!("[0:a:0]volume={}[d];[0:a:1]volume={}[m];[d][m]{}[a]", vol[0] as f32 / 100.0, vol[1] as f32 / 100.0, a.join(","));
            arg(&["-filter_complex", &graph, "-map", "0:v", "-map", "[a]"]);
        } else {
            arg(&["-map", "0"]);
            if !a.is_empty() && !self.mute { arg(&["-af", &a.join(",")]); }
        }
        if !v.is_empty() { arg(&["-vf", &v.join(",")]); }
        if plain { arg(&["-c", "copy"]); return out }
        if v.is_empty() && !self.precise { arg(&["-c:v", "copy"]); } else { arg(&["-c:v", "libx264", "-crf", "18", "-preset", "veryfast"]); }
        arg(&["-c:a", "aac"]);
        out
    }
    fn settings(&mut self, ui: &mut Ui) {
        let before = self.cfg.clone().unwrap();
        let mut c = before.clone();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut devs = s(&["off"]); devs.extend(self.devices.clone());
        if self.rec.is_some() { ui.colored_label(RED, "Stop recording to change capture settings"); }
        let (title, about) = [("Recording", "How Apex captures your gameplay"), ("Audio", "What you hear in your clips"), ("Voice clipping", "Say a phrase or clap to save a clip"), ("Storage", "Where clips and screenshots are kept"), ("Keybinds", "Control Apex from inside any game"), ("Privacy & security", "Choose what Apex captures, shares and remembers"), ("General", "Account, startup and cleanup")][self.tab as usize];
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            icons::draw(ui.painter(), [Icon::Record, Icon::Audio, Icon::Voice, Icon::Folder, Icon::Keys, Icon::Shield, Icon::General][self.tab as usize], r.center(), GREEN);
            ui.label(RichText::new(title).font(head(22.0)).color(TEXT));
        });
        ui.label(RichText::new(about).color(DIM)); ui.add_space(12.0);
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
                    row(ui, "Sensitivity", "High accepts more, Low is strict", |ui| {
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
        ui.label(RichText::new("Info").font(head(22.0)).color(TEXT));
        ui.label(RichText::new(format!("Version {}", update::VERSION)).color(DIM));
        ui.add_space(10.0);
        card(ui, "Getting started", |ui| for t in ["1. Press Start replay.", "2. Play your game.", "3. Press your clip key. The clip appears in All clips."] { ui.label(t); });
        card(ui, "Shortcuts", |ui| {
            ui.horizontal_wrapped(|ui| { for (k, d) in self.keys.iter().zip(DEFAULT_KEYS) { key(ui, k, d.0) } });
            ui.label(RichText::new("In app: Ctrl+F search · Ctrl+L latest clip · Ctrl+B sidebar · Space play · I / O trim · arrows step frames").color(DIM));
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
        ctx.request_repaint_after(std::time::Duration::from_millis(if self.voice.is_some() || self.rx.is_some() { 80 } else { 500 }));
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
        let width = ctx.screen_rect().width();
        let narrow = width < 720.0;
        let bar = |x: i8, y: i8| egui::Frame::new().fill(Color32::BLACK).inner_margin(egui::Margin::symmetric(x, y));
        self.spots[3] = egui::TopBottomPanel::bottom("status").frame(bar(14, 5)).show(ctx, |ui| ui.horizontal(|ui| {
            if missing() && ui.button("Install missing parts").clicked() { if let Err(e) = setup() { self.msg = e; } }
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
            if !narrow { ui.label(RichText::new("Apex").font(head(17.0)).color(TEXT)); ui.add_space(10.0); }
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
                let secs = self.cfg.as_ref().map_or(60, |c| c.secs);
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
                        for n in [30, 10] { if width > 1000.0 && secs > n && ui.button(format!("{n}s")).on_hover_text(format!("Clip only the last {n} seconds")).clicked() { self.msg = save_last(n).err().unwrap_or(format!("Saved the last {n} seconds")) } }
                        if b.clicked() { match save() { Ok(_) => { self.ripple = Some(std::time::Instant::now()); self.msg = "Clip saved".into() } Err(e) => self.msg = e } }
                        if let Some(t) = self.ripple.map(|r| r.elapsed().as_secs_f32() / 0.5).filter(|t| *t < 1.0) {
                            ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("ring"))).rect_stroke(b.rect.expand(14.0 * ease(t)), 12, Stroke::new(2.0_f32, GREEN.gamma_multiply(1.0 - t)), egui::StrokeKind::Outside);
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
            const ITEMS: [(u8, u8, Icon, &str); 12] = [(0, 0, Icon::Clips, "All clips"), (0, 1, Icon::Star, "Favorites"), (0, 3, Icon::Shots, "Screenshots"), (0, 2, Icon::Trash, "Trash"), (1, 0, Icon::Record, "Recording"), (1, 1, Icon::Audio, "Audio"), (1, 2, Icon::Voice, "Voice clipping"), (1, 3, Icon::Folder, "Storage"), (1, 4, Icon::Keys, "Keybinds"), (1, 5, Icon::Shield, "Privacy"), (1, 6, Icon::General, "General"), (2, 0, Icon::Info, "Info")];
            let foot = if width < 920.0 { 0.0 } else { 34.0 };
            let h = ((ui.available_height() - foot - 66.0) / 12.0).clamp(24.0, 34.0);
            egui::ScrollArea::vertical().max_height(ui.available_height() - foot).auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let cur = match self.page { 0 => [0, 1, 3, 2][self.filter as usize], 1 => self.tab as usize + 4, _ => 11 };
                let gap = |i: usize| if i == 0 || i == 4 { 24.0 } else if i == 11 { 14.0 } else { 0.0 };
                let target: f32 = (0..=cur).map(gap).sum::<f32>() + cur as f32 * h;
                let y = ui.ctx().animate_value_with_time(egui::Id::new("nav-pill"), target, 0.2);
                let origin = ui.cursor().min;
                let w = ui.available_width();
                let pill = Rect::from_min_size(origin + vec2(0.0, y), vec2(w, h - 2.0));
                ui.painter().rect_filled(pill, 8, RAISED);
                ui.painter().rect_filled(Rect::from_center_size(pos2(pill.left() + 1.5, pill.center().y), vec2(3.0, h * 0.45)), 2, GREEN);
                for (i, (page, id, ic, name)) in ITEMS.into_iter().enumerate() {
                    if gap(i) > 0.0 {
                        let (r, _) = ui.allocate_exact_size(vec2(w, gap(i)), Sense::hover());
                        if open > 0.6 && i < 11 { ui.painter().text(r.left_center() + vec2(10.0, 1.0), Align2::LEFT_CENTER, if page == 0 { "Library" } else { "Settings" }, medium(11.0), DIM); }
                        else { ui.painter().hline(r.left() + 8.0..=r.right() - 8.0, r.center().y, Stroke::new(1.0_f32, LINE)); }
                    }
                    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), 0.14);
                    let r = Rect::from_min_size(r.min, vec2(w, h - 2.0));
                    let p = ui.painter().with_clip_rect(r);
                    p.rect_filled(r, 8, Color32::from_white_alpha((7.0 * hov) as u8));
                    let tint = DIM.lerp_to_gamma(TEXT, if i == cur { 1.0 } else { hov });
                    icons::draw(&p, ic, r.left_center() + vec2(15.0, 0.0), if i == cur { GREEN } else { tint });
                    if open > 0.6 { p.text(r.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, name, medium(13.0), tint.gamma_multiply(open)); }
                    match (page, id) { (0, 0) => self.spots[4] = r, (1, 0) => self.spots[5] = r, (2, _) => self.spots[6] = r, _ => {} }
                    let resp = if open < 0.6 { resp.on_hover_text(name) } else { resp };
                    if resp.clicked() {
                        match page { 0 => { (self.page, self.filter) = (0, id); self.scanned = None } 1 => (self.page, self.tab) = (1, id), _ => self.page = 2 }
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
            if self.page == 2 || self.page == 1 {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let w = (ui.available_width() - 10.0).min(700.0);
                    let side = ((ui.available_width() - w) / 2.0).max(0.0);
                    ui.horizontal(|ui| { ui.add_space(side); ui.vertical(|ui| { ui.set_width(w); if self.page == 2 { self.info(ui) } else { self.settings(ui) } }); });
                });
            }
            else if self.player.is_some() { self.editor(ui); }
            else if self.viewing.is_some() { self.viewer(ui) }
            else {
                let list = self.clips();
                let bytes: u64 = list.iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(["All clips", "Favorites", "Trash", "Screenshots"][self.filter as usize]).font(head(22.0)).color(TEXT));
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
        let mut app = App::default();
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
