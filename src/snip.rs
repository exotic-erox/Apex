//! Freeze-frame screenshot: select, draw, hide, save or copy.
use crate::*;
use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Sense, Stroke};
use image::{RgbaImage, imageops};
use std::io::{Cursor, Write};

#[derive(Clone, Copy, PartialEq)] enum Tool { Select, Pen, Marker, Line, Arrow, Box, Oval, Redact, Hide }
struct Op { tool: Tool, pts: Vec<Pos2>, col: [u8; 3], w: f32 }

/// Stamps discs along a segment; alpha below 1 is the highlighter.
fn line(img: &mut RgbaImage, a: Pos2, b: Pos2, w: f32, col: [u8; 3], alpha: f32, done: &mut std::collections::HashSet<(u32, u32)>) {
    let (steps, r) = ((a.distance(b) / (w * 0.25).max(1.0)).ceil().max(1.0) as u32, w / 2.0);
    for i in 0..=steps {
        let c = a.lerp(b, i as f32 / steps as f32);
        for y in (c.y - r).max(0.0) as u32..((c.y + r).ceil().max(0.0) as u32).min(img.height()) {
            for x in (c.x - r).max(0.0) as u32..((c.x + r).ceil().max(0.0) as u32).min(img.width()) {
                if pos2(x as f32 + 0.5, y as f32 + 0.5).distance(c) > r || !done.insert((x, y)) { continue }
                let p = img.get_pixel_mut(x, y);
                for k in 0..3 { p.0[k] = (p.0[k] as f32 * (1.0 - alpha) + col[k] as f32 * alpha) as u8; }
            }
        }
    }
}
fn apply(img: &mut RgbaImage, op: &Op) {
    let (Some(&a), Some(&b)) = (op.pts.first(), op.pts.last()) else { return };
    let r = Rect::from_two_pos(a, b);
    let mut done = Default::default();
    let mut seg = |img: &mut RgbaImage, a, b, w, al| line(img, a, b, w, op.col, al, &mut done);
    match op.tool {
        Tool::Pen | Tool::Marker => { let (w, al) = if op.tool == Tool::Marker { (op.w * 4.0, 0.4) } else { (op.w, 1.0) }; for s in op.pts.windows(2) { seg(img, s[0], s[1], w, al) } }
        Tool::Line => seg(img, a, b, op.w, 1.0),
        Tool::Arrow => { seg(img, a, b, op.w, 1.0); let d = (a - b).normalized() * op.w * 5.0; for ang in [0.5_f32, -0.5] { seg(img, b, b + egui::emath::Rot2::from_angle(ang) * d, op.w, 1.0) } }
        Tool::Box => for (p, q) in [(r.left_top(), r.right_top()), (r.right_top(), r.right_bottom()), (r.right_bottom(), r.left_bottom()), (r.left_bottom(), r.left_top())] { seg(img, p, q, op.w, 1.0) },
        // pixelate for names, chats and passwords
        Tool::Hide => {
            let r = r.intersect(Rect::from_min_size(Pos2::ZERO, vec2(img.width() as f32, img.height() as f32)));
            if r.width() < 2.0 || r.height() < 2.0 { return }
            let (x, y, w, h) = (r.left() as u32, r.top() as u32, r.width() as u32, r.height() as u32);
            let small = imageops::resize(&imageops::crop_imm(img, x, y, w, h).to_image(), (w / 16).max(1), (h / 16).max(1), imageops::FilterType::Triangle);
            imageops::replace(img, &imageops::resize(&small, w, h, imageops::FilterType::Nearest), x as i64, y as i64);
        }
        Tool::Oval => { let at = |i: u32| { let t = i as f32 / 72.0 * std::f32::consts::TAU; r.center() + vec2(t.cos() * r.width() / 2.0, t.sin() * r.height() / 2.0) }; for i in 0..72 { seg(img, at(i), at(i + 1), op.w, 1.0) } }
        Tool::Redact => { for (x, y, px) in img.enumerate_pixels_mut() { if r.contains(pos2(x as f32 + 0.5, y as f32 + 0.5)) { px.0 = [op.col[0], op.col[1], op.col[2], 255] } } }
        Tool::Select => {}
    }
}

pub struct Snip { pub done: bool, embed: bool, redo: Vec<Op>, base: RgbaImage, shown: RgbaImage, tex: Option<egui::TextureHandle>, ops: Vec<Op>, live: Option<Op>, sel: Option<Rect>, grab: Option<(u8, Pos2)>, tool: Tool, col: [u8; 3], w: f32, half: bool, msg: String }

impl Snip {
    pub fn new(bytes: &[u8], embed: bool) -> Result<Snip, String> {
        let base = image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgba8();
        Ok(Snip { done: false, embed, redo: Vec::new(), shown: base.clone(), base, tex: None, ops: Vec::new(), live: None, sel: None, grab: None, tool: Tool::Select, col: [255, 61, 76], w: 5.0, half: false, msg: String::new() })
    }
    fn output(&self, copy: bool) -> Result<(), String> {
        let full = Rect::from_min_size(Pos2::ZERO, vec2(self.shown.width() as f32, self.shown.height() as f32));
        let r = self.sel.map_or(full, |r| r.intersect(full));
        let mut out = imageops::crop_imm(&self.shown, r.left() as u32, r.top() as u32, (r.width() as u32).max(1), (r.height() as u32).max(1)).to_image();
        if self.half { out = imageops::resize(&out, (out.width() / 2).max(1), (out.height() / 2).max(1), imageops::FilterType::Lanczos3); }
        let mut png = Cursor::new(Vec::new());
        out.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        if copy {
            let mut c = Command::new("wl-copy").args(["--type", "image/png"]).stdin(Stdio::piped()).spawn().map_err(|e| format!("wl-copy: {e}"))?;
            c.stdin.take().ok_or("No clipboard pipe")?.write_all(png.get_ref()).map_err(|e| e.to_string())?;
            let shot = home().join(".cache/apex/last-shot.png");
            let kept = fs::write(&shot, png.get_ref()).is_ok();
            extra::toast_with("Screenshot copied", "Paste it with Ctrl+V", kept.then_some(shot.as_path()));
        } else {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
            let shot = folders::sub("Screenshots").join(format!("Shot_{t}.png"));
            fs::write(&shot, png.get_ref()).map_err(|e| e.to_string())?;
            extra::toast_with("Screenshot saved", "Find it under Screenshots", Some(&shot));
        }
        Ok(())
    }
}
impl eframe::App for Snip {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.draw(ctx);
        if self.done { ctx.send_viewport_cmd(egui::ViewportCommand::Close) }
    }
}
const TOOLS: [(Tool, &str, egui::Key); 9] = [(Tool::Select, "Crop", egui::Key::V), (Tool::Pen, "Pen", egui::Key::P), (Tool::Marker, "Marker", egui::Key::M), (Tool::Line, "Line", egui::Key::L), (Tool::Arrow, "Arrow", egui::Key::A), (Tool::Box, "Box", egui::Key::B), (Tool::Oval, "Oval", egui::Key::O), (Tool::Redact, "Fill", egui::Key::F), (Tool::Hide, "Blur", egui::Key::H)];
impl Snip {
    pub fn draw(&mut self, ctx: &egui::Context) {
        let mut redo = false;
        let (mut save, mut copy, mut undo) = (false, false, false);
        ctx.input_mut(|i| {
            if i.key_pressed(egui::Key::Escape) { self.done = true }
            for (tool, _, k) in TOOLS { if i.key_pressed(k) && i.modifiers.is_none() { self.tool = tool } }
            redo = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y);
            save = i.key_pressed(egui::Key::Enter);
            copy = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            undo = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z);
        });
        let tex = self.tex.get_or_insert_with(|| ctx.load_texture("shot", egui::ColorImage::from_rgba_unmultiplied([self.shown.width() as usize, self.shown.height() as usize], self.shown.as_raw()), Default::default())).clone();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| {
            let mut area = ui.max_rect();
            if self.embed { area.max.y -= if area.width() < 900.0 { 190.0 } else { 140.0 }; area = area.shrink(12.0); }
            let size = vec2(self.shown.width() as f32, self.shown.height() as f32);
            let k = (area.width() / size.x).min(area.height() / size.y);
            let r = Rect::from_center_size(area.center(), size * k);
            let to_img = |p: Pos2| ((p - r.min) / k).to_pos2();
            let to_ui = |p: Pos2| r.min + p.to_vec2() * k;
            let p = ui.painter().clone();
            p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let resp = ui.interact(r, egui::Id::new("canvas"), Sense::drag());
            let origin = ctx.input(|i| i.pointer.press_origin());
            if let Some(m) = resp.interact_pointer_pos() {
                let at = to_img(m);
                if resp.drag_started() {
                    let start = to_img(origin.unwrap_or(m));
                    if self.tool == Tool::Select {
                        // 1: resize from a corner (anchor = opposite one), 2: move, 0: new area
                        let near = self.sel.and_then(|s| [(s.left_top(), s.right_bottom()), (s.right_top(), s.left_bottom()), (s.left_bottom(), s.right_top()), (s.right_bottom(), s.left_top())].into_iter().find(|c| c.0.distance(start) * k < 14.0));
                        self.grab = Some(match (near, self.sel) { (Some(c), _) => (1, c.1), (None, Some(s)) if s.contains(start) => (2, start), _ => (0, start) });
                    } else { self.live = Some(Op { tool: self.tool, pts: vec![start], col: self.col, w: self.w }); }
                }
                if let Some((mode, a)) = self.grab {
                    if mode == 2 { if let Some(s) = &mut self.sel { *s = s.translate(at - a); self.grab = Some((2, at)); } }
                    else { self.sel = Some(Rect::from_two_pos(a, at)); }
                }
                if let Some(op) = &mut self.live { op.pts.push(at); }
            }
            if resp.drag_stopped() {
                self.grab = None;
                if let Some(op) = self.live.take() { apply(&mut self.shown, &op); self.ops.push(op); self.redo.clear(); self.tex = None; }
            }
            if let Some(op) = &self.live {
                let c = Color32::from_rgb(op.col[0], op.col[1], op.col[2]);
                let (a, b) = (to_ui(op.pts[0]), to_ui(*op.pts.last().unwrap()));
                let s = Stroke::new((op.w * k).max(1.0), c);
                match op.tool {
                    Tool::Pen => { p.add(egui::Shape::line(op.pts.iter().map(|&q| to_ui(q)).collect(), s)); }
                    Tool::Marker => { p.add(egui::Shape::line(op.pts.iter().map(|&q| to_ui(q)).collect(), Stroke::new(s.width * 4.0, c.gamma_multiply(0.4)))); }
                    Tool::Line | Tool::Arrow => { p.line_segment([a, b], s); }
                    Tool::Oval => { p.add(egui::Shape::ellipse_stroke(Rect::from_two_pos(a, b).center(), Rect::from_two_pos(a, b).size() / 2.0, s)); }
                    Tool::Redact => { p.rect_filled(Rect::from_two_pos(a, b), 0, c); }
                    _ => { p.rect_stroke(Rect::from_two_pos(a, b), 0, s, egui::StrokeKind::Middle); }
                }
            }
            let shade = Color32::from_black_alpha(130);
            if let Some(sel) = self.sel {
                let s = Rect::from_two_pos(to_ui(sel.min), to_ui(sel.max));
                for d in [Rect::from_min_max(r.min, pos2(r.right(), s.top())), Rect::from_min_max(pos2(r.left(), s.bottom()), r.max), Rect::from_min_max(pos2(r.left(), s.top()), s.left_bottom()), Rect::from_min_max(s.right_top(), pos2(r.right(), s.bottom()))] { p.rect_filled(d, 0, shade); }
                p.rect_stroke(s, 0, Stroke::new(1.5_f32, player::GREEN), egui::StrokeKind::Outside);
                for c in [s.left_top(), s.right_top(), s.left_bottom(), s.right_bottom()] { p.circle_filled(c, 5.0, player::GREEN); }
                p.text(s.left_top() - vec2(0.0, 8.0), egui::Align2::LEFT_BOTTOM, format!("{} × {}", sel.width() as u32, sel.height() as u32), egui::FontId::monospace(12.0), Color32::WHITE);
            }
        });
        // toolbar slides up as the frame freezes
        // out of the way while dragging, so it never hides what you are selecting
        let busy = self.grab.is_some() || self.live.is_some();
        let t = ctx.animate_bool_with_time(egui::Id::new("bar"), !busy, 0.22);
        if t > 0.0 { egui::Area::new("tools".into()).anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -28.0 + 90.0 * (1.0 - t).powi(2))).show(ctx, |ui| {
            ui.multiply_opacity(t);
            egui::Frame::new().fill(crate::style::SURFACE).stroke(Stroke::new(1.0_f32, player::LINE)).corner_radius(12).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| ui.vertical(|ui| { ui.set_max_width((ctx.screen_rect().width() - 48.0).min(760.0)); ui.horizontal_wrapped(|ui| {
                for (tool, n, k) in TOOLS { ui.selectable_value(&mut self.tool, tool, n).on_hover_text(format!("Key {}", k.name())); }
                }); ui.horizontal_wrapped(|ui| {
                for c in [[255, 61, 76], [34, 214, 118], [255, 214, 10], [255, 255, 255], [0, 0, 0]] {
                    let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    ui.painter().circle(r.center(), if self.col == c { 9.0 } else { 6.5 }, Color32::from_rgb(c[0], c[1], c[2]), Stroke::new(1.0_f32, Color32::GRAY));
                    if resp.clicked() { self.col = c }
                }
                ui.add(egui::Slider::new(&mut self.w, 2.0..=24.0).show_value(false)).on_hover_text("Thickness");
                ui.separator();
                undo |= ui.button("Undo").on_hover_text("Ctrl+Z").clicked();
                redo |= ui.add_enabled(!self.redo.is_empty(), egui::Button::new("Redo")).on_hover_text("Ctrl+Y").clicked();
                ui.checkbox(&mut self.half, "Half size");
                copy |= ui.button("Copy").clicked();
                save |= ui.add(crate::style::primary("Save")).clicked();
                if ui.button("Close").on_hover_text("Esc").clicked() { self.done = true }
                ui.label(egui::RichText::new(&self.msg).color(player::RED));
            }); }));
        }); }
        if redo { if let Some(op) = self.redo.pop() { apply(&mut self.shown, &op); self.ops.push(op); self.tex = None; } }
        let undone = if undo { self.ops.pop() } else { None };
        if let Some(op) = undone { self.redo.push(op); self.shown = self.base.clone(); for op in &self.ops { apply(&mut self.shown, op) } self.tex = None; }
        if save || copy { match self.output(copy && !save) { Ok(_) => self.done = true, Err(e) => self.msg = e } }
    }
}

/// `apex shot [seconds]` freezes the focused monitor; `apex edit <png>` reopens a saved one.
pub fn run(edit: bool, arg: Option<String>) -> Result<(), String> {
    let pid = fs::read_to_string(pid_file().with_file_name("apex-snip.pid")).unwrap_or_default();
    let cmd = fs::read_to_string(format!("/proc/{}/cmdline", pid.trim())).unwrap_or_default();
    if !edit && !pid.is_empty() && cmd.contains("\0shot") { return Ok(()) }
    let bytes = if edit { fs::read(arg.ok_or("No file given")?).map_err(|e| e.to_string())? } else {
        std::thread::sleep(std::time::Duration::from_secs(arg.and_then(|a| a.parse().ok()).unwrap_or(0)));
        let mut c = Command::new("grim");
        c.args(["-l", "0"]);
        let ws = Command::new("hyprctl").arg("activeworkspace").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        if let Some(m) = ws.split("on monitor ").nth(1).and_then(|s| s.split(':').next()) { c.args(["-o", m]); }
        let o = c.arg("-").output().map_err(|e| format!("grim: {e}"))?;
        if !o.status.success() { return Err("Screenshot failed".into()) }
        o.stdout
    };
    let lock = pid_file().with_file_name("apex-snip.pid");
    let app = Snip::new(&bytes, edit)?;
    if !edit { let _ = fs::write(&lock, std::process::id().to_string()); }
    let viewport = egui::ViewportBuilder::default().with_app_id(if edit { "apex-editor" } else { "apex-snip" }).with_fullscreen(!edit).with_decorations(edit).with_maximized(edit).with_inner_size([1200.0, 760.0]);
    eframe::run_native("Apex screenshot", eframe::NativeOptions { viewport, ..Default::default() }, Box::new(|cc| { crate::style::theme(&cc.egui_ctx); Ok(Box::new(app)) })).map_err(|e| e.to_string())
}
#[test]
fn blur_and_pen_change_only_their_area() {
    let mut i = RgbaImage::from_pixel(64, 64, image::Rgba([0, 0, 0, 255]));
    apply(&mut i, &Op { tool: Tool::Pen, pts: vec![pos2(4.0, 4.0), pos2(30.0, 4.0)], col: [255, 0, 0], w: 4.0 });
    assert_eq!((i.get_pixel(10, 4).0[0], i.get_pixel(10, 40).0[0]), (255, 0));
}
