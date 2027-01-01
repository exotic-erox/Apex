//! Discord sign-in (OAuth2 with PKCE, no client secret), and profile cache.
use crate::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::{Read, Write}, net::TcpListener, os::unix::fs::OpenOptionsExt, process::Stdio, sync::Mutex, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

const API: &str = "https://discord.com/api/v10";
const REDIRECT: &str = "http://127.0.0.1:53682/callback";
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone)]
pub struct Profile { pub name: String, pub username: String, pub avatar: Option<PathBuf> }

fn file() -> PathBuf { conf().with_file_name("account.json") }
fn cache() -> PathBuf { home().join(".cache/apex") }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }
fn saved() -> Option<Value> { serde_json::from_str(&fs::read_to_string(file()).ok()?).ok() }
fn store(v: &Value) -> Result<(), String> {
    fs::create_dir_all(file().parent().unwrap()).map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(file()).map_err(|e| e.to_string())?;
    f.write_all(v.to_string().as_bytes()).map_err(|e| e.to_string())
}
pub fn linked() -> bool { file().exists() }
pub fn profile() -> Option<Profile> {
    let v = saved()?;
    let username = v["username"].as_str()?.to_string();
    let avatar = v["avatar"].as_str().map(|h| cache().join(format!("avatar_{h}.png"))).filter(|p| p.exists());
    Some(Profile { name: v["global_name"].as_str().unwrap_or(&username).to_string(), username, avatar })
}

fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn quote(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }
/// Tokens go to curl on stdin so they never appear in the process list.
fn http(url: &str, headers: &[String], data: Option<&str>) -> Result<(u16, String), String> {
    let mut cfg = format!("url = \"{}\"\n", quote(url));
    for h in headers { cfg += &format!("header = \"{}\"\n", quote(h)); }
    if let Some(d) = data { cfg += &format!("data = \"{}\"\n", quote(d)); }
    let mut c = Command::new("curl").args(["-sS", "--max-time", "15", "-w", "\n%{http_code}", "-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
    c.stdin.take().ok_or("curl: no input")?.write_all(cfg.as_bytes()).map_err(|e| e.to_string())?;
    let out = c.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, code) = text.rsplit_once('\n').ok_or("Empty reply")?;
    Ok((code.parse().unwrap_or(0), body.to_string()))
}
fn token_request(form: &str) -> Result<Value, String> {
    let (code, body) = http(&format!("{API}/oauth2/token"), &["Content-Type: application/x-www-form-urlencoded".into()], Some(form))?;
    let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    if code != 200 { return Err(format!("Discord refused the login: {}", v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("unknown error"))) }
    Ok(v)
}
fn keep_tokens(into: &mut Value, t: &Value) {
    into["access_token"] = t["access_token"].clone();
    into["refresh_token"] = t["refresh_token"].clone();
    into["expires"] = json!(now() + t["expires_in"].as_u64().unwrap_or(3600));
}
fn access() -> Result<String, String> {
    let _one_at_a_time = LOCK.lock().map_err(|e| e.to_string())?;
    let mut v = saved().ok_or("Not linked")?;
    if v["expires"].as_u64().unwrap_or(0) < now() + 300 {
        let t = token_request(&format!("client_id={}&grant_type=refresh_token&refresh_token={}", discord::APP_ID, v["refresh_token"].as_str().unwrap_or_default()))?;
        keep_tokens(&mut v, &t);
        store(&v)?;
    }
    v["access_token"].as_str().map(String::from).ok_or_else(|| "Not linked".into())
}
fn fetch_profile() -> Result<(), String> {
    let auth = format!("Authorization: Bearer {}", access()?);
    let (code, body) = http(&format!("{API}/users/@me"), &[auth], None)?;
    if code != 200 { return Err(format!("Discord profile request failed ({code}). Link the account again.")) }
    let me: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    if let (Some(id), Some(hash)) = (me["id"].as_str(), me["avatar"].as_str()) {
        let path = cache().join(format!("avatar_{hash}.png"));
        if !path.exists() && hash.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            fs::create_dir_all(cache()).map_err(|e| e.to_string())?;
            for old in fs::read_dir(cache()).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("avatar_")) { let _ = fs::remove_file(old.path()); }
            let url = format!("https://cdn.discordapp.com/avatars/{id}/{hash}.png?size=128");
            if !Command::new("curl").args(["-sSf", "--max-time", "15", "-o"]).arg(&path).arg(url).status().is_ok_and(|s| s.success()) { let _ = fs::remove_file(&path); }
        }
    }
    let _one_at_a_time = LOCK.lock().map_err(|e| e.to_string())?;
    let mut v = saved().ok_or("Not linked")?;
    for k in ["username", "global_name", "avatar"] { v[k] = me[k].clone(); }
    store(&v)
}
/// Runs in the background so a renamed account or new picture shows up.
pub fn refresh() -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || { let _ = tx.send(fetch_profile()); });
    rx
}

fn base64url(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, x)| n | (*x as u32) << (16 - 8 * i));
        for i in 0..=c.len() { out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char); }
    }
    out
}
fn random() -> Result<String, String> {
    let mut b = [0; 32];
    fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(|e| e.to_string())?;
    Ok(base64url(&b))
}
fn sign_in() -> Result<(), String> {
    let (verifier, state) = (random()?, random()?);
    let server = TcpListener::bind("127.0.0.1:53682").map_err(|_| "Port 53682 is busy. Is another sign-in open?")?;
    server.set_nonblocking(true).map_err(|e| e.to_string())?;
    let url = format!("https://discord.com/oauth2/authorize?response_type=code&client_id={}&scope=identify&redirect_uri={}&state={state}&code_challenge={}&code_challenge_method=S256", discord::APP_ID, encode(REDIRECT), base64url(&Sha256::digest(verifier.as_bytes())));
    Command::new("xdg-open").arg(url).spawn().map_err(|e| format!("Cannot open the browser: {e}"))?;
    let end = Instant::now() + Duration::from_secs(180);
    while Instant::now() < end {
        let Ok((mut s, _)) = server.accept() else { thread::sleep(Duration::from_millis(150)); continue };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
        let mut buf = [0; 4096];
        let n = s.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let query = req.split_whitespace().nth(1).and_then(|p| p.strip_prefix("/callback?")).unwrap_or_default();
        let get = |k: &str| query.split('&').find_map(|p| p.split_once('=').filter(|x| x.0 == k).map(|x| x.1.to_string()));
        if get("state").as_deref() != Some(state.as_str()) { continue }
        let code = get("code").filter(|c| c.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)));
        let page = if code.is_some() { "Signed in. Close this tab and go back to Apex." } else { "Sign-in cancelled. You can close this tab." };
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\n\r\n{page}");
        let code = code.ok_or("Sign-in cancelled")?;
        let t = token_request(&format!("client_id={}&grant_type=authorization_code&code={code}&redirect_uri={}&code_verifier={verifier}", discord::APP_ID, encode(REDIRECT)))?;
        let mut v = json!({});
        keep_tokens(&mut v, &t);
        store(&v)?;
        let done = fetch_profile();
        if done.is_err() { let _ = fs::remove_file(file()); }
        return done;
    }
    Err("Sign-in timed out".into())
}
pub fn link() -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || { let _ = tx.send(sign_in()); });
    rx
}
pub fn unlink() {
    if let Some(t) = saved().and_then(|v| v["refresh_token"].as_str().map(String::from)) {
        thread::spawn(move || { let _ = http(&format!("{API}/oauth2/token/revoke"), &["Content-Type: application/x-www-form-urlencoded".into()], Some(&format!("client_id={}&token={t}", discord::APP_ID))); });
    }
    let _ = fs::remove_file(file());
    for old in fs::read_dir(cache()).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("avatar_")) { let _ = fs::remove_file(old.path()); }
}
#[test]
fn pkce_encoding_matches_the_spec_example() {
    assert_eq!(base64url(&Sha256::digest(b"dBjftJeZ4CVP-mB92K27uhbUR1e9_WQQXOhz6MvnKfE")).len(), 43);
    assert_eq!(base64url(b"foobar"), "Zm9vYmFy");
    assert_eq!(base64url(b"fo"), "Zm8");
}
