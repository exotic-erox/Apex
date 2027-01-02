//! Storage folder, global keybinds, app commands and painted decoration.
use crate::*;

pub fn dir_file() -> PathBuf { conf().with_file_name("dir") }
pub fn set_dir(d: &str) -> Result<(), String> {
    let p = PathBuf::from(d.trim());
    if !p.is_absolute() { return Err("Use a full path, like /home/you/Videos".into()); }
    fs::create_dir_all(&p).and_then(|_| fs::create_dir_all(conf().parent().unwrap())).and_then(|_| fs::write(dir_file(), d.trim())).map_err(|e| e.to_string())
}
pub fn browse() -> Option<String> {
    let o = Command::new("zenity").args(["--file-selection", "--directory"]).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
pub fn cmd_file() -> PathBuf { pid_file().with_file_name("apex.cmd") }

pub const DEFAULT_KEYS: [(&str, &str, &str); 8] = [("Save clip", "save", ", F8"), ("Start / stop recording", "record", "ALT, F7"), ("Start / stop replay", "replay", "ALT, F8"), ("Screenshot", "shot", ", F7"), ("Bookmark recording", "bookmark", "ALT, F9"), ("Clip last 10 seconds", "save10", "ALT, F10"), ("Clip last 30 seconds", "save30", "ALT, F11"), ("Clip last 60 seconds", "save60", "ALT, F12")];
pub fn keys() -> Vec<String> {
    let s = fs::read_to_string(conf().with_file_name("keys")).unwrap_or_default();
    let l: Vec<&str> = s.lines().collect();
    DEFAULT_KEYS.iter().enumerate().map(|(i, k)| l.get(i).filter(|s| split(s).is_some()).unwrap_or(&k.2).to_string()).collect()
}
/// "MODS, KEY" made only of letters, digits, spaces and underscores, so it is safe inside a command.
fn split(k: &str) -> Option<(&str, &str)> {
    let (m, key) = k.split_once(',')?;
    let ok = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_');
    (ok(m) && ok(key) && !key.trim().is_empty()).then(|| (m.trim(), key.trim()))
}
fn hyprctl(args: &[&str]) -> bool { Command::new("hyprctl").args(args).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "ok") }
pub fn unbind(k: &str) { if let Some((m, key)) = split(k) {
    let combo = m.split_whitespace().chain([key]).collect::<Vec<_>>().join(" + ");
    if !hyprctl(&["keyword", "unbind", &format!("{m}, {key}")]) { hyprctl(&["eval", &format!("hl.unbind(\"{combo}\")")]); }
} }
/// Registers runtime binds. Classic config takes `keyword`, Lua config (Eroxis) takes `eval`.
pub fn bind(list: &[String]) -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?.display().to_string();
    fs::create_dir_all(conf().parent().unwrap()).and_then(|_| fs::write(conf().with_file_name("keys"), list.join("\n"))).map_err(|e| e.to_string())?;
    for (k, d) in list.iter().zip(DEFAULT_KEYS) {
        let (mods, key) = split(k).ok_or(format!("Write {} as MODS, KEY", d.0))?;
        let run = format!("{exe} {}", d.1);
        let combo = mods.split_whitespace().chain([key]).collect::<Vec<_>>().join(" + ");
        let _ = hyprctl(&["keyword", "unbind", &format!("{mods}, {key}")]);
        if !hyprctl(&["keyword", "bind", &format!("{mods}, {key}, exec, {run}")])
            && !hyprctl(&["eval", &format!("hl.unbind(\"{combo}\") hl.bind(\"{combo}\", hl.dsp.exec_cmd(\"{run}\"))")]) {
            return Err(format!("Hyprland refused the {} bind", d.0));
        }
    }
    Ok(())
}


#[test]
fn binds_are_validated() { assert_eq!(split("ALT, F7"), Some(("ALT", "F7"))); assert!(split(", F8\") os.execute(\"x").is_none()); }

/// One small file per extra setting, cached briefly because the UI asks every frame.
static CACHE: std::sync::LazyLock<std::sync::Mutex<HashMap<PathBuf, (std::time::Instant, Option<String>)>>> = std::sync::LazyLock::new(Default::default);
pub fn opt(name: &str, default: &str) -> String {
    let path = conf().with_file_name(name);
    let read = || fs::read_to_string(&path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let found = match CACHE.lock() {
        Ok(mut c) => match c.get(&path).filter(|e| e.0.elapsed().as_millis() < 700) {
            Some(e) => e.1.clone(),
            None => { let v = read(); c.insert(path.clone(), (std::time::Instant::now(), v.clone())); v }
        },
        Err(_) => read(),
    };
    found.unwrap_or_else(|| default.into())
}
pub fn set_opt(name: &str, v: &str) -> Result<(), String> {
    let path = conf().with_file_name(name);
    if let Ok(mut c) = CACHE.lock() { c.remove(&path); }
    fs::create_dir_all(conf().parent().unwrap()).and_then(|_| fs::write(path, v)).map_err(|e| e.to_string())
}
pub fn rename(from: &std::path::Path, name: &str) -> Result<(), String> {
    let ext = from.extension().unwrap_or_default().to_string_lossy();
    let to = from.with_file_name(format!("{name}.{ext}"));
    if name.trim().is_empty() || name.contains('/') || to.exists() { return Err("Choose a new, unused name".into()); }
    fs::rename(from, &to).map_err(|e| e.to_string())?;
    let _ = fs::rename(folders::note(from), folders::note(&to));
    Ok(())
}

/// Apex's own popup (needs Quickshell for a real overlay); the system notifier is only a fallback.
pub fn toast(title: &str, text: &str) { toast_with(title, text, None) }
pub fn toast_with(title: &str, text: &str, picture: Option<&std::path::Path>) {
    let dir = home().join(".cache/apex");
    let (qml, logo) = (dir.join("toast.qml"), dir.join("logo.png"));
    let ready = fs::create_dir_all(&dir).and_then(|_| fs::write(&qml, include_str!("../toast.qml"))).and_then(|_| fs::write(&logo, include_bytes!("../apex.png")));
    let shown = ready.is_ok() && Command::new("qs").arg("-p").arg(&qml).env("APEX_TITLE", title).env("APEX_TEXT", text).env("APEX_LOGO", &logo).env("APEX_THUMB", picture.map(uri).unwrap_or_default()).spawn().is_ok();
    if !shown { let _ = Command::new("notify-send").args(["-a", "Apex", "-i"]).arg(picture.unwrap_or(&logo)).args([title, text]).spawn(); }
}

/// The English speech model has no Hindi words, so match Hinglish by how it sounds.
pub fn soundalike(phrase: &str) -> String {
    phrase.to_lowercase().split_whitespace().map(|w| match w {
        "kaat" | "kat" => "cart", "de" | "dey" => "day", "do" => "do", "ise" | "isse" => "is a", "ye" | "yeh" => "yeah",
        "krde" | "karde" => "car day", "krdo" | "kardo" => "car though", "karo" | "kro" => "car oh", "lo" => "low", "le" => "lay",
        "bhai" => "buy", "abhi" => "a bee", "yaar" => "yard", "nikal" => "nickel", "rakh" => "ruck", w => w,
    }).collect::<Vec<_>>().join(" ")
}
#[test]
fn hinglish_maps_to_english_sounds() { assert_eq!(soundalike("Apex clip kaat de"), "apex clip cart day"); }

pub fn uri(p: &std::path::Path) -> String {
    let s: String = p.to_string_lossy().bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("file://{s}")
}
/// Puts the file itself on the clipboard, so Ctrl+V in Discord uploads it.
pub fn copy_file(p: &std::path::Path) -> Result<(), String> {
    Command::new("wl-copy").args(["--type", "text/uri-list", &uri(p)]).spawn().map(|_| ()).map_err(|e| format!("wl-copy failed: {e}"))
}
/// Two-pass is slower for little gain here; one capped pass with headroom stays under 10 MB.
pub fn shrink(p: &std::path::Path, secs: f64) -> Result<std::process::Child, String> {
    let video = ((9.2 * 8000.0 / secs.max(1.0)) as u32).saturating_sub(96);
    if video < 150 { return Err("Too long for 10 MB, trim it first".into()); }
    let rate = format!("{video}k");
    let out = free(p.with_file_name(format!("{}_10mb.mp4", p.file_stem().unwrap_or_default().to_string_lossy())));
    Command::new("ffmpeg").args(["-n", "-v", "error", "-i"]).arg(p).args(["-vf", "scale=-2:'min(720,ih)'", "-c:v", "libx264", "-preset", "veryfast", "-b:v", &rate, "-maxrate", &rate, "-bufsize", &rate, "-c:a", "aac", "-b:a", "96k"]).arg(out).stderr(errors_to_log()).spawn().map_err(|e| e.to_string())
}
pub fn beep() { let _ = Command::new("ffplay").args(["-nodisp", "-autoexit", "-v", "quiet", "-f", "lavfi", "-i", "sine=frequency=1320:duration=0.12", "-af", "volume=0.6"]).spawn(); }
#[test]
fn uri_escapes_spaces() { assert_eq!(uri(std::path::Path::new("/a b/c#.mp4")), "file:///a%20b/c%23.mp4"); }

#[test]
fn bad_saved_bind_is_rejected() { assert!(split("").is_none() && split("F8").is_none() && split(DEFAULT_KEYS[0].2).is_some()); }

fn favs_file() -> PathBuf { conf().with_file_name("favs") }
pub fn favs() -> Vec<String> { fs::read_to_string(favs_file()).unwrap_or_default().lines().map(String::from).collect() }
pub fn toggle_fav(name: &str) -> Result<(), String> {
    let mut f = favs();
    if f.iter().any(|x| x == name) { f.retain(|x| x != name) } else { f.push(name.into()) }
    fs::create_dir_all(conf().parent().unwrap()).and_then(|_| fs::write(favs_file(), f.join("\n"))).map_err(|e| e.to_string())
}

/// The same path, or `name_2`, `name_3`... if taken: ffmpeg's -n refuses to write over an earlier export.
pub fn free(p: PathBuf) -> PathBuf {
    if !p.exists() { return p }
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.extension().unwrap_or_default().to_string_lossy().into_owned());
    (2..).map(|n| p.with_file_name(format!("{stem}_{n}.{ext}"))).find(|q| !q.exists()).unwrap_or(p)
}
fn export_log() -> PathBuf { home().join(".cache/apex/export.log") }
/// A file rather than a pipe, so a chatty ffmpeg can never stall waiting to be read.
pub fn errors_to_log() -> std::process::Stdio {
    let _ = fs::create_dir_all(home().join(".cache/apex"));
    fs::File::create(export_log()).map_or_else(|_| std::process::Stdio::inherit(), Into::into)
}
pub fn export_error() -> String { fs::read_to_string(export_log()).unwrap_or_default().lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("ffmpeg gave no reason").trim().to_string() }
#[test]
fn second_export_gets_a_new_name() {
    let p = env::temp_dir().join(format!("apex-free-{}.gif", std::process::id()));
    fs::write(&p, "").unwrap();
    assert!(free(p.clone()).to_string_lossy().ends_with("_2.gif"));
    fs::remove_file(p).unwrap();
}
