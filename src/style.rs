use crate::player::{GREEN, LINE};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, Stroke, TextStyle, Ui};

pub const SURFACE: Color32 = Color32::from_rgb(11, 12, 13);
pub const RAISED: Color32 = Color32::from_rgb(19, 20, 22);
pub const TEXT: Color32 = Color32::from_rgb(237, 239, 241);
pub const DIM: Color32 = Color32::from_rgb(134, 140, 148);

pub fn head(size: f32) -> FontId { FontId::new(size, FontFamily::Name("head".into())) }
pub fn medium(size: f32) -> FontId { FontId::new(size, FontFamily::Name("medium".into())) }
pub fn ease(t: f32) -> f32 { 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3) }

pub fn primary(text: &str) -> egui::Button<'_> { egui::Button::new(egui::RichText::new(text).color(Color32::BLACK)).fill(GREEN).stroke(Stroke::NONE).corner_radius(egui::CornerRadius { nw: 10, se: 10, ne: 2, sw: 2 }) }

/// Apex's shape: a rectangle with the top-left and bottom-right corners sliced off, like a facet.
pub fn facet(r: Rect, c: f32) -> Vec<egui::Pos2> {
    let c = c.min(r.width() / 2.0).min(r.height() / 2.0);
    vec![pos2(r.left() + c, r.top()), r.right_top(), pos2(r.right(), r.bottom() - c), pos2(r.right() - c, r.bottom()), r.left_bottom(), pos2(r.left(), r.top() + c)]
}
pub fn chamfer(p: &egui::Painter, r: Rect, c: f32, fill: Color32, edge: Stroke) { p.add(egui::Shape::convex_polygon(facet(r, c), fill, edge)); }
/// Covers a picture's two corners so it takes the facet shape.
pub fn clip_top(p: &egui::Painter, r: Rect, c: f32, over: Color32) {
    p.add(egui::Shape::convex_polygon(vec![r.left_top(), pos2(r.left() + c, r.top()), pos2(r.left(), r.top() + c)], over, Stroke::NONE));
}
pub fn clip_corners(p: &egui::Painter, r: Rect, c: f32, over: Color32) {
    clip_top(p, r, c, over);
    p.add(egui::Shape::convex_polygon(vec![r.right_bottom(), pos2(r.right() - c, r.bottom()), pos2(r.right(), r.bottom() - c)], over, Stroke::NONE));
}
pub fn panel<R>(ui: &mut Ui, pad: i8, add: impl FnOnce(&mut Ui) -> R) -> R {
    let slot = ui.painter().add(egui::Shape::Noop);
    let out = egui::Frame::new().inner_margin(pad).show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) });
    let r = out.response.rect;
    ui.painter().set(slot, egui::Shape::convex_polygon(facet(r, 14.0), SURFACE, Stroke::new(1.0_f32, LINE)));
    ui.painter().line_segment([pos2(r.left(), r.top() + 14.0), pos2(r.left() + 14.0, r.top())], Stroke::new(2.0_f32, GREEN));
    out.inner
}
pub fn title(ui: &mut Ui, name: &str, about: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(name.to_uppercase()).font(head(24.0)).color(TEXT));
    let (r, _) = ui.allocate_exact_size(vec2(46.0, 4.0), Sense::hover());
    chamfer(ui.painter(), r, 3.0, GREEN, Stroke::NONE);
    if !about.is_empty() { ui.label(egui::RichText::new(about).color(DIM)); }
    ui.add_space(12.0);
}

pub fn fitted(p: &egui::Painter, at: egui::Pos2, text: &str, font: FontId, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let g = p.layout_job(job);
    p.galley(at - vec2(0.0, g.size().y / 2.0), g, color);
}

pub fn segmented(ui: &mut Ui, id: &str, current: Option<usize>, labels: &[&str], width: Option<f32>) -> Option<usize> {
    let font = medium(13.5);
    let need: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap((*l).into(), font.clone(), TEXT).size().x + 22.0).collect();
    let natural: f32 = need.iter().sum::<f32>() + 6.0;
    let total = width.unwrap_or(natural).min(ui.available_width().max(natural.min(160.0)));
    let (r, _) = ui.allocate_exact_size(vec2(total, 30.0), Sense::hover());
    chamfer(ui.painter(), r, 9.0, SURFACE, Stroke::new(1.0_f32, LINE));
    let inner = r.shrink(3.0);
    let scale = inner.width() / (natural - 6.0);
    let mut x = inner.left();
    let cells: Vec<Rect> = need.iter().map(|w| { let c = Rect::from_min_size(pos2(x, inner.top()), vec2(w * scale, inner.height())); x += w * scale; c }).collect();
    let id = ui.make_persistent_id(id);
    if let Some(c) = current.and_then(|i| cells.get(i)) {
        let left = ui.ctx().animate_value_with_time(id.with("x"), c.left() - inner.left(), 0.18);
        let w = ui.ctx().animate_value_with_time(id.with("w"), c.width(), 0.18);
        let on = Rect::from_min_size(pos2(inner.left() + left, inner.top()), vec2(w, inner.height()));
        chamfer(ui.painter(), on, 7.0, Color32::from_rgb(32, 34, 37), Stroke::NONE);
        ui.painter().hline(on.left() + 7.0..=on.right() - 2.0, on.bottom() - 1.0, Stroke::new(2.0_f32, GREEN));
    }
    let mut picked = None;
    for (i, (c, l)) in cells.iter().zip(labels).enumerate() {
        let resp = ui.interact(*c, id.with(i), Sense::click());
        let lit = current == Some(i) || resp.hovered() || resp.has_focus();
        ui.painter().text(c.center(), Align2::CENTER_CENTER, l, font.clone(), if lit { TEXT } else { DIM });
        if resp.clicked() { picked = Some(i) }
    }
    picked
}

pub fn spinner(p: &egui::Painter, c: egui::Pos2, t: f32) {
    p.circle_stroke(c, 10.0, Stroke::new(2.0_f32, LINE));
    let arc = (0..=16).map(|i| { let a = t * 5.0 + i as f32 * 0.1; c + vec2(a.cos(), a.sin()) * 10.0 }).collect();
    p.add(egui::Shape::line(arc, Stroke::new(2.0_f32, GREEN)));
    p.ctx().request_repaint();
}

pub fn theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    macro_rules! font { ($name:literal, $file:literal) => { fonts.font_data.insert($name.into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!($file)))); } }
    font!("ui", "../fonts/Barlow-Regular.ttf");
    font!("medium", "../fonts/Barlow-Medium.ttf");
    font!("head", "../fonts/ChakraPetch-SemiBold.ttf");
    font!("mono", "../fonts/GeistMono-Regular.ttf");
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "ui".into());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    for name in ["medium", "head"] {
        let mut chain = vec![name.to_string()];
        chain.extend(fonts.families[&FontFamily::Proportional].clone());
        fonts.families.insert(FontFamily::Name(name.into()), chain);
    }
    ctx.set_fonts(fonts);
    let mut v = egui::Visuals::dark();
    (v.panel_fill, v.window_fill, v.extreme_bg_color, v.faint_bg_color) = (Color32::BLACK, SURFACE, SURFACE, RAISED);
    v.selection.bg_fill = Color32::from_rgb(14, 48, 32);
    v.selection.stroke = Stroke::new(1.0_f32, GREEN);
    v.slider_trailing_fill = true;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    let w = &mut v.widgets;
    for (state, fill, edge, fg) in [(&mut w.noninteractive, SURFACE, LINE, Color32::from_rgb(208, 212, 217)), (&mut w.inactive, RAISED, Color32::from_rgb(46, 49, 54), TEXT), (&mut w.hovered, Color32::from_rgb(28, 30, 33), Color32::from_rgb(58, 62, 68), Color32::WHITE), (&mut w.active, Color32::from_rgb(38, 41, 45), GREEN, Color32::WHITE), (&mut w.open, RAISED, LINE, TEXT)] {
        (state.bg_fill, state.weak_bg_fill, state.expansion) = (fill, fill, 0.0);
        (state.bg_stroke, state.fg_stroke) = (Stroke::new(1.0_f32, edge), Stroke::new(1.0_f32, fg));
        state.corner_radius = egui::CornerRadius { nw: 7, se: 7, ne: 2, sw: 2 };
    }
    (v.window_corner_radius, v.menu_corner_radius) = (6.into(), 5.into());
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.text_styles = [(TextStyle::Heading, head(20.0)), (TextStyle::Body, FontId::proportional(14.5)), (TextStyle::Button, medium(14.0)), (TextStyle::Small, FontId::proportional(12.5)), (TextStyle::Monospace, FontId::monospace(12.0))].into();
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        s.animation_time = 0.16;
    });
}

pub fn slider(ui: &mut Ui, label: &str, hint: &str, slider: egui::Slider) -> egui::Response {
    ui.label(label);
    if !hint.is_empty() { ui.label(egui::RichText::new(hint).small().color(DIM)); }
    let r = ui.scope(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 76.0).max(80.0);
        ui.spacing_mut().interact_size.y = 20.0;
        ui.add(slider)
    }).inner;
    ui.add_space(10.0);
    r
}
