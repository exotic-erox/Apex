use eframe::egui::{self, pos2, vec2, Color32, Rect, Sense, Stroke};
use std::{io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::mpsc};
pub const GREEN: Color32 = Color32::from_rgb(34, 214, 118);
pub const RED: Color32 = Color32::from_rgb(255, 61, 76);
pub const LINE: Color32 = Color32::from_rgb(30, 32, 35);
const W: usize = 640;
const H: usize = 360;

/// ffmpeg decodes frames for the preview; ffplay plays the sound.
pub struct Player { pub edit: crate::edit::Edit, peaks: Vec<f32>, peaks_rx: Option<mpsc::Receiver<Vec<f32>>>, hist: Vec<(f64, f64)>, at: usize, looping: bool, pub tracks: usize, pub vol: [u32; 2], extra: Option<Child>, live: bool, pub marks: Vec<f64>, pub path: PathBuf, pub len: f64, pub start: f64, pub end: f64, pub pos: f64, from: f64, frames: u32, video: Option<Child>, audio: Option<Child>, rx: Option<mpsc::Receiver<Vec<u8>>>, tex: Option<egui::TextureHandle>, drag: u8, strip: Vec<egui::TextureHandle>, strip_rx: Option<mpsc::Receiver<egui::ColorImage>> }

fn kill(c: &mut Option<Child>) { if let Some(mut c) = c.take() { let _ = c.kill(); let _ = c.wait(); } }
impl Drop for Player { fn drop(&mut self) { self.pause() } }

impl Player {
    pub fn open(path: &Path, len: f64) -> Self {
        let out = Command::new("ffprobe").args(["-v", "quiet", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0"]).arg(path).output();
        let tracks = out.map_or(0, |o| String::from_utf8_lossy(&o.stdout).lines().count().min(2));
        let (wtx, wrx) = mpsc::channel();
        let src = path.to_path_buf();
        std::thread::spawn(move || {
            let Ok(o) = Command::new("ffmpeg").args(["-v", "quiet", "-i"]).arg(src).args(["-vn", "-ac", "1", "-ar", "4000", "-f", "s16le", "-"]).output() else { return };
            let s: Vec<f32> = o.stdout.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs() as f32 / 32768.0).collect();
            let _ = wtx.send(s.chunks((s.len() / 160).max(1)).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect());
        });
        let mut p = Player { edit: Default::default(), peaks: Vec::new(), peaks_rx: Some(wrx), hist: vec![(0.0, len)], at: 0, looping: false, tracks, vol: [100; 2], extra: None, live: false, marks: crate::clipping::marks(path), path: path.into(), len, start: 0.0, end: len, pos: 0.0, from: 0.0, frames: 0, video: None, audio: None, rx: None, tex: None, drag: 0, strip: Vec::new(), strip_rx: None };
        // filmstrip for the timeline, decoded off the UI thread
        let (tx, rx) = mpsc::channel();
        let file = p.path.clone();
        std::thread::spawn(move || for i in 0..10 {
            let Ok(o) = Command::new("ffmpeg").args(["-v", "quiet", "-ss", &(len * (i as f64 + 0.5) / 10.0).to_string(), "-i"]).arg(&file).args(["-frames:v", "1", "-vf", "scale=96:54", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output() else { break };
            if o.stdout.len() != 96 * 54 * 3 || tx.send(egui::ColorImage::from_rgb([96, 54], &o.stdout)).is_err() { break }
        });
        p.strip_rx = Some(rx);
        p.decode(false);
        p
    }
    pub fn playing(&self) -> bool { self.video.is_some() && self.rx.is_some() && self.live }
    pub fn pause(&mut self) { kill(&mut self.video); kill(&mut self.audio); kill(&mut self.extra); self.rx = None; }
    pub fn seek(&mut self, t: f64) { let was = self.playing(); self.pos = t.clamp(0.0, (self.len - 0.05).max(0.0)); self.decode(was); }
    pub fn toggle(&mut self) { if self.playing() { self.pause() } else { if self.pos >= self.len - 0.1 { self.pos = 0.0 } self.decode(true) } }
    fn decode(&mut self, play: bool) {
        self.pause();
        self.live = play;
        (self.from, self.frames) = (self.pos, 0);
        let mut c = Command::new("ffmpeg");
        c.args(["-v", "quiet"]);
        if play { c.arg("-re"); }
        c.args(["-ss", &self.pos.to_string(), "-i"]).arg(&self.path);
        if !play { c.args(["-frames:v", "1"]); }
        c.args(["-vf", "fps=30,scale=640:360:force_original_aspect_ratio=decrease,pad=640:360:(ow-iw)/2:(oh-ih)/2", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).stdout(Stdio::piped());
        let Ok(mut child) = c.spawn() else { return };
        let Some(mut out) = child.stdout.take() else { return };
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || loop { let mut f = vec![0; W * H * 3]; if out.read_exact(&mut f).is_err() || tx.send(f).is_err() { break } });
        (self.video, self.rx) = (Some(child), Some(rx));
        if play {
            let sound = |i: usize| Command::new("ffplay").args(["-nodisp", "-vn", "-autoexit", "-v", "quiet", "-ast", &format!("a:{i}"), "-af", &format!("volume={}", self.vol[i] as f32 / 100.0), "-ss", &self.pos.to_string()]).arg(&self.path).spawn().ok();
            // a second player for the second track, so the preview matches the export
            (self.audio, self.extra) = (sound(0), if self.tracks > 1 { sound(1) } else { None });
        }
    }
    pub fn preview(&mut self, ui: &mut egui::Ui) {
        let mut done = false;
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(f) => {
                    let img = egui::ColorImage::from_rgb([W, H], &f);
                    match &mut self.tex { Some(t) => t.set(img, Default::default()), None => self.tex = Some(ui.ctx().load_texture("preview", img, Default::default())) }
                    if self.playing() { self.frames += 1; self.pos = (self.from + self.frames as f64 / 30.0).min(self.len); }
                }
                Err(mpsc::TryRecvError::Disconnected) => done = true,
                Err(_) => {}
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(10));
        }
        if done { self.pause() }
        if self.looping && self.playing() && self.pos >= self.end { self.seek(self.start) }
        let (area, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let h = area.height().min(area.width() * 9.0 / 16.0);
        let r = Rect::from_center_size(area.center(), vec2(h * 16.0 / 9.0, h));
        ui.painter().rect_filled(r, 0, Color32::from_rgb(8, 8, 9));
        if let Some(t) = &self.tex { egui::Image::new(t).paint_at(ui, r); }
        crate::style::clip_corners(ui.painter(), r, 18.0, Color32::BLACK);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.toggle() }
    }
    pub fn timeline(&mut self, ui: &mut egui::Ui) {
        const RULER: f32 = 18.0;
        let tall = ui.ctx().screen_rect().height();
        let wave_h = if tall < 520.0 { 0.0 } else if tall < 620.0 { 26.0 } else { 40.0 };
        let (full, resp) = ui.allocate_exact_size(vec2(ui.available_width(), RULER + 46.0 + if wave_h > 0.0 { 6.0 + wave_h } else { 0.0 }), Sense::click_and_drag());
        let track = full.shrink2(vec2(10.0, 0.0));
        let strip = Rect::from_min_size(track.min + vec2(0.0, RULER), vec2(track.width(), 46.0));
        let wave = Rect::from_min_size(strip.left_bottom() + vec2(0.0, 6.0), vec2(track.width(), wave_h));
        let len = self.len.max(0.1);
        let x = |t: f64| track.left() + (t / len) as f32 * track.width();
        while let Some(img) = self.strip_rx.as_ref().and_then(|r| r.try_recv().ok()) { self.strip.push(ui.ctx().load_texture("strip", img, Default::default())); }
        if let Some(v) = self.peaks_rx.as_ref().and_then(|r| r.try_recv().ok()) { self.peaks = v }
        if self.strip.len() < 10 { ui.ctx().request_repaint_after(std::time::Duration::from_millis(100)); }
        let p = ui.painter();
        p.rect_filled(strip, 4, Color32::from_rgb(16, 17, 19));
        p.rect_filled(wave, 4, Color32::from_rgb(6, 6, 7));
        let cell = strip.width() / 10.0;
        let ratio = (cell / strip.height()) / (16.0 / 9.0);
        let (cu, cv) = if ratio < 1.0 { ((1.0 - ratio) / 2.0, 0.0) } else { (0.0, (1.0 - 1.0 / ratio) / 2.0) };
        for (i, t) in self.strip.iter().enumerate() { p.image(t.id(), Rect::from_min_size(strip.min + vec2(i as f32 * cell, 0.0), vec2(cell, strip.height())), Rect::from_min_max(pos2(cu, cv), pos2(1.0 - cu, 1.0 - cv)), Color32::from_gray(210)); }
        let step = [0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0].into_iter().find(|s| (s / len) as f32 * track.width() >= 64.0).unwrap_or(600.0);
        let mut at = 0.0;
        while at <= len {
            p.vline(x(at), track.top() + 13.0..=strip.top() - 1.0, Stroke::new(1.0_f32, LINE));
            if x(at) < track.right() - 30.0 { p.text(pos2(x(at) + 7.0, track.top() + 8.0), egui::Align2::LEFT_CENTER, clock(at, step < 1.0), egui::FontId::monospace(10.0), Color32::from_gray(120)); }
            at += step;
        }
        let shape: Vec<f32> = self.peaks.clone();
        let (lo, hi) = shape.iter().fold((1.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        let grow = ui.ctx().animate_bool_with_time(egui::Id::new(("wave", &self.path)), !shape.is_empty(), 0.5);
        let shape: Vec<f32> = shape.iter().map(|v| ((v - lo) / (hi - lo).max(0.08)).clamp(0.0, 1.0).powf(1.4) * grow).collect();
        if wave_h > 0.0 { crate::bird::wave(p, wave.shrink2(vec2(0.0, 3.0)), &shape, |k| { let t = k as f64 * len; if t >= self.start && t <= self.end { 1.0 } else { 0.22 } }); }
        let (a, b) = (x(self.start), x(self.end));
        for cut in [Rect::from_min_max(strip.min, pos2(a, strip.bottom())), Rect::from_min_max(pos2(b, strip.top()), strip.max)] { p.rect_filled(cut, 0, Color32::from_black_alpha(180)); }
        for y in [strip.top() + 1.0, strip.bottom() - 1.0] { p.hline(a..=b, y, Stroke::new(2.0_f32, GREEN)); }
        let left = Rect::from_min_max(pos2(a - 9.0, strip.top()), pos2(a, strip.bottom()));
        let right = Rect::from_min_max(pos2(b, strip.top()), pos2(b + 9.0, strip.bottom()));
        p.rect_filled(left, egui::CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 }, GREEN);
        p.rect_filled(right, egui::CornerRadius { nw: 0, sw: 0, ne: 5, se: 5 }, GREEN);
        for h in [left, right] { p.vline(h.center().x, h.center().y - 8.0..=h.center().y + 8.0, Stroke::new(1.5_f32, Color32::BLACK)); }
        for &m in &self.marks { p.circle_filled(pos2(x(m), strip.top() - 3.0), 3.5, RED); }
        for &(from, to) in &self.edit.parts { p.rect_filled(Rect::from_min_max(pos2(x(from), strip.top() - 5.0), pos2(x(to), strip.top() - 2.0)), 0, GREEN.gamma_multiply(0.6)); }
        for f in &self.edit.fx {
            let col = match f.kind { crate::edit::Kind::Zoom => Color32::from_rgb(237, 239, 241), crate::edit::Kind::Slow => GREEN, crate::edit::Kind::Freeze => RED, crate::edit::Kind::Text(..) => Color32::from_rgb(134, 140, 148) };
            let end = if f.kind == crate::edit::Kind::Freeze { f.at } else { (f.at + f.len).min(len) };
            crate::style::chamfer(p, Rect::from_min_max(pos2(x(f.at), strip.bottom() - 8.0), pos2(x(end).max(x(f.at) + 7.0), strip.bottom() - 2.0)), 3.0, col, Stroke::NONE);
        }
        let head = x(self.pos);
        p.vline(head, track.top() + 8.0..=full.bottom(), Stroke::new(1.5_f32, Color32::WHITE));
        p.circle_filled(pos2(head, track.top() + 8.0), 5.0, Color32::WHITE);
        let near = |at: egui::Pos2| if left.expand2(vec2(4.0, 0.0)).contains(at) { 1 } else if right.expand2(vec2(4.0, 0.0)).contains(at) { 2 } else { 0 };
        if self.drag != 0 && resp.dragged() || resp.hover_pos().is_some_and(|h| near(h) != 0) { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal); }
        if let Some(m) = resp.interact_pointer_pos() {
            let t = (((m.x - track.left()) / track.width()) as f64 * len).clamp(0.0, len);
            if resp.drag_started() || resp.clicked() { self.drag = near(ui.input(|i| i.pointer.press_origin()).unwrap_or(m)); }
            match self.drag { 1 => self.start = t.min(self.end - 0.1).max(0.0), 2 => self.end = t.max(self.start + 0.1).min(len), _ => {} }
            // decode once on release, not on every drag pixel
            if self.drag == 0 { if resp.clicked() || resp.drag_stopped() { self.seek(t) } else { self.pause(); self.pos = t } }
        }
        let (mut play, mut step) = (false, 0.0);
        if ui.memory(|m| m.focused().is_none()) {
            ui.input(|i| {
                play = i.key_pressed(egui::Key::Space);
                if i.key_pressed(egui::Key::ArrowLeft) { step = -1.0 / 30.0 }
                if i.key_pressed(egui::Key::ArrowRight) { step = 1.0 / 30.0 }
                if i.key_pressed(egui::Key::I) { self.start = self.pos.min(self.end - 0.1).max(0.0) }
                if i.key_pressed(egui::Key::O) { self.end = self.pos.max(self.start + 0.1).min(len) }
            });
        }
        // an edit is remembered once the mouse is released
        if !ui.input(|i| i.pointer.any_down()) && self.hist[self.at] != (self.start, self.end) {
            self.hist.truncate(self.at + 1);
            self.hist.push((self.start, self.end));
            self.at += 1;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.available_width() < 640.0 { ui.spacing_mut().button_padding.x = 6.0; ui.spacing_mut().item_spacing.x = 4.0; }
            let label = if self.playing() { "Pause" } else { "Play" };
            play |= ui.add(crate::style::primary(label).min_size(vec2(68.0, 30.0))).clicked();
            if ui.button("-5s").clicked() { step = -5.0 }
            if ui.button("+5s").clicked() { step = 5.0 }
            ui.monospace(format!("{} / {}", clock(self.pos, true), clock(len, true)));
            ui.separator();
            if ui.button("Set in").on_hover_text("I").clicked() { self.start = self.pos.min(self.end - 0.1).max(0.0) }
            if ui.button("Set out").on_hover_text("O").clicked() { self.end = self.pos.max(self.start + 0.1).min(len) }
            ui.toggle_value(&mut self.looping, "Loop");
            if ui.add_enabled(self.at > 0, egui::Button::new("Undo")).clicked() { self.at -= 1; (self.start, self.end) = self.hist[self.at] }
            if ui.add_enabled(self.at + 1 < self.hist.len(), egui::Button::new("Redo")).clicked() { self.at += 1; (self.start, self.end) = self.hist[self.at] }
        });
        if play { self.toggle() }
        if step != 0.0 { self.pause(); self.seek(self.pos + step) }
    }
}
fn clock(t: f64, fine: bool) -> String {
    let m = (t / 60.0) as u64;
    if fine { format!("{m}:{:04.1}", t % 60.0) } else { format!("{m}:{:02}", t as u64 % 60) }
}
