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
    let (gain, clap_at, bar) = match opt("sens", "normal").as_str() { "low" => (1, 22000, 0.92), "high" => (3, 9000, 0.65), _ => (2, 15000, 0.82) };
    let mut floor = 1000.0f32;
    let (mut last, mut quiet, mut first) = (None::<Instant>, true, None::<Instant>);
    loop {
        let (pcm, peak) = read(&mut mic)?;
        println!("L {peak}");
        // lift quiet mics before recognition
        let loud_pcm: Vec<i16> = pcm.iter().map(|x| x.saturating_mul(gain)).collect();
        let mut sure = None;
        let fired = match &mut rec {
            Some(ear) => match ear.feed(&loud_pcm) {
                Some(score) if score >= bar => { sure = Some(score); true }
                Some(score) => { println!("H not sure enough ({:.0}%), no clip", score * 100.0); false }
                None => false,
            },
            None => {
                // a clap must stand out from the room's own noise
                let loud = peak > clap_at && peak as f32 > floor * 4.0;
                floor = floor * 0.95 + peak as f32 * 0.05;
                let mut two = false;
                if loud && quiet { two = first.is_some_and(|t| (150..900).contains(&t.elapsed().as_millis())); first = (!two).then(Instant::now); }
                quiet = !loud;
                two
            }
        };
        if !fired || last.is_some_and(|t| t.elapsed() < cooldown) { continue }
        last = Some(Instant::now());
        let (echo, at) = (echo.clone(), start.elapsed().as_millis() as u64);
        std::thread::spawn(move || {
            // give the desktop recogniser time to catch up before deciding
            std::thread::sleep(Duration::from_millis(1500));
            let e = echo.load(Ordering::Relaxed);
            if e != 0 && e + 4000 > at { println!("H ignored: it came from your speakers"); return }
            println!("H clip trigger{}", sure.map_or(String::new(), |s| format!(" ({:.0}% sure)", s * 100.0)));
            std::thread::sleep(extra);
            if let Err(e) = save() { eprintln!("{e}") }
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
