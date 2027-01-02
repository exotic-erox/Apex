//! Command palette, stats page, voice history and per-game profiles.
use crate::*;
use crate::style::*;
use crate::ui::{card, row, switch};
use crate::player::{GREEN, LINE};
use eframe::egui::{self, vec2, Align2, Rect, RichText, Sense, Ui};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, PartialEq, Debug)]
pub struct Profile { pub secs: u32, pub fps: u32, pub quality: String, pub mic: bool }
fn key(game: &str) -> String { format!("profile-{}", game.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect::<String>()) }
fn read(s: &str) -> Option<Profile> {
    let mut f = s.split_whitespace();
    Some(Profile { secs: f.next()?.parse::<u32>().ok()?.clamp(5, 1200), fps: f.next()?.parse::<u32>().ok()?.clamp(15, 240), quality: f.next()?.to_string(), mic: f.next()? == "on" })
}
pub fn profile(game: &str) -> Option<Profile> { read(&extra::opt(&key(game), "")) }
fn store(game: &str, p: Option<&Profile>) -> Result<(), String> {
    extra::set_opt(&key(game), &p.map_or(String::new(), |p| format!("{} {} {} {}", p.secs, p.fps, p.quality, if p.mic { "on" } else { "off" })))
}
/// The settings capture should use while this game is open.
pub fn effective(base: &Cfg, game: Option<&str>) -> Cfg {
    let mut c = base.clone();
    if let Some(p) = game.and_then(profile) {
        (c.secs, c.fps, c.quality) = (p.secs, p.fps, p.quality);
        if !p.mic { c.mic = "off".into() }
    }
    c
}

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }
fn voice_log() -> PathBuf { conf().with_file_name("voice.log") }
pub fn log_voice(sure: Option<f32>, heard: &str, result: &str) {
    let mut lines: Vec<String> = fs::read_to_string(voice_log()).unwrap_or_default().lines().map(String::from).collect();
    lines.push(format!("{}\t{}\t{}\t{result}", now(), sure.map_or("-".into(), |s| format!("{:.0}%", s * 100.0)), heard.replace(['\t', '\n'], " ")));
    let skip = lines.len().saturating_sub(100);
    let _ = fs::create_dir_all(conf().parent().unwrap()).and_then(|_| fs::write(voice_log(), lines[skip..].join("\n")));
}
fn ago(t: u64) -> String {
    let s = now().saturating_sub(t);
    match s { 0..60 => "just now".into(), 60..3600 => format!("{} min ago", s / 60), 3600..86400 => format!("{} h ago", s / 3600), _ => format!("{} d ago", s / 86400) }
}

fn meter(ui: &mut Ui, name: &str, value: &str, frac: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let p = ui.painter();
    p.text(r.left_top(), Align2::LEFT_TOP, name, medium(13.0), TEXT);
    p.text(r.right_top(), Align2::RIGHT_TOP, value, medium(12.0), DIM);
    let track = Rect::from_min_size(r.left_bottom() - vec2(0.0, 7.0), vec2(r.width(), 5.0));
    chamfer(p, track, 2.5, LINE, Default::default());
    if frac > 0.0 { chamfer(p, Rect::from_min_size(track.min, vec2((track.width() * frac).max(6.0), 5.0)), 2.5, GREEN, Default::default()); }
    ui.add_space(6.0);
}

pub struct Numbers { at: std::time::Instant, clips: usize, shots: usize, bytes: u64, week: usize, games: Vec<(String, usize)>, days: [usize; 14] }
fn gather() -> Numbers {
    let files = |d: &str| fs::read_dir(clips_dir().join(d)).into_iter().flatten().flatten().filter_map(|e| Some((e.path(), e.metadata().ok()?))).filter(|x| x.1.is_file()).collect::<Vec<_>>();
    let clips = files("Clips");
    let tags = games::tags(&clips.iter().map(|c| c.0.clone()).collect::<Vec<_>>());
    let mut by: HashMap<String, usize> = HashMap::new();
    let mut days = [0usize; 14];
    for (p, m) in &clips {
        *by.entry(tags.get(p).cloned().unwrap_or("Other".into())).or_default() += 1;
        let age = m.modified().ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs() / 86_400) as usize;
        if age < 14 { days[13 - age] += 1 }
    }
    let mut games: Vec<_> = by.into_iter().collect();
    games.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    games.truncate(8);
    let shots = files("Screenshots");
    let bytes = clips.iter().chain(&shots).chain(&files("GIFs")).chain(&files(".trash")).map(|c| c.1.len()).sum();
    Numbers { at: std::time::Instant::now(), clips: clips.len(), shots: shots.len(), bytes, week: days[7..].iter().sum(), games, days }
}

impl App {
    pub(crate) fn stats(&mut self, ui: &mut Ui) {
        if self.numbers.as_ref().is_none_or(|n| n.at.elapsed().as_secs() >= 10) { self.numbers = Some(gather()); }
        let Some(n) = &self.numbers else { return };
        title(ui, "Stats", "Your clips at a glance");
        ui.columns(4, |cols| for (ui, (label, value)) in cols.iter_mut().zip([("Clips", n.clips.to_string()), ("This week", n.week.to_string()), ("Screenshots", n.shots.to_string()), ("Storage", if n.bytes < 1_000_000_000 { format!("{:.0} MB", n.bytes as f64 / 1e6) } else { format!("{:.1} GB", n.bytes as f64 / 1e9) })]) {
            panel(ui, 12, |ui| { ui.label(RichText::new(value).font(head(22.0)).color(GREEN)); ui.label(RichText::new(label).small().color(DIM)); });
        });
        ui.add_space(10.0);
        card(ui, "Last 14 days", |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 110.0), Sense::hover());
            let (top, w) = (*n.days.iter().max().unwrap_or(&1).max(&1) as f32, r.width() / 14.0);
            for (i, d) in n.days.iter().enumerate() {
                let h = (*d as f32 / top * 90.0).max(3.0);
                let bar = Rect::from_min_max(egui::pos2(r.left() + i as f32 * w + 3.0, r.bottom() - h), egui::pos2(r.left() + (i + 1) as f32 * w - 3.0, r.bottom()));
                chamfer(ui.painter(), bar, 5.0, if *d == 0 { LINE } else { GREEN }, Default::default());
                if *d > 0 { ui.painter().text(bar.center_top() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, d, medium(11.0), DIM); }
            }
        });
        card(ui, "Games", |ui| {
            let top = n.games.first().map_or(1, |g| g.1).max(1) as f32;
            for (game, count) in &n.games { meter(ui, game, &format!("{count} clips"), *count as f32 / top); }
            if n.games.is_empty() { ui.label(RichText::new("Save a clip and it shows up here").color(DIM)); }
        });
    }
    pub(crate) fn voice_history(&mut self, ui: &mut Ui) {
        card(ui, "Voice history", |ui| {
            let log = fs::read_to_string(voice_log()).unwrap_or_default();
            if log.is_empty() { ui.label(RichText::new("Nothing heard yet").color(DIM)); return }
            for l in log.lines().rev().take(12) {
                let mut f = l.split('\t');
                let (Some(at), Some(sure), Some(heard), Some(result)) = (f.next().and_then(|t| t.parse().ok()), f.next(), f.next(), f.next()) else { continue };
                let clipped = result == "Clipped";
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(sure).font(head(13.0)).color(if clipped { GREEN } else { DIM }));
                    ui.label(if heard.is_empty() { "(clap)".to_string() } else { format!("“{heard}”") });
                    ui.label(RichText::new(format!("{result} · {}", ago(at))).small().color(DIM));
                });
            }
            if ui.button("Clear history").clicked() { let _ = fs::remove_file(voice_log()); }
        });
    }
    pub(crate) fn profiles_card(&mut self, ui: &mut Ui) {
        card(ui, "Game profiles", |ui| {
            let mut names: Vec<String> = fs::read_to_string(conf().with_file_name("games")).unwrap_or_default().lines().filter_map(|l| l.split_once(' ').map(|x| x.1.to_string())).collect();
            names.extend(self.game.as_ref().map(|g| g.name.clone()));
            names.sort(); names.dedup();
            ui.label(RichText::new("Own length, frame rate, quality and mic for each game. Used while that game is open.").small().color(DIM));
            if names.is_empty() { ui.label("Games show up here once Apex has seen them."); }
            for name in names {
                let mut p = profile(&name);
                let before = p.clone();
                row(ui, &name, if p.is_some() { "Custom" } else { "Uses your normal settings" }, |ui| if switch(ui, p.is_some()) {
                    p = if p.is_some() { None } else { self.cfg.as_ref().map(|c| Profile { secs: c.secs, fps: c.fps, quality: c.quality.clone(), mic: c.mic != "off" }) };
                });
                if let Some(p) = &mut p {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::DragValue::new(&mut p.secs).range(5..=1200).suffix(" s replay"));
                        ui.add(egui::DragValue::new(&mut p.fps).range(15..=240).suffix(" fps"));
                        egui::ComboBox::from_id_salt(("pq", &name)).selected_text(&p.quality).show_ui(ui, |ui| for q in ["medium", "high", "very_high", "ultra"] { ui.selectable_value(&mut p.quality, q.into(), q); });
                        ui.checkbox(&mut p.mic, "Mic");
                    });
                    ui.add_space(8.0);
                }
                if p != before { if let Err(e) = store(&name, p.as_ref()) { self.msg = e } }
            }
        });
    }
    pub(crate) fn palette(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K)) { self.palette = if self.palette.is_some() { None } else { Some((String::new(), 0)) }; }
        let Some((mut text, mut at)) = self.palette.take() else { return };
        const PAGES: [(&str, u8, u8); 13] = [("All clips", 0, 0), ("Favorites", 0, 1), ("Screenshots", 0, 3), ("Trash", 0, 2), ("Recording settings", 1, 0), ("Audio settings", 1, 1), ("Voice clipping", 1, 2), ("Storage", 1, 3), ("Keybinds", 1, 4), ("Privacy", 1, 5), ("General", 1, 6), ("Stats", 3, 0), ("Info", 2, 0)];
        let mut all: Vec<(String, Act)> = vec![
            (if self.rec.is_some() { "Stop capture" } else { "Start replay" }.into(), Act::Replay), ("Save clip".into(), Act::Clip), ("Long recording".into(), Act::Record),
            ("Take screenshot".into(), Act::Shot), (if self.voice.is_some() { "Stop listening" } else { "Start voice trigger" }.into(), Act::Voice), ("Open clips folder".into(), Act::Folder),
        ];
        all.extend(PAGES.iter().map(|p| (format!("Go to {}", p.0), Act::Page(p.1, p.2))));
        let q = text.to_lowercase();
        if !q.is_empty() { all.extend(library::all_clips().into_iter().map(|p| (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), Act::Open(p)))); }
        all.retain(|a| q.split_whitespace().all(|w| a.0.to_lowercase().contains(w)));
        all.truncate(9);
        let (up, down, enter, esc) = ctx.input_mut(|i| { let mut k = |key| i.consume_key(egui::Modifiers::NONE, key); (k(egui::Key::ArrowUp), k(egui::Key::ArrowDown), k(egui::Key::Enter), k(egui::Key::Escape)) });
        if up { at = at.saturating_sub(1) }
        if down { at += 1 }
        at = at.min(all.len().saturating_sub(1));
        let mut run = None;
        egui::Window::new("palette").title_bar(false).resizable(false).collapsible(false).anchor(Align2::CENTER_TOP, vec2(0.0, 90.0)).fixed_size(vec2(440.0, 0.0)).show(ctx, |ui| {
            ui.set_width(440.0);
            let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text("Type a command or clip name").desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 8)));
            r.request_focus();
            if r.changed() { at = 0 }
            for (i, (label, _)) in all.iter().enumerate() {
                if ui.add_sized([ui.available_width(), 28.0], egui::SelectableLabel::new(i == at, label.as_str())).clicked() { run = Some(i) }
            }
            if all.is_empty() { ui.label(RichText::new("No match").color(DIM)); }
        });
        if enter && !all.is_empty() { run = Some(at) }
        if let Some((_, act)) = run.and_then(|i| all.into_iter().nth(i)) { self.run_act(act) } else if !esc { self.palette = Some((text, at)) }
    }
    fn run_act(&mut self, act: Act) {
        match act {
            Act::Replay => if self.rec.is_some() { self.stop() } else { self.start(false) },
            Act::Record => if self.rec.is_none() { self.start(true) } else { self.msg = "Stop the current capture first".into() },
            Act::Clip => self.msg = save().map_or_else(|e| e, |_| "Saving clip…".into()),
            Act::Shot => ui::spawn_self(&["shot", "3"], &mut self.msg),
            Act::Voice => self.toggle_voice(),
            Act::Folder => if let Err(e) = Command::new("xdg-open").arg(clips_dir()).spawn() { self.msg = e.to_string() },
            Act::Page(page, id) => { (self.page, self.player, self.viewing, self.scanned) = (page, None, None, None); if page == 0 { self.filter = id } else if page == 1 { self.tab = id } }
            Act::Open(p) => { (self.page, self.filter, self.viewing) = (0, 0, None); self.open(&p) }
        }
    }
}
enum Act { Replay, Record, Clip, Shot, Voice, Folder, Page(u8, u8), Open(PathBuf) }

#[test]
fn profiles_are_read_safely() {
    assert_eq!(read("30 120 high off"), Some(Profile { secs: 30, fps: 120, quality: "high".into(), mic: false }));
    assert_eq!((read(""), read("x y z on")), (None, None));
    assert_eq!(key("Counter-Strike 2"), "profile-counter-strike-2");
}
