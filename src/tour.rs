//! Beginner tour: the hummingbird flies from control to control and explains it.
use crate::*;
use eframe::egui::{self, pos2, vec2, Rect, RichText, Sense, Stroke};

/// (highlighted spot or none, page, title, text, tip)
const STEPS: [(Option<usize>, u8, &str, &str, &str); 9] = [
    (None, 0, "Welcome to Apex", "Apex records your games and saves the good moments. This takes about a minute.", "Arrow keys move, Esc skips."),
    (Some(7), 0, "1. Start replay", "Apex now remembers the last few seconds while you play. Nothing is saved until you ask.", "Long recording keeps everything instead."),
    (Some(0), 0, "2. Save a clip", "Press your clip key in game, or the Clip button here. The keys are shown in this bar.", "15s to 5m sets how far back a clip goes."),
    (Some(4), 0, "Your library", "Clips are grouped by day. Click one to trim it, right-click to copy, rename or trash it.", "Ctrl+F finds a clip by name or game."),
    (Some(1), 0, "Folders", "Favorites, screenshots and trash sit here. On disk, each file type has its own folder.", "Ctrl+B folds this bar away."),
    (Some(2), 0, "The editor", "Open any clip: drag the green handles, then Export trim, make a GIF or shrink it for Discord.", "Space plays, I and O set the cut."),
    (Some(5), 1, "Recording settings", "Choose screen, length and quality. You can also start replay by itself when a game opens.", "The defaults are fine to begin with."),
    (Some(3), 0, "Status line", "Apex tells you here what just happened, and offers to install anything missing.", "Look here first if something fails."),
    (Some(6), 2, "You're ready", "Info has the 3-step start and every shortcut. Replay this tour any time.", "Press Finish to start."),
];

impl App {
    pub fn guide(&mut self, ctx: &egui::Context) {
        let Some(n) = self.tour else { return };
        let (area, page, title, text, tip) = STEPS[n];
        (self.page, self.tab) = (page, if page == 1 { 0 } else { self.tab });
        ctx.request_repaint();
        let screen = ctx.screen_rect();
        let now = ctx.input(|i| i.time);
        // when this step began
        let begun = ctx.data_mut(|d| { let v = d.get_temp_mut_or_insert_with(egui::Id::new("tour-at"), || (n, now)); if v.0 != n { *v = (n, now) } v.1 });
        let age = (now - begun) as f32;
        let target = area.map_or(Rect::from_center_size(screen.center() - vec2(0.0, 130.0), vec2(1.0, 1.0)), |a| self.spots[a].expand(2.0).intersect(screen.shrink(2.0)));
        let glide = |id: &str, v: f32| ctx.animate_value_with_time(egui::Id::new(id), v, 0.55);
        let spot = Rect::from_min_max(pos2(glide("l", target.left()), glide("t", target.top())), pos2(glide("r", target.right()), glide("b", target.bottom())));
        // card goes where the highlight is not
        let card = pos2(if target.center().x > screen.center().x + 60.0 || target.width() > screen.width() * 0.6 { screen.center().x - 190.0 } else { (target.right() + 50.0).min(screen.right() - 410.0).max(8.0) }, if target.center().y > screen.center().y { screen.top() + 160.0 } else { (screen.bottom() - 265.0).max(120.0) });
        let card = pos2(glide("cx", card.x), glide("cy", card.y));
        let perch = card + vec2(40.0, -48.0);
        let at = pos2(glide("bx", perch.x), glide("by", perch.y));
        let flying = ((perch - at).length() / 120.0).min(1.0);
        // swoop: arc while travelling, hover when there
        let at = at + vec2(0.0, -70.0 * flying * (1.0 - flying) * 4.0 + 5.0 * (now as f32 * 3.0).sin());
        egui::Area::new("tour-dim".into()).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
            let p = ui.painter();
            let dim = Color32::from_black_alpha(190);
            if area.is_none() { p.rect_filled(screen, 0, dim); return }
            for r in [Rect::from_min_max(screen.min, pos2(screen.right(), spot.top())), Rect::from_min_max(pos2(screen.left(), spot.bottom()), screen.max), Rect::from_min_max(pos2(screen.left(), spot.top()), spot.left_bottom()), Rect::from_min_max(spot.right_top(), pos2(screen.right(), spot.bottom()))] { p.rect_filled(r, 0, dim); }
            p.rect_stroke(spot.expand(3.0 + 14.0 * (1.0 - crate::style::ease(age / 0.5))), 12, Stroke::new(2.0_f32, GREEN), egui::StrokeKind::Outside);
        });
        let mut next = Some(n);
        egui::Area::new("tour-say".into()).order(egui::Order::Tooltip).fixed_pos(card).show(ctx, |ui| egui::Frame::popup(ui.style()).stroke(Stroke::new(1.0_f32, GREEN.gamma_multiply(0.5))).inner_margin(18).show(ui, |ui| {
            let width = (screen.width() - 56.0).min(344.0);
            ui.set_width(width);
            ui.label(RichText::new(title).size(21.0).color(GREEN).family(egui::FontFamily::Name("head".into())));
            // typed out letter by letter; fixed height so the buttons stay put
            ui.allocate_ui(vec2(width, 68.0), |ui| { ui.set_min_height(68.0); ui.label(text.chars().take((age * 70.0) as usize).collect::<String>()); });
            ui.label(RichText::new(format!("Tip: {tip}")).small().color(Color32::from_rgb(160, 164, 170)));
            ui.add_space(6.0);
            let (bar, _) = ui.allocate_exact_size(vec2(width, 3.0), Sense::hover());
            let w = bar.width() / STEPS.len() as f32;
            for i in 0..STEPS.len() { ui.painter().rect_filled(Rect::from_min_size(bar.min + vec2(w * i as f32, 0.0), vec2(w - 4.0, 3.0)), 2, if i <= n { GREEN } else { LINE }); }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Skip").clicked() { next = None }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(crate::style::primary(if n + 1 == STEPS.len() { "Finish" } else { "Next" })).clicked() { next = (n + 1 < STEPS.len()).then_some(n + 1) }
                    if n > 0 && ui.button("Back").clicked() { next = Some(n - 1) }
                });
            });
        }));
        let fx = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tour-fx")));
        if let Some(l) = &self.logo {
            let left = perch.x < at.x - 8.0;
            let beat = now as f32 * (14.0 + 18.0 * flying);
            let tilt = (perch.x - at.x).clamp(-200.0, 200.0) / 600.0;
            // after-images along the path
            for i in (1..5).rev() { let k = i as f32; bird::draw(&fx, l.id(), at + (at - perch) * 0.12 * k, 100.0, left, tilt, beat - k, Color32::WHITE.gamma_multiply(flying * 0.35 / k)); }
            bird::draw(&fx, l.id(), at, 100.0, left, tilt, beat, Color32::WHITE);
        }
        ctx.input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) { next = (n + 1 < STEPS.len()).then_some(n + 1) }
            if i.key_pressed(egui::Key::ArrowLeft) { next = Some(n.saturating_sub(1)) }
            if i.key_pressed(egui::Key::Escape) { next = None }
        });
        self.tour = next;
        if next.is_none() { self.page = 0; if let Err(e) = extra::set_opt("toured", "1") { self.msg = e } }
    }
}
