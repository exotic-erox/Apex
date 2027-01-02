//! Offline voice and clap triggers, guarded against sound coming from your own speakers or Discord.
use crate::*;
use crate::extra::opt;
#[cfg(feature = "voice")]
use std::{io::Read, sync::{Arc, atomic::{AtomicU64, Ordering}}, time::{Duration, Instant}};

#[cfg(feature = "voice")]
fn capture(device: &str) -> Result<std::process::ChildStdout, String> {
    let mut c = Command::new("parec").args(["--raw", "--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=60"])
        .args((device != "default_input" && device != "off").then(|| format!("--device={device}"))).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    c.stdout.take().ok_or("No audio stream".into())
}
#[cfg(feature = "voice")]
fn read(s: &mut std::process::ChildStdout) -> Result<(Vec<i16>, u16), String> {
    let mut b = [0u8; 3200];
    s.read_exact(&mut b).map_err(|e| e.to_string())?;
    let v: Vec<i16> = b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    let peak = v.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
    Ok((v, peak))
}
#[cfg(feature = "voice")]
pub fn listen() -> Result<(), String> {
    let cfg = parse(&fs::read_to_string(conf()).unwrap_or_default());
    let phrases: Vec<String> = opt("phrases", "apex clip that, apex clip kaat de, apex ise record karde").split(',').map(crate::extra::soundalike).filter(|p| !p.is_empty()).collect();
    let clap = cfg.trigger == "clap";
    let model = if clap { None } else {
        Some(Arc::new(vosk::Model::new(home().join(".local/share/apex/model").to_string_lossy()).ok_or("No speech model: press Install missing parts")?))
    };
    let mut grammar: Vec<&str> = phrases.iter().map(String::as_str).collect();
    grammar.push("[unk]");
    let new_rec = |m: &vosk::Model| vosk::Recognizer::new_with_grammar(m, 16000.0, &grammar).map(|mut r| { r.set_words(true); r }).ok_or("Recognizer failed".to_string());

    // second ear on the desktop output: Discord, game audio and clip playback
    let start = Instant::now();
    let echo = Arc::new(AtomicU64::new(0));
    let desk = if cfg.desktop == "off" || cfg.desktop == "default_output" { "@DEFAULT_MONITOR@".to_string() } else { cfg.desktop.clone() };
    let mut out = capture(&desk)?;
    let mut ear = match &model { Some(m) => Some(new_rec(m)?), None => None };
    let (mark, words, m2) = (echo.clone(), phrases.clone(), model.clone());
    let hit = move |t: &str| words.iter().any(|p| contains(t, p));
    std::thread::spawn(move || {
        let _keep = m2;
        while let Ok((pcm, peak)) = read(&mut out) {
            let heard = match &mut ear {
                None => peak > 9000,
                Some(r) => if matches!(r.accept_waveform(&pcm), Ok(vosk::DecodingState::Finalized)) { r.result().single().is_some_and(|x| hit(x.text)) } else { hit(r.partial_result().partial) },
            };
            if heard { mark.store(start.elapsed().as_millis() as u64 + 1, Ordering::Relaxed) }
        }
    });

    let mut mic = capture(&cfg.mic)?;
    let mut rec = match &model { Some(m) => Some(Ear::new(new_rec(m)?, phrases.clone())), None => None };
    let cooldown = Duration::from_secs(opt("cooldown", "8").parse().unwrap_or(8));
    let extra = Duration::from_secs(opt("post", "3").parse().unwrap_or(3));
    let (gain, clap_at, bar) = match opt("sens", "normal").as_str() { "low" => (1, 22000, 0.97), "high" => (3, 9000, 0.90), _ => (2, 15000, 0.94) };
    let mut claps = Claps::new(clap_at);
    let mut recent: std::collections::VecDeque<i16> = Default::default();
    let mut last = None::<Instant>;
    loop {
        let (pcm, peak) = read(&mut mic)?;
        println!("L {peak}");
        // lift quiet mics before recognition
        let loud_pcm: Vec<i16> = pcm.iter().map(|x| x.saturating_mul(gain)).collect();
        recent.extend(loud_pcm.iter().copied());
        recent.drain(..recent.len().saturating_sub(64_000));
        let (mut sure, mut said) = (None, String::new());
        let fired = match &mut rec {
            Some(ear) => match ear.feed(&loud_pcm) {
                Some(score) => {
                    // second opinion with the full vocabulary, which can't be forced into your phrases
                    let free = model.as_ref().and_then(|m| vosk::Recognizer::new(m, 16000.0)).map(|mut r| {
                        let _ = r.accept_waveform(recent.make_contiguous());
                        r.final_result().single().map(|x| x.text.to_string()).unwrap_or_default()
                    }).unwrap_or_default();
                    recent.clear();
                    let why = if score < bar { Some(format!("Skipped, needs {:.0}%", bar * 100.0)) } else if !phrases.iter().any(|p| similar(&free, p) >= 0.72) { Some("Skipped, second check disagreed".into()) } else { None };
                    match why {
                        Some(why) => { println!("H {why} ({:.0}%)", score * 100.0); crate::panels::log_voice(Some(score), &free, &why); false }
                        None => { (sure, said) = (Some(score), free); true }
                    }
                }
                None => false,
            },
            None => claps.feed(&pcm),
        };
        if !fired || last.is_some_and(|t| t.elapsed() < cooldown) { continue }
        last = Some(Instant::now());
        let (echo, at) = (echo.clone(), start.elapsed().as_millis() as u64);
        std::thread::spawn(move || {
            // give the desktop recogniser time to catch up before deciding
            std::thread::sleep(Duration::from_millis(1500));
            let e = echo.load(Ordering::Relaxed);
            if e != 0 && e + 4000 > at { println!("H ignored: it came from your speakers"); crate::panels::log_voice(sure, &said, "Skipped, came from your speakers"); return }
            println!("H clip trigger{}", sure.map_or(String::new(), |s| format!(" ({:.0}% sure)", s * 100.0)));
            std::thread::sleep(extra);
            match save() {
                Ok(h) => { crate::panels::log_voice(sure, &said, "Clipped"); let _ = h.join(); }
                Err(e) => { crate::panels::log_voice(sure, &said, &e); eprintln!("{e}") }
            }
        });
    }
}
#[cfg(not(feature = "voice"))]
pub fn listen() -> Result<(), String> { Err("Built without voice support".into()) }

#[cfg(feature = "voice")]
struct Ear { rec: vosk::Recognizer, phrases: Vec<String>, held: u8 }
#[cfg(feature = "voice")]
impl Ear {
    fn new(rec: vosk::Recognizer, phrases: Vec<String>) -> Self { Ear { rec, phrases, held: 0 } }
    fn feed(&mut self, pcm: &[i16]) -> Option<f32> {
        let done = matches!(self.rec.accept_waveform(pcm), Ok(vosk::DecodingState::Finalized));
        if !done {
            let partial = self.rec.partial_result().partial;
            self.held = if self.phrases.iter().any(|p| contains(partial, p)) { self.held + 1 } else { 0 };
            if self.held < 5 { return None }
        }
        self.held = 0;
        let result = if done { self.rec.result() } else { self.rec.final_result() };
        let words: Vec<(&str, f32, f32, f32)> = result.single().map(|r| r.result.iter().map(|w| (w.word, w.conf, w.start, w.end)).collect()).unwrap_or_default();
        let score = self.phrases.iter().filter_map(|p| score(&words, p)).reduce(f32::max);
        if !done { self.rec.reset() }
        score
    }
}
/// How closely `phrase` appears somewhere inside `heard`, ignoring spaces: 1.0 is exact.
#[allow(dead_code)]
fn similar(heard: &str, phrase: &str) -> f32 {
    let clean = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<Vec<char>>();
    let (h, p) = (clean(heard), clean(phrase));
    if p.is_empty() { return 0.0 }
    let mut col: Vec<usize> = (0..=p.len()).collect();
    let mut best = p.len();
    for c in h {
        let mut diag = col[0];
        for i in 1..=p.len() {
            let next = (diag + (p[i - 1] != c) as usize).min(col[i] + 1).min(col[i - 1] + 1);
            diag = col[i];
            col[i] = next;
        }
        best = best.min(col[p.len()]);
    }
    1.0 - best as f32 / p.len() as f32
}
/// Two short, sharp, similar sounds 0.2 to 0.7 s apart, fed in 0.1 s pieces.
#[allow(dead_code)]
struct Claps { at: u16, floor: f32, n: u64, pending: Option<(u64, u16)>, first: Option<(u64, u16)>, quiet: bool }
#[allow(dead_code)]
impl Claps {
    fn new(at: u16) -> Self { Claps { at, floor: 1000.0, n: 0, pending: None, first: None, quiet: true } }
    fn feed(&mut self, pcm: &[i16]) -> bool {
        self.n += 1;
        let peak = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
        let rms = (pcm.iter().map(|&x| (x as f32).powi(2)).sum::<f32>() / pcm.len().max(1) as f32).sqrt();
        let loud = peak > self.at && peak as f32 > self.floor * 5.0;
        let mut hit = false;
        if let Some((began, top)) = self.pending {
            if (peak as f32) < top as f32 * 0.35 {
                self.pending = None;
                match self.first {
                    Some((f, other)) if (2..=7).contains(&(began - f)) && top.max(other) as f32 <= top.min(other) as f32 * 2.5 => { hit = true; self.first = None; }
                    _ => self.first = Some((began, top)),
                }
            } else if self.n - began > 1 { (self.pending, self.first) = (None, None); }
        } else if loud && self.quiet && peak as f32 > rms * 3.5 {
            self.pending = Some((self.n, peak));
        }
        self.quiet = !loud;
        self.floor = self.floor * 0.95 + peak.min(self.at) as f32 * 0.05;
        hit
    }
}
#[test]
fn second_check_needs_the_whole_phrase() {
    assert!(similar("a pex clip that", "apex clip that") > 0.9 && similar("okay apex clip that now", "apex clip that") == 1.0);
    assert!(similar("clip that", "apex clip that") < 0.72 && similar("i picked it up", "apex clip that") < 0.72);
}
#[test]
fn only_two_sharp_claps_count() {
    let clap = || { let mut v = vec![100i16; 1600]; v[10..60].fill(25000); v };
    let (still, talk) = (vec![100i16; 1600], vec![25000i16; 1600]);
    let run = |seq: &[&Vec<i16>]| { let mut c = Claps::new(15000); seq.iter().fold(false, |h, s| c.feed(s) | h) };
    let one = clap();
    assert!(run(&[&still, &one, &still, &still, &one, &still]));
    assert!(!run(&[&still, &one, &still, &still]) && !run(&[&still, &talk, &talk, &talk, &still, &talk, &still]));
}
#[allow(dead_code)]
fn contains(heard: &str, phrase: &str) -> bool { format!(" {heard} ").contains(&format!(" {phrase} ")) }
#[allow(dead_code)]
fn score(words: &[(&str, f32, f32, f32)], phrase: &str) -> Option<f32> {
    let want: Vec<&str> = phrase.split_whitespace().collect();
    if want.is_empty() { return None }
    words.windows(want.len()).filter(|w| {
        w.iter().zip(&want).all(|(h, x)| h.0 == *x && h.3 - h.2 >= 0.08) && w.windows(2).all(|p| p[1].2 - p[0].3 <= 0.45)
    }).map(|w| w.iter().fold(1.0f32, |low, h| low.min(h.1))).reduce(f32::max)
}
#[test]
fn only_the_exact_phrase_counts() {
    let said = |t: &[&'static str]| t.iter().enumerate().map(|(i, w)| (*w, 1.0, i as f32 * 0.4, i as f32 * 0.4 + 0.3)).collect::<Vec<_>>();
    assert_eq!(score(&said(&["[unk]", "apex", "clip", "that"]), "apex clip that"), Some(1.0));
    assert_eq!(score(&said(&["apex", "[unk]", "clip", "that"]), "apex clip that"), None);
    assert_eq!(score(&said(&["apex", "clip"]), "apex clip that"), None);
    assert_eq!(score(&[("apex", 1.0, 0.0, 0.4), ("clip", 1.0, 2.0, 2.3), ("that", 1.0, 2.3, 2.6)], "apex clip that"), None);
    assert_eq!(score(&[("apex", 0.5, 0.0, 0.4), ("clip", 1.0, 0.4, 0.7), ("that", 1.0, 0.7, 1.0)], "apex clip that"), Some(0.5));
    assert!(contains("uh apex clip that", "apex clip that") && !contains("apex clip thatch", "apex clip that"));
}
