//! Finds the running game (Steam/Proton, Sober, Minecraft...) and remembers it per clip.
use crate::*;
use std::{io::Write, time::{SystemTime, UNIX_EPOCH}};

#[derive(Clone, PartialEq)]
pub struct Game { pub name: String, pub logo: String }

fn file() -> PathBuf { conf().with_file_name("games") }
fn secs(t: SystemTime) -> u64 { t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }
fn site(domain: &str) -> String { format!("https://www.google.com/s2/favicons?domain={domain}&sz=256") }
fn steam_name(id: u32) -> Option<String> {
    [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"].iter()
        .find_map(|d| fs::read_to_string(home().join(d).join(format!("steamapps/appmanifest_{id}.acf"))).ok())?
        .lines().find_map(|l| l.trim().strip_prefix("\"name\"").map(|n| n.trim().replace(['"', '\\'], "")))
}
/// Window class to game. shortcut: non-Steam games need a row here.
fn known(class: &str) -> Option<Game> {
    let c = class.to_lowercase();
    let steam = |id: u32, name: String| Some(Game { name, logo: format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg") });
    if let Some(id) = c.strip_prefix("steam_app_").and_then(|i| i.parse().ok()).filter(|i| *i > 0) { return steam(id, steam_name(id).unwrap_or("Steam game".into())) }
    if c == "cs2" { return steam(730, "Counter-Strike 2".into()) }
    if c == "dota2" { return steam(570, "Dota 2".into()) }
    [("sober", "Roblox", "roblox.com"), ("minecraft", "Minecraft", "minecraft.net"), ("osu!", "osu!", "osu.ppy.sh"), ("factorio", "Factorio", "factorio.com"), ("supertuxkart", "SuperTuxKart", "supertuxkart.net")]
        .iter().find(|k| c.contains(k.0)).map(|k| Game { name: k.1.into(), logo: site(k.2) })
}
/// First match wins; the focused window is listed first.
fn find(out: &str) -> Option<Game> { out.lines().filter_map(|l| l.trim().strip_prefix("class: ")).find_map(known) }
pub fn current() -> Option<Game> {
    let run = |a: &str| Command::new("hyprctl").arg(a).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    find(&(run("activewindow") + &run("clients")))
}
pub fn log(game: Option<&str>) {
    if extra::opt("tags", "on") != "on" { return }
    let Some(name) = game else { return };
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file()) { let _ = writeln!(f, "{} {}", secs(SystemTime::now()), name); }
}
fn nearest(log: &str, at: u64) -> Option<String> {
    log.lines().filter_map(|l| l.split_once(' ')).filter_map(|(t, g)| Some((t.parse::<u64>().ok()?.abs_diff(at), g))).filter(|x| x.0 <= 15).min_by_key(|x| x.0).map(|x| x.1.to_string())
}
pub fn tags(clips: &[PathBuf]) -> HashMap<PathBuf, String> {
    let log = fs::read_to_string(file()).unwrap_or_default();
    clips.iter().filter_map(|p| Some((p.clone(), nearest(&log, secs(fs::metadata(p).ok()?.modified().ok()?))?))).collect()
}
#[test]
fn picks_the_closest_entry() { assert_eq!((nearest("100 cs2\n200 doom", 198), nearest("100 cs2", 500)), (Some("doom".into()), None)); }
#[test]
fn detects_sober_as_roblox() { assert_eq!(find("class: kitty\n  class: org.vinegarhq.Sober").map(|g| g.name), Some("Roblox".into())); }
