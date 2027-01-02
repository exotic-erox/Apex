//! Discord Rich Presence over the local IPC socket, so it works without game detection.
use crate::*;
use std::{io::{self, Read, Write}, os::unix::net::UnixStream, sync::mpsc, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

pub const APP_ID: &str = "1587813622837551188";

/// (details, state, large image, large text)
type Show = (String, String, String, String);
pub struct Presence(mpsc::Sender<Show>);

fn socket(d: Duration, s: &UnixStream) -> io::Result<()> { s.set_read_timeout(Some(d))?; s.set_write_timeout(Some(d)) }
fn send(s: &mut UnixStream, op: u32, json: &str) -> io::Result<String> {
    let mut f = [op.to_le_bytes(), (json.len() as u32).to_le_bytes()].concat();
    f.extend_from_slice(json.as_bytes());
    s.write_all(&f)?;
    let mut head = [0; 8];
    s.read_exact(&mut head)?;
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as u64;
    let mut body = String::new();
    s.take(len).read_to_string(&mut body)?;
    if head[0] == 2 { return Err(io::ErrorKind::ConnectionAborted.into()) }
    Ok(body)
}
fn paths() -> Vec<PathBuf> {
    let run = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(env::temp_dir);
    ["", "app/com.discordapp.Discord", ".flatpak/com.discordapp.Discord/xdg-run", ".flatpak/dev.vencord.Vesktop/xdg-run", "snap.discord"].iter()
        .flat_map(|d| (0..10).map(move |i| (d, i)))
        .map(|(d, i)| run.join(d).join(format!("discord-ipc-{i}")))
        .chain((0..10).map(|i| env::temp_dir().join(format!("discord-ipc-{i}"))))
        .filter(|p| p.exists())
        .collect()
}
fn connect(path: &PathBuf) -> io::Result<(UnixStream, String)> {
    let mut s = UnixStream::connect(path)?;
    socket(Duration::from_secs(5), &s)?;
    let reply = send(&mut s, 0, &format!(r#"{{"v":1,"client_id":"{APP_ID}"}}"#))?;
    Ok((s, reply))
}
/// `apex discord`: shows each step so a silent failure can be diagnosed.
pub fn check() -> Result<(), String> {
    let found = paths();
    if found.is_empty() { return Err("No Discord socket found. Start the Discord desktop app (Vesktop: enable Rich Presence / arRPC).".into()) }
    for p in found {
        println!("socket: {}", p.display());
        match connect(&p) {
            Ok((mut s, hello)) => {
                println!("handshake: {hello}");
                let reply = send(&mut s, 1, &activity(&("Apex clipping".into(), "Connection test".into(), "apex".into(), "Apex".into()), 1)).map_err(|e| e.to_string())?;
                println!("activity: {reply}\nLook at your Discord profile now (15 s).");
                std::thread::sleep(Duration::from_secs(15));
                return Ok(());
            }
            Err(e) => println!("failed: {e}"),
        }
    }
    Err("Discord did not answer on any socket".into())
}
fn activity((top, state, image, text): &Show, since: u64) -> String {
    let game = image != "apex";
    let mut assets = serde_json::json!({ "large_image": image, "large_text": text });
    if game { (assets["small_image"], assets["small_text"]) = ("apex".into(), "Clipped with Apex".into()); }
    // status_display_type 2: the member list names the game instead of the app
    serde_json::json!({ "cmd": "SET_ACTIVITY", "nonce": since.to_string(), "args": { "pid": std::process::id(), "activity": {
        "type": 0, "status_display_type": if game { 2 } else { 0 }, "details": top, "state": state, "timestamps": { "start": since }, "assets": assets,
        "buttons": [{ "label": "Get Apex", "url": "https://github.com/exotic-erox/apex" }]
    } } }).to_string()
}
impl Default for Presence {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel::<Show>();
        std::thread::spawn(move || {
            let now = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            let mut since = now();
            let (mut sock, mut state, mut sent) = (None::<UnixStream>, Show::default(), Instant::now());
            let mut changed = false;
            loop {
                                match rx.recv_timeout(Duration::from_secs(5)) {
                    Ok(s) => { changed |= s != state; if s.2 != state.2 { since = now(); } state = s; }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(_) => {}
                }
                if extra::opt("discord", "on") != "on" { sock = None; continue }
                if state.0.is_empty() || sent.elapsed().as_secs() < if changed || sock.is_none() { 4 } else { 15 } { continue }
                (sent, changed) = (Instant::now(), false);
                if sock.is_none() { sock = paths().iter().find_map(|p| connect(p).ok()).map(|x| x.0); }
                let line = activity(&state, since);
                if sock.as_mut().is_some_and(|s| send(s, 1, &line).is_err()) { sock = None; }
            }
        });
        Presence(tx)
    }
}
impl Presence {
    pub fn tick(&self, show: Show) { let _ = self.0.send(show); }
}
#[test]
fn frames_are_length_prefixed() {
    let (mut a, mut b) = UnixStream::pair().unwrap();
    b.write_all(&[1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']).unwrap();
    send(&mut a, 1, "hi").unwrap();
    let mut got = [0; 10];
    b.read_exact(&mut got).unwrap();
    assert_eq!(got, [1, 0, 0, 0, 2, 0, 0, 0, b'h', b'i']);
}
