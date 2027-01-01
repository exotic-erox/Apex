//! In-app updates: one small file in the repo says which release each channel gets.
use crate::{*, extra::*, style::*};
use crate::ui::{card, row, switch};
use eframe::egui::{self, RichText, Ui};
use sha2::{Digest, Sha256};
use std::time::{Instant, SystemTime};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MANIFEST: &str = "https://raw.githubusercontent.com/exotic-erox/apex/main/update.json";

type Ver = (u32, u32, u32, u32);
/// "1.2.3" or "1.2.3-beta.4"; a release sorts above its betas. Anything else is refused,
/// because the text ends up in a git tag passed to the update script.
fn ver(s: &str) -> Option<Ver> {
    let (core, pre) = match s.split_once("-beta.") { Some((c, p)) => (c, p.parse().ok()?), None => (s, u32::MAX) };
    let mut n = core.split('.').map(|p| p.parse::<u32>().ok());
    let v = (n.next()??, n.next()??, n.next()??, pre);
    n.next().is_none().then_some(v)
}

#[derive(Clone)]
pub struct Offer { pub version: String, notes: String, required: bool }

/// The release this machine should be offered on a channel, whether newer or older than `VERSION`.
fn pick(json: &str, beta: bool, machine: &str) -> Result<Option<Offer>, String> {
    let m: serde_json::Value = serde_json::from_str(json).map_err(|_| "The update list is broken")?;
    let get = |k: &str| m[k].as_str().and_then(|s| Some((ver(s)?, s, k.to_string())));
    let Some((v, version, key)) = [get("stable"), beta.then(|| get("beta")).flatten()].into_iter().flatten().max_by_key(|x| x.0) else { return Ok(None) };
    let required = m["required_below"].as_str().and_then(ver).is_some_and(|min| ver(VERSION).is_some_and(|c| c < min && v >= min));
    // hashed with the version, so the same people are not first every time
    let h = Sha256::digest(format!("{machine}{version}"));
    let bucket = u64::from_le_bytes(h[..8].try_into().unwrap()) % 100;
    if !required && bucket >= m["rollout_percent"].as_u64().unwrap_or(100) { return Ok(None) }
    Ok(Some(Offer { version: version.into(), notes: m[format!("{key}_notes")].as_str().unwrap_or("").into(), required }))
}

#[derive(Default)]
pub struct State { rx: Option<mpsc::Receiver<Result<Option<Offer>, String>>>, checked: Option<Instant>, looked: Option<Instant>, offer: Option<Offer>, installing: Option<SystemTime>, ready: bool, note: String }

fn beta() -> bool { opt("channel", "stable") == "beta" }
fn binary() -> PathBuf { home().join(".cargo/bin/apex") }
fn previous() -> PathBuf { home().join(".local/share/apex/apex.previous") }
/// Only builds made by install.sh update themselves; package installs belong to pacman.
fn managed() -> bool { env::current_exe().is_ok_and(|e| e.starts_with(home().join(".cargo/bin"))) }
fn modified(p: &PathBuf) -> Option<SystemTime> { fs::metadata(p).ok()?.modified().ok() }

fn check() -> mpsc::Receiver<Result<Option<Offer>, String>> {
    let (tx, rx) = mpsc::channel();
    let beta = beta();
    std::thread::spawn(move || {
        let out = Command::new("curl").args(["-fsSL", "--proto", "=https", "--max-time", "15", MANIFEST]).output();
        let machine = fs::read_to_string("/etc/machine-id").unwrap_or_default();
        let _ = tx.send(match out {
            Ok(o) if o.status.success() => pick(&String::from_utf8_lossy(&o.stdout), beta, &machine),
            _ => Err("Could not reach GitHub".into()),
        });
    });
    rx
}

/// Copies the settings files, leaving out login tokens.
fn copy_settings(from: &str, to: &str) -> std::io::Result<()> {
    let (from, to) = (home().join(".config").join(from), home().join(".config").join(to));
    fs::create_dir_all(&to)?;
    for e in fs::read_dir(from)?.flatten() {
        if e.path().is_file() && !["account.json", "channel"].iter().any(|n| e.file_name() == *n) { fs::copy(e.path(), to.join(e.file_name()))?; }
    }
    Ok(())
}

fn install(version: &str) -> Result<(), String> {
    ver(version).ok_or("Bad version number")?;
    let dir = home().join(".cache/apex");
    let script = dir.join("update.sh");
    fs::create_dir_all(&dir).and_then(|_| fs::write(&script, include_str!("../update.sh"))).map_err(|e| e.to_string())?;
    let tag = format!("v{version}");
    env::var("TERMINAL").into_iter().chain(["kitty", "foot", "alacritty"].map(String::from))
        .any(|t| Command::new(t).args(["-e", "bash"]).arg(&script).arg(&tag).spawn().is_ok())
        .then_some(()).ok_or(format!("No terminal found. Run: bash {} {tag}", script.display()))
}

impl App {
    pub(crate) fn update_tick(&mut self) {
        if !managed() { return }
        if let Some(r) = self.up.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.up.rx = None;
            match r {
                Ok(o) => {
                    let newer = o.as_ref().is_some_and(|o| ver(&o.version) > ver(VERSION));
                    self.up.note = if newer { String::new() } else { "You are up to date".into() };
                    self.up.offer = o.filter(|o| o.version != VERSION);
                }
                Err(e) => self.up.note = e,
            }
        }
        let due = self.up.checked.map_or(true, |t| t.elapsed().as_secs() > 6 * 3600);
        if due && opt("updates", "on") == "on" { self.check_updates() }
        if let Some(since) = self.up.installing {
            if self.up.looked.map_or(true, |t| t.elapsed().as_secs() >= 3) {
                self.up.looked = Some(Instant::now());
                if modified(&binary()).is_some_and(|m| m > since) { (self.up.ready, self.up.installing) = (true, None) }
            }
        }
    }
    fn check_updates(&mut self) {
        if self.up.rx.is_none() { (self.up.rx, self.up.checked) = (Some(check()), Some(Instant::now())) }
    }
    /// Never while capturing: building would cost frames and the restart would drop the replay.
    fn begin_update(&mut self, version: &str) {
        if self.rec.is_some() { self.msg = "Stop capturing before updating".into(); return }
        let since = SystemTime::now();
        match install(version) { Ok(()) => { self.up.installing = Some(since); self.msg = "Updating in the terminal".into() } Err(e) => self.msg = e }
    }
    fn restart(&mut self, ctx: &egui::Context) {
        if self.rec.is_some() { self.msg = "Stop capturing before restarting".into(); return }
        match Command::new(binary()).spawn() { Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close), Err(e) => self.msg = e.to_string() }
    }
    /// Top bar button, shown only when there is something to do.
    pub(crate) fn update_badge(&mut self, ui: &mut Ui) {
        if self.up.ready {
            if ui.add(primary("Restart to finish")).clicked() { self.restart(ui.ctx()) }
        } else if let Some(o) = self.up.offer.clone().filter(|o| ver(&o.version) > ver(VERSION)) {
            let text = if o.required { RichText::new("Important update").color(player::RED) } else { RichText::new(format!("Update {}", o.version)).color(player::GREEN) };
            if ui.button(text).on_hover_text(&o.notes).clicked() { (self.page, self.tab, self.player, self.viewing) = (1, 6, None, None) }
        }
    }
    pub(crate) fn updates_card(&mut self, ui: &mut Ui) {
        card(ui, "Updates", |ui| {
            ui.label(RichText::new(format!("Apex {VERSION}")).color(TEXT));
            if !managed() { ui.label(RichText::new("Update Apex with your package manager.").color(DIM)); return }
            row(ui, "Channel", "Beta gets new features first and may break", |ui| {
                if let Some(i) = segmented(ui, "channel", Some(beta() as usize), &["Stable", "Beta"], None) {
                    if (i == 1) == beta() { return }
                    if i == 1 { if let Err(e) = copy_settings("apex", "apex-stable-backup") { self.msg = format!("Could not back up settings: {e}"); return } }
                    if let Err(e) = set_opt("channel", if i == 1 { "beta" } else { "stable" }) { self.msg = e }
                    (self.up.offer, self.up.rx) = (None, None);
                    self.check_updates();
                }
            });
            row(ui, "Check automatically", "Asks GitHub when Apex opens and every 6 hours", |ui| {
                let on = opt("updates", "on") == "on";
                if switch(ui, on) { if let Err(e) = set_opt("updates", if on { "off" } else { "on" }) { self.msg = e } }
            });
            if self.up.ready {
                if ui.add(primary("Restart to finish")).clicked() { self.restart(ui.ctx()) }
            } else if let Some(o) = self.up.offer.clone() {
                let older = ver(&o.version) < ver(VERSION);
                if older { ui.label(RichText::new(format!("Stable is {}. Stay here until it catches up, or go back now.", o.version)).color(DIM)); }
                else if !o.notes.is_empty() { ui.label(RichText::new(&o.notes).color(DIM)); }
                let label = if older { format!("Go back to {}", o.version) } else { format!("Update to {}", o.version) };
                if ui.add(primary(&label)).clicked() {
                    let restored = if older && home().join(".config/apex-stable-backup").is_dir() { copy_settings("apex-stable-backup", "apex") } else { Ok(()) };
                    match restored { Ok(()) => self.begin_update(&o.version), Err(e) => self.msg = format!("Could not restore settings: {e}") }
                }
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(self.up.rx.is_none(), egui::Button::new("Check now")).clicked() { self.check_updates() }
                if previous().is_file() && ui.button("Undo last update").clicked() {
                    // copy then rename: a running program can't be overwritten in place
                    let tmp = binary().with_extension("new");
                    match fs::copy(previous(), &tmp).and_then(|_| fs::rename(&tmp, binary())) { Ok(_) => self.up.ready = true, Err(e) => self.msg = e.to_string() }
                }
                ui.label(RichText::new(&self.up.note).small().color(DIM));
            });
        });
    }
}

#[test]
fn versions_order_and_reject_junk() {
    assert!(ver("0.3.0-beta.2") > ver("0.3.0-beta.1") && ver("0.3.0") > ver("0.3.0-beta.9") && ver("0.10.0") > ver("0.9.9"));
    for bad in ["", "1.2", "1.2.3.4", "v1.2.3", "1.2.3; rm -rf ~", "1.2.3-rc.1"] { assert!(ver(bad).is_none(), "{bad}"); }
}
#[test]
fn channels_and_rollout() {
    let m = r#"{"stable":"9.0.0","beta":"9.1.0-beta.1","rollout_percent":100}"#;
    let got = |j: &str, b| pick(j, b, "x").unwrap().map(|o| o.version);
    assert_eq!((got(m, false).as_deref(), got(m, true).as_deref()), (Some("9.0.0"), Some("9.1.0-beta.1")));
    assert_eq!(got(&m.replace(":100", ":0"), false), None);
    assert!(pick(r#"{"stable":"9.0.0","rollout_percent":0,"required_below":"9.0.0"}"#, false, "x").unwrap().unwrap().required);
}
