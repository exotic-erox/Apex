use eframe::egui::{self, Color32, RichText};
use std::{env, fs, path::PathBuf, process::{Child, Command, Stdio}, collections::HashMap, sync::mpsc};

mod player;
mod extra;
mod voice;
mod snip;
mod clipping;
mod games;
mod discord;
mod tour;
mod bird;
mod folders;
mod privacy;
mod voice_ui;
mod style;
mod icons;
mod account;
mod general;
mod update;
mod edit;
mod library;
mod panels;
use voice::listen;
use player::{Player, GREEN, LINE};
fn home() -> PathBuf { env::var_os("HOME").map(PathBuf::from).unwrap_or_default() }
fn clips_dir() -> PathBuf { fs::read_to_string(extra::dir_file()).ok().map(|s| PathBuf::from(s.trim())).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join("Videos/Apex")) }
fn conf() -> PathBuf { home().join(".config/apex/config") }
fn pid_file() -> PathBuf { env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(env::temp_dir).join("apex.pid") }

fn missing() -> bool {
    let path = env::var_os("PATH").unwrap_or_default();
    ["gpu-screen-recorder", "ffmpeg", "parec", "notify-send", "xdg-open"].iter().any(|b| !env::split_paths(&path).any(|d| d.join(b).is_file()))
        || !home().join(".local/share/apex/model").is_dir()
}
/// Opens the installer in a terminal so the user sees and approves every package.
fn setup() -> Result<(), String> {
    let dir = home().join(".cache/apex");
    let script = dir.join("setup.sh");
    fs::create_dir_all(&dir).and_then(|_| fs::write(&script, include_str!("../install.sh"))).map_err(|e| e.to_string())?;
    env::var("TERMINAL").into_iter().chain(["kitty", "foot", "alacritty"].map(String::from))
        .any(|t| Command::new(t).args(["-e", "bash"]).arg(&script).spawn().is_ok())
        .then_some(()).ok_or(format!("No terminal found. Run: bash {}", script.display()))
}
#[derive(Clone, PartialEq)]
struct Cfg { secs: u32, fps: u32, monitor: String, codec: String, desktop: String, mic: String, quality: String, size: String, split: String, trigger: String, mic_vol: u32, desk_vol: u32 }
/// One value per line; numbers are clamped so a bad file can't break the recorder.
fn parse(s: &str) -> Cfg {
    let l: Vec<&str> = s.lines().collect();
    let get = |i: usize, d: &str| l.get(i).map(|v| v.trim()).filter(|v| !v.is_empty()).unwrap_or(d).to_string();
    let n = |i, d: u32| get(i, "").parse().unwrap_or(d);
    Cfg { secs: n(0, 60).clamp(5, 1200), fps: n(1, 60).clamp(15, 240), monitor: get(2, "screen"), codec: get(3, "auto"), desktop: get(4, "default_output"), mic: get(5, "default_input"), quality: get(6, "very_high"), size: get(7, "native"), split: get(8, "off"), trigger: get(9, "phrase"), mic_vol: n(10, 100).min(150), desk_vol: n(11, 100).min(150) }
}
/// First column of gpu-screen-recorder's "name|detail" listings.
fn list(flag: &str) -> Vec<String> {
    Command::new("gpu-screen-recorder").arg(flag).output().map(|o| String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split('|').next()).map(String::from).collect()).unwrap_or_default()
}
fn thumb(p: &PathBuf) -> Option<egui::ColorImage> {
    let o = Command::new("ffmpeg").args(["-v", "quiet", "-i"]).arg(p).args(["-frames:v", "1", "-vf", "scale=320:180:force_original_aspect_ratio=decrease,pad=320:180:(ow-iw)/2:(oh-ih)/2", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output().ok()?;
    (o.stdout.len() == 320 * 180 * 3).then(|| egui::ColorImage::from_rgb([320, 180], &o.stdout))
}
fn duration(p: &PathBuf) -> f64 {
    Command::new("ffprobe").args(["-v", "quiet", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(p).output().ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or(0.0)
}
type Saving = std::thread::JoinHandle<()>;
fn save() -> Result<Saving, String> { save_last(0) }
/// gpu-screen-recorder: USR1 saves the whole buffer, SIGRTMIN+1..3 (35..37 on glibc) the last 10, 30, 60 s.
fn save_signal(secs: u32) -> &'static str { match secs { 10 => "-35", 30 => "-36", 60 => "-37", _ => "-USR1" } }
fn save_last(secs: u32) -> Result<Saving, String> {
    let pid = fs::read_to_string(pid_file()).map_err(|_| "Replay is not running")?;
    let pid: u32 = pid.trim().parse().map_err(|_| "Bad pid file")?;
    // guard against a reused pid
    let comm = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    if !comm.starts_with("gpu-screen") { return Err("Replay is not running".into()); }
    let before = library::recordings();
    let ok = Command::new("kill").args([save_signal(secs), &pid.to_string()]).status().map_err(|e| e.to_string())?.success();
    if !ok { return Err("Could not signal recorder".into()); }
    if extra::opt("sound", "on") == "on" { extra::beep() }
    let shown = if secs > 0 { secs } else { extra::opt("active_secs", "60").parse().unwrap_or(60) };
    Ok(std::thread::spawn(move || library::finish_save(before, shown)))
}

#[derive(Default)]
struct App { palette: Option<(String, usize)>, numbers: Option<panels::Numbers>, meta: HashMap<PathBuf, (u64, std::time::SystemTime)>, favs: Vec<String>, bad: std::collections::HashSet<PathBuf>, thumb_tx: Option<mpsc::Sender<PathBuf>>, pending: usize, hover: Option<library::Hover>, game_rx: Option<mpsc::Receiver<Option<games::Game>>>, low: Option<f64>, disk_at: Option<std::time::Instant>, missing: bool, missing_at: Option<std::time::Instant>, clips_saved: u32, text_new: String, text_pos: usize, signature: bool, up: update::State, picked: Vec<PathBuf>, caption: [String; 2], restarted: Option<std::time::Instant>, welcome: bool, linking: Option<mpsc::Receiver<Result<(), String>>>, profile: Option<account::Profile>, avatar: Option<egui::TextureHandle>, oldest: bool, tour: Option<usize>, spots: Vec<egui::Rect>, game: Option<games::Game>, discord: discord::Presence, editing: Option<snip::Snip>, tags: HashMap<PathBuf, String>, rec: Option<Child>, job: Option<Child>, cfg: Option<Cfg>, manual: bool, paused: bool, voice: Option<Child>, monitors: Vec<String>, devices: Vec<String>, query: String, thumbs: HashMap<PathBuf, Option<(egui::TextureHandle, f64)>>, tab: u8, filter: u8, by_size: bool, rename: String, logo: Option<egui::TextureHandle>, mini: bool, keys: Vec<String>, folder: String, cache: Vec<PathBuf>, scanned: Option<std::time::Instant>, born: Option<std::time::Instant>, capture: Option<usize>, renaming: Option<(PathBuf, String)>, phrases: String, precise: bool, mute: bool, speed: u8, aspect: u8, res: u8, fade: bool, etab: u8, wave: Vec<f32>, hit: Option<std::time::Instant>, phrase_new: String, since: Option<std::time::Instant>, paused_at: Option<std::time::Instant>, rec_file: Option<PathBuf>, marks: Vec<f64>, ripple: Option<std::time::Instant>, viewing: Option<(PathBuf, egui::TextureHandle)>, actual: bool, rx: Option<mpsc::Receiver<library::Thumb>>, player: Option<Player>, page: u8, level: f32, heard: String, mic_rx: Option<mpsc::Receiver<String>>, msg: String, confirm: bool }

impl App {
    fn start(&mut self, manual: bool) {
        let dir = folders::sub("Clips");
        let c = panels::effective(&self.cfg.clone().unwrap(), self.game.as_ref().map(|g| g.name.as_str()));
        let _ = extra::set_opt("active_secs", &c.secs.to_string());
        let audio = [c.desktop.as_str(), c.mic.as_str()].into_iter().filter(|d| *d != "off").collect::<Vec<_>>().join("|");
        let mut cmd = Command::new("gpu-screen-recorder");
        cmd.args(["-w", &c.monitor, "-k", &c.codec, "-c", "mp4", "-f", &c.fps.to_string(), "-fallback-cpu-encoding", "yes"]);
        if c.split == "on" { for d in audio.split('|').filter(|d| !d.is_empty()) { cmd.args(["-a", d]); } } else if !audio.is_empty() { cmd.args(["-a", &audio]); }
        cmd.args(["-q", &c.quality]);
        if extra::opt("cursor", "on") == "off" { cmd.args(["-cursor", "no"]); }
        if !manual && extra::opt("fresh", "off") == "on" { cmd.args(["-restart-replay-on-save", "yes"]); }
        if c.size != "native" { cmd.args(["-s", &c.size]); }
        if manual {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
            let f = dir.join(format!("Video_{t}.mp4"));
            cmd.arg("-o").arg(&f);
            self.rec_file = Some(f);
        } else { cmd.args(["-r", &c.secs.to_string(), "-o"]).arg(&dir); }
        match fs::create_dir_all(&dir).and_then(|_| cmd.spawn()) {
            Ok(ch) => {
                self.msg = if manual { "Recording".into() } else { fs::write(pid_file(), ch.id().to_string()).err().map_or("Replay started".into(), |e| e.to_string()) };
                (self.rec, self.manual, self.paused) = (Some(ch), manual, false);
                (self.since, self.paused_at) = (Some(std::time::Instant::now()), None);
                self.marks.clear();
                if manual { extra::toast("Recording started", "Press your bookmark key to mark moments") }
            }
            Err(e) => self.msg = format!("Cannot start gpu-screen-recorder: {e}"),
        }
    }
    fn toggle_voice(&mut self) {
        if let Some(mut v) = self.voice.take() { let _ = v.kill(); let _ = v.wait(); return; }
        match env::current_exe().and_then(|e| Command::new(e).arg("listen").stdout(Stdio::piped()).spawn()) {
            Ok(mut c) => {
                if let Some(out) = c.stdout.take() {
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || for l in std::io::BufRead::lines(std::io::BufReader::new(out)).map_while(Result::ok) { if tx.send(l).is_err() { break } });
                    self.mic_rx = Some(rx);
                }
                self.voice = Some(c);
            }
            Err(e) => self.msg = e.to_string(),
        }
    }
    fn stop(&mut self) {
        if let Some(mut c) = self.rec.take() {
            let _ = Command::new("kill").args(["-INT", &c.id().to_string()]).status();
            let _ = c.wait();
            let _ = fs::remove_file(pid_file());
            if self.manual && !self.marks.is_empty() { if let Some(f) = &self.rec_file { if let Err(e) = clipping::save_marks(f, &self.marks) { self.msg = e } } }
        }
    }
}
impl Drop for App { fn drop(&mut self) { self.stop(); if self.voice.is_some() { self.toggle_voice() } } }

mod ui;

fn wait(h: Saving) { let _ = h.join(); }

fn main() -> eframe::Result {
    let run = match env::args().nth(1).as_deref() { Some("version") => { println!("{}", update::VERSION); Some(Ok(())) } Some("save") => Some(save().map(wait)), Some("save10") => Some(save_last(10).map(wait)), Some("save30") => Some(save_last(30).map(wait)), Some("save60") => Some(save_last(60).map(wait)), Some("shot") => Some(snip::run(false, env::args().nth(2))), Some("edit") => Some(snip::run(true, env::args().nth(2))), Some(c @ ("record" | "replay" | "bookmark")) => Some(fs::write(extra::cmd_file(), c).map_err(|e| e.to_string())), Some("listen") => Some(listen()), Some("discord") => Some(discord::check()), _ => None };
    if let Some(r) = run {
        if let Err(e) = r { eprintln!("{e}"); std::process::exit(1) }
        return Ok(());
    }
    ui::run()
}

#[test]
fn short_clips_use_their_own_signal() { assert_eq!((save_signal(0), save_signal(10), save_signal(60)), ("-USR1", "-35", "-37")); }
#[test]
fn config_is_clamped() { let c = parse("1\n999"); assert_eq!((c.secs, c.fps, c.codec.as_str()), (5, 240, "auto")); }
