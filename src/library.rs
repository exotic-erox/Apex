//! Background work for the library: thumbnails, hover preview, clip names and disk space.
use crate::*;
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path, sync::{Arc, Mutex, mpsc}, time::{Duration, Instant, SystemTime}};

pub type Thumb = (PathBuf, Option<egui::ColorImage>, f64);

fn cache_key(p: &Path) -> Option<PathBuf> {
    let m = fs::metadata(p).ok()?;
    let id = format!("{}|{}|{:?}", p.display(), m.len(), m.modified().ok()?);
    let hex: String = Sha256::digest(id.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
    Some(home().join(".cache/apex/thumbs").join(hex))
}
fn load(p: &PathBuf) -> (Option<egui::ColorImage>, f64) {
    let key = cache_key(p);
    if let Some(b) = key.as_ref().and_then(|k| fs::read(k).ok()).filter(|b| b.len() == 8 + 320 * 180 * 3) {
        let secs = f64::from_le_bytes(b[..8].try_into().unwrap_or_default());
        return (Some(egui::ColorImage::from_rgb([320, 180], &b[8..])), secs);
    }
    let Some(img) = thumb(p) else { return (None, 0.0) };
    let secs = duration(p);
    if let Some(k) = key {
        let mut b = secs.to_le_bytes().to_vec();
        b.extend(img.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]));
        if let Some(d) = k.parent() { let _ = fs::create_dir_all(d); }
        let _ = fs::write(k, b);
    }
    (Some(img), secs)
}
/// A few long-lived workers, so one unreadable file never holds up the rest.
pub fn thumbs() -> (mpsc::Sender<PathBuf>, mpsc::Receiver<Thumb>) {
    let (ask, todo) = mpsc::channel::<PathBuf>();
    let (done, got) = mpsc::channel::<Thumb>();
    let todo = Arc::new(Mutex::new(todo));
    for _ in 0..std::thread::available_parallelism().map_or(2, |n| (n.get() / 4).clamp(1, 3)) {
        let (todo, done) = (todo.clone(), done.clone());
        std::thread::spawn(move || loop {
            let next = match todo.lock() { Ok(q) => q.recv(), Err(_) => break };
            let Ok(p) = next else { break };
            let (img, secs) = load(&p);
            if done.send((p, img, secs)).is_err() { break }
        });
    }
    (ask, got)
}

/// A silent, looping mini player for the card under the pointer.
pub struct Hover { pub path: PathBuf, since: Instant, child: Option<Child>, rx: Option<mpsc::Receiver<Vec<u8>>>, pub tex: Option<egui::TextureHandle> }
impl Drop for Hover { fn drop(&mut self) { if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = c.wait(); } } }
impl Hover {
    pub fn new(path: &Path) -> Self { Hover { path: path.into(), since: Instant::now(), child: None, rx: None, tex: None } }
    pub fn tick(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_millis(80));
        if self.since.elapsed() < Duration::from_millis(350) { return }
        if self.rx.is_none() {
            let spawned = Command::new("ffmpeg").args(["-v", "quiet", "-re", "-stream_loop", "-1", "-i"]).arg(&self.path)
                .args(["-an", "-vf", "fps=12,scale=320:180:force_original_aspect_ratio=decrease,pad=320:180:(ow-iw)/2:(oh-ih)/2", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).stdout(Stdio::piped()).spawn();
            let Ok(mut c) = spawned else { return };
            let Some(mut out) = c.stdout.take() else { return };
            let (tx, rx) = mpsc::sync_channel(1);
            std::thread::spawn(move || loop { let mut f = vec![0; 320 * 180 * 3]; if out.read_exact(&mut f).is_err() || tx.send(f).is_err() { break } });
            (self.child, self.rx) = (Some(c), Some(rx));
        }
        if let Some(f) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            let img = egui::ColorImage::from_rgb([320, 180], &f);
            match &mut self.tex { Some(t) => t.set(img, Default::default()), None => self.tex = Some(ctx.load_texture("hover", img, Default::default())) }
        }
    }
}

fn local_time() -> String {
    Command::new("date").arg("+%-d %b, %-I.%M %p").env("LC_TIME", "C").output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
        .unwrap_or_else(|| SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs().to_string())
}
pub fn smart_name(game: Option<&str>, when: &str) -> String {
    let g: String = game.unwrap_or("Clip").chars().filter(|c| !c.is_control() && !"/\\:*?\"<>|%".contains(*c)).take(60).collect();
    let g = g.trim().trim_start_matches('.');
    format!("{}, {when}", if g.is_empty() { "Clip" } else { g })
}
pub fn recordings() -> Vec<PathBuf> {
    fs::read_dir(folders::sub("Clips")).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Replay_")) && p.extension().is_some_and(|x| x == "mp4")).collect()
}
/// Waits for the recorder to finish the new file, then names it, records the game and tells the user.
pub fn finish_save(before: Vec<PathBuf>, secs: u32) {
    let game = games::current().map(|g| g.name);
    let started = Instant::now();
    let mut size = 0;
    let found = loop {
        std::thread::sleep(Duration::from_millis(250));
        if let Some(p) = recordings().into_iter().find(|p| !before.contains(p)) {
            let now = fs::metadata(&p).map_or(0, |m| m.len());
            if now > 0 && now == size && duration(&p) > 0.0 { break Some(p) }
            size = now;
        }
        if started.elapsed() > Duration::from_secs(30) { break None }
    };
    let notify = extra::opt("notify", "on") == "on";
    let Some(mut path) = found else {
        if notify { extra::toast("Clip not confirmed", "No new file appeared. Check that replay is still running"); }
        return
    };
    let named = extra::free(path.with_file_name(format!("{}.mp4", smart_name(game.as_deref(), &local_time()))));
    if extra::opt("smart_names", "on") == "on" && fs::rename(&path, &named).is_ok() { path = named; }
    games::log(game.as_deref());
    if extra::opt("autocopy", "off") == "on" { let _ = extra::copy_file(&path); }
    if notify {
        let shot = home().join(".cache/apex/last-clip.jpg");
        let made = Command::new("ffmpeg").args(["-y", "-v", "quiet", "-sseof", "-3", "-i"]).arg(&path).args(["-frames:v", "1", "-vf", "scale=240:-2"]).arg(&shot).status().is_ok_and(|s| s.success());
        extra::toast_with("Clip saved", &format!("{} · last {secs} s", path.file_stem().unwrap_or_default().to_string_lossy()), made.then_some(shot.as_path()));
    }
}

/// Free space in GB on the drive holding `p`.
pub fn free_gb(p: &Path) -> Option<f64> {
    let o = Command::new("df").arg("-Pk").arg(p).output().ok()?;
    parse_df(&String::from_utf8_lossy(&o.stdout))
}
fn parse_df(s: &str) -> Option<f64> { Some(s.lines().nth(1)?.split_whitespace().nth(3)?.parse::<f64>().ok()? * 1024.0 / 1e9) }

#[test]
fn names_are_safe_and_readable() {
    assert_eq!(smart_name(Some("Roblox"), "2 Jan, 9.14 PM"), "Roblox, 2 Jan, 9.14 PM");
    assert_eq!(smart_name(Some("../a:b"), "x"), "ab, x");
    assert_eq!(smart_name(None, "x"), "Clip, x");
    assert_eq!(parse_df("h\n/dev/x 100 50 1000000 5% /\n").map(|g| (g * 1000.0).round()), Some(1024.0));
}

pub fn all_clips() -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(folders::sub("Clips")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mp4")).collect();
    v.sort_by_cached_key(|p| std::cmp::Reverse(fs::metadata(p).and_then(|m| m.modified()).ok()));
    v
}
