//! The logo drawn as a bendable mesh, so the wings can flap. Plus faceted feather shards.
use eframe::egui::{self, epaint::Vertex, pos2, vec2, Color32, Mesh, Pos2, Shape};
use crate::player::{GREEN, RED};

pub fn draw(p: &egui::Painter, tex: egui::TextureId, at: Pos2, size: f32, left: bool, angle: f32, phase: f32, color: Color32) {
    const N: u32 = 14;
    let (s, c) = angle.sin_cos();
    let mut m = Mesh::with_texture(tex);
    for j in 0..=N { for i in 0..=N {
        let (u, v) = (i as f32 / N as f32, j as f32 / N as f32);
        // the wing (left of the body) bends most at its tip
        let wing = (0.6 - u).max(0.0) * (1.0 - v * 0.6);
        let mut o = vec2(u - 0.5, v - 0.5 + phase.sin() * wing * 0.55) * size;
        if left { o.x = -o.x }
        m.vertices.push(Vertex { pos: at + vec2(o.x * c - o.y * s, o.x * s + o.y * c), uv: pos2(u, v), color });
    } }
    for j in 0..N { for i in 0..N {
        let a = j * (N + 1) + i;
        m.add_triangle(a, a + 1, a + N + 1);
        m.add_triangle(a + 1, a + N + 2, a + N + 1);
    } }
    p.add(Shape::mesh(m));
}
pub fn wave(p: &egui::Painter, r: egui::Rect, v: &[f32], lit: impl Fn(f32) -> f32) {
    if v.is_empty() { return }
    let bars = ((r.width() / 4.0) as usize).max(1);
    for i in 0..bars {
        let k = (i as f32 + 0.5) / bars as f32;
        let level = v[((k * v.len() as f32) as usize).min(v.len() - 1)];
        let h = 2.0 + level * (r.height() - 2.0);
        let col = if level > 0.92 { RED } else { GREEN };
        p.rect_filled(egui::Rect::from_center_size(pos2(r.left() + k * r.width(), r.center().y), vec2(2.0, h)), 1, col.gamma_multiply(lit(k)));
    }
}
