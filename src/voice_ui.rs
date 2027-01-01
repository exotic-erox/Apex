//! Voice page: live waveform, trigger mode, sensitivity and phrase chips.
use crate::*;
use eframe::egui::{self, vec2, Sense, Stroke, Ui};
use player::{GREEN, LINE};

impl App {
    pub fn scope(&mut self, ui: &mut Ui) {
        let on = self.voice.is_some();
        let flash = self.hit.map_or(0.0, |h| (1.0 - h.elapsed().as_secs_f32() / 1.2).max(0.0));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 12, crate::style::SURFACE);
        p.rect_stroke(r, 12, Stroke::new(1.0 + flash, LINE.lerp_to_gamma(GREEN, flash)), egui::StrokeKind::Inside);
        let n = 64;
        let shape: Vec<f32> = (0..n).map(|i| {
            let v = if on { self.wave.get((self.wave.len() + i).wrapping_sub(n)).copied().unwrap_or(0.0).sqrt().min(1.0) } else { 0.0 };
            ui.ctx().animate_value_with_time(egui::Id::new(("bar", i)), v, 0.08)
        }).collect();
        bird::wave(&p, r.shrink2(vec2(14.0, 0.0)).with_min_y(r.top() + 36.0).with_max_y(r.bottom() - 12.0), &shape, |k| if on { 0.35 + 0.65 * k } else { 0.25 });
        let status = if !on { "Off" } else if flash > 0.0 { "Trigger heard" } else { "Listening" };
        p.text(r.left_top() + vec2(14.0, 12.0), egui::Align2::LEFT_TOP, status, crate::style::medium(13.0), if on { GREEN } else { crate::style::DIM });
        if on { ui.ctx().request_repaint_after(std::time::Duration::from_millis(33)); }
    }
    /// Phrases as removable chips plus an add box.
    pub fn chips(&mut self, ui: &mut Ui) {
        let mut list: Vec<String> = self.phrases.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let before = list.clone();
        ui.horizontal_wrapped(|ui| list.retain(|p| !ui.button(format!("{p}   ×")).on_hover_text("Remove").clicked() || before.len() == 1));
        let r = ui.add(egui::TextEdit::singleline(&mut self.phrase_new).hint_text("Add a phrase, press Enter").desired_width(260.0));
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.phrase_new.trim().is_empty() { list.push(std::mem::take(&mut self.phrase_new).replace(',', " ")) }
        if list.iter().any(|p| p.split_whitespace().count() < 3) { ui.label(egui::RichText::new("Short phrases clip by accident. Use three words or more.").small().color(player::RED)); }
        if list != before {
            self.phrases = list.join(", ");
            if let Err(e) = extra::set_opt("phrases", &self.phrases) { self.msg = e }
            if self.voice.is_some() { self.toggle_voice(); self.toggle_voice(); }
        }
    }
}
