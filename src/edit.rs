//! Multi-cut, effects, timed text and the ffmpeg arguments that export them.
use crate::*;
use std::path::Path;

#[derive(Clone, PartialEq, Debug)]
pub enum Kind { Zoom, Slow, Freeze, Text(String, usize) }
#[derive(Clone, PartialEq)]
pub struct Fx { pub kind: Kind, pub at: f64, pub len: f64 }
#[derive(Clone, Default)]
pub struct Edit { pub parts: Vec<(f64, f64)>, pub fx: Vec<Fx> }

#[derive(Debug, PartialEq)]
pub struct Seg { pub a: f64, pub b: f64, pub zoom: bool, pub slow: bool, pub freeze: Option<f64>, pub texts: Vec<usize> }
impl Seg { pub fn secs(&self) -> f64 { self.freeze.unwrap_or((self.b - self.a) * if self.slow { 2.0 } else { 1.0 }) } }

/// Splits the kept parts wherever an effect starts or stops, so each piece has one fixed look.
pub fn plan(range: (f64, f64), e: &Edit) -> Vec<Seg> {
    let mut parts = if e.parts.is_empty() { vec![range] } else { e.parts.clone() };
    parts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = Vec::new();
    for (from, to) in parts {
        let mut cuts = vec![from, to];
        for f in &e.fx {
            let end = if f.kind == Kind::Freeze { f.at } else { f.at + f.len };
            cuts.extend([f.at, end].into_iter().filter(|t| *t > from && *t < to));
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|x, y| (*x - *y).abs() < 0.02);
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let mid = (a + b) / 2.0;
            let on = |f: &Fx| mid >= f.at && mid < f.at + f.len;
            let texts: Vec<usize> = e.fx.iter().enumerate().filter(|(_, f)| matches!(f.kind, Kind::Text(..)) && on(f)).map(|(i, _)| i).collect();
            for f in e.fx.iter().filter(|f| f.kind == Kind::Freeze && f.at >= a - 0.02 && f.at < b - 0.02) {
                out.push(Seg { a: f.at, b: f.at, zoom: e.fx.iter().any(|z| z.kind == Kind::Zoom && f.at >= z.at && f.at < z.at + z.len), slow: false, freeze: Some(f.len), texts: texts.clone() });
            }
            out.push(Seg { a, b, zoom: e.fx.iter().any(|f| f.kind == Kind::Zoom && on(f)), slow: e.fx.iter().any(|f| f.kind == Kind::Slow && on(f)), freeze: None, texts });
        }
    }
    out
}

pub struct Job<'a> {
    pub src: &'a Path, pub out: &'a Path, pub range: (f64, f64), pub edit: &'a Edit,
    pub size: (u32, u32), pub fps: f64, pub tracks: usize, pub vol: [u32; 2], pub mute: bool,
    pub aspect: u8, pub res: u8, pub speed: u8, pub fade: bool, pub precise: bool, pub clean: bool, pub gif: bool,
    pub captions: Vec<String>, pub signature: Option<&'a Path>,
}

fn even(v: f64) -> u32 { (v / 2.0).floor() as u32 * 2 }
/// Frame size after the format and quality choices.
fn framed(j: &Job) -> (u32, u32) {
    let (mut w, mut h) = (j.size.0 as f64, j.size.1 as f64);
    if let Some(r) = [None, Some(9.0 / 16.0), Some(1.0), Some(4.0 / 3.0)][j.aspect as usize] { (w, h) = ((h * r).min(w), (w / r).min(h)); }
    let cap = [h, 1080.0, 720.0][j.res as usize].min(h);
    (even(w * cap / h), even(cap))
}

fn words(i: usize, text: &str, pos: usize) -> Option<String> {
    let dir = home().join(".cache/apex");
    let (font, file) = (dir.join("text.ttf"), dir.join(format!("text-{i}.txt")));
    fs::create_dir_all(&dir).and_then(|_| fs::write(&font, include_bytes!("../fonts/ChakraPetch-SemiBold.ttf"))).and_then(|_| fs::write(&file, text)).ok()?;
    let n = text.chars().count().max(1);
    let y = ["h*0.10", "(h-th)/2", "h*0.80-th"][pos.min(2)];
    Some(format!("drawtext=fontfile='{}':textfile='{}':expansion=none:fontcolor=white:borderw=3:bordercolor=black:fontsize='min(h/10,w*1.4/{n})':x=(w-tw)/2:y={y}", font.display(), file.display()))
}

/// Everything after `ffmpeg -n -v error`. With nothing changed this is a plain stream copy.
pub fn args(j: &Job) -> Vec<String> {
    let s = |x: &dyn std::fmt::Display| x.to_string();
    let mut out: Vec<String> = Vec::new();
    let meta: &[&str] = if j.clean { &["-map_metadata", "-1"] } else { &[] };
    let sound = j.tracks > 0 && !j.mute && !j.gif;
    let plain = !j.gif && j.edit.parts.is_empty() && j.edit.fx.is_empty() && j.aspect == 0 && j.res == 0 && j.speed == 0 && !j.fade && !j.precise && j.captions.is_empty() && j.signature.is_none() && (!sound || j.vol[..j.tracks.min(2)].iter().all(|v| *v == 100));
    if plain {
        out.extend(["-ss".into(), s(&j.range.0), "-to".into(), s(&j.range.1), "-i".into(), s(&j.src.display()), "-map".into(), "0".into(), "-c".into(), "copy".into()]);
        if j.mute { out.push("-an".into()) }
        out.extend(meta.iter().map(|m| m.to_string()));
        out.push(s(&j.out.display()));
        return out;
    }
    let segs = plan(j.range, j.edit);
    // one input per piece keeps memory flat, whatever the clip length
    for g in &segs {
        let len = if g.freeze.is_some() { 0.2 } else { g.b - g.a };
        out.extend(["-ss".into(), format!("{:.3}", g.a), "-t".into(), format!("{len:.3}"), "-i".into(), s(&j.src.display())]);
    }
    if let Some(p) = j.signature { out.extend(["-i".into(), s(&p.display())]); }
    let (w, h) = j.size;
    let (fw, fh) = framed(j);
    let mut graph = String::new();
    let mut joined = String::new();
    for (i, g) in segs.iter().enumerate() {
        let secs = g.secs();
        let mut v = vec!["setpts=PTS-STARTPTS".to_string(), format!("fps={}", j.fps)];
        if g.zoom { v.push(format!("crop={}:{},scale={w}:{h}", even(w as f64 / 1.4), even(h as f64 / 1.4))); }
        if g.slow { v.push(format!("setpts=PTS*2,fps={}", j.fps)); }
        if g.freeze.is_some() { v.push(format!("trim=end_frame=1,tpad=stop_mode=clone:stop_duration={secs:.3},trim=duration={secs:.3}")); }
        if j.aspect != 0 || j.res != 0 {
            let r = fw as f64 / fh as f64;
            if j.aspect != 0 { v.push(format!("crop={}:{}", even((h as f64 * r).min(w as f64)), even((w as f64 / r).min(h as f64)))); }
            v.push(format!("scale={fw}:{fh}"));
        }
        v.extend(g.texts.iter().filter_map(|&k| match &j.edit.fx[k].kind { Kind::Text(t, p) => words(k, t, *p), _ => None }));
        v.push("setsar=1".into());
        graph += &format!("[{i}:v:0]{}[v{i}];", v.join(","));
        joined += &format!("[v{i}]");
        if !sound { continue }
        let shape = "aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo";
        let fit = format!("apad,atrim=duration={secs:.3},asetpts=PTS-STARTPTS");
        if g.freeze.is_some() {
            graph += &format!("anullsrc=r=48000:cl=stereo,atrim=duration={secs:.3},aformat=sample_fmts=fltp[a{i}];");
        } else {
            let slow = if g.slow { ",atempo=0.5" } else { "" };
            if j.tracks > 1 {
                graph += &format!("[{i}:a:0]volume={}[d{i}];[{i}:a:1]volume={}[m{i}];[d{i}][m{i}]amix=inputs=2:normalize=0,{shape}{slow},{fit}[a{i}];", j.vol[0] as f32 / 100.0, j.vol[1] as f32 / 100.0);
            } else {
                graph += &format!("[{i}:a:0]volume={},{shape}{slow},{fit}[a{i}];", j.vol[0] as f32 / 100.0);
            }
        }
        joined += &format!("[a{i}]");
    }
    graph += &format!("{joined}concat=n={}:v=1:a={}[vc]{}", segs.len(), sound as u8, if sound { "[ac]" } else { "" });

    let k = [1.0, 0.5, 2.0][j.speed as usize];
    let end = (segs.iter().map(Seg::secs).sum::<f64>() / k - 0.5).max(0.0);
    let mut v = Vec::new();
    let mut a = Vec::new();
    if j.speed != 0 { v.push(format!("setpts=PTS/{k},fps={}", j.fps)); a.push(format!("atempo={k}")); }
    if j.fade { v.push(format!("fade=t=in:d=0.5,fade=t=out:st={end:.3}:d=0.5")); a.push(format!("afade=t=in:d=0.5,afade=t=out:st={end:.3}:d=0.5")); }
    v.extend(j.captions.clone());
    if v.is_empty() { v.push("null".into()) }
    graph += &format!(";[vc]{}[vf]", v.join(","));
    let mut last = "[vf]";
    if j.signature.is_some() {
        let (tall, edge) = (even(fh.min(fw) as f64 * 0.14).max(2), fh.min(fw) / 50);
        graph += &format!(";[{}:v]scale=-2:{tall}[sig];[vf][sig]overlay=W-w-{edge}:H-h-{edge}[vs]", segs.len());
        last = "[vs]";
    }
    if j.gif { graph += &format!(";{last}fps=15,scale='min(640,iw)':-2:flags=lanczos,split[x][y];[x]palettegen[pal];[y][pal]paletteuse[g]"); last = "[g]"; }
    if sound { graph += &format!(";[ac]{}[af]", if a.is_empty() { "anull".into() } else { a.join(",") }); }
    out.extend(["-filter_complex".into(), graph, "-map".into(), last.into()]);
    if sound { out.extend(["-map", "[af]", "-c:a", "aac"].map(String::from)); }
    if !j.gif { out.extend(["-c:v", "libx264", "-crf", "18", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-movflags", "+faststart"].map(String::from)); }
    out.extend(meta.iter().map(|m| m.to_string()));
    out.push(s(&j.out.display()));
    out
}

/// Width, height and frame rate of the first video stream.
pub fn probe(p: &Path) -> ((u32, u32), f64) {
    let o = Command::new("ffprobe").args(["-v", "quiet", "-select_streams", "v:0", "-show_entries", "stream=width,height,avg_frame_rate", "-of", "csv=p=0"]).arg(p).output();
    let s = o.map_or_else(|_| String::new(), |o| String::from_utf8_lossy(&o.stdout).into_owned());
    let mut f = s.trim().split(',');
    let mut n = || f.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let size = (n(), n());
    let fps = f.next().and_then(|r| r.split_once('/')).and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?)).filter(|f| f.is_finite() && *f >= 1.0).unwrap_or(60.0);
    (if size.0 == 0 || size.1 == 0 { (1920, 1080) } else { size }, fps.round().min(240.0))
}

#[test]
fn effects_split_the_parts() {
    let e = Edit { parts: vec![(6.0, 8.0), (0.0, 4.0)], fx: vec![Fx { kind: Kind::Slow, at: 1.0, len: 1.0 }, Fx { kind: Kind::Freeze, at: 3.0, len: 1.5 }] };
    let got = plan((0.0, 10.0), &e);
    assert_eq!(got.iter().map(|g| (g.a, g.b, g.slow, g.freeze)).collect::<Vec<_>>(), vec![(0.0, 1.0, false, None), (1.0, 2.0, true, None), (2.0, 3.0, false, None), (3.0, 3.0, false, Some(1.5)), (3.0, 4.0, false, None), (6.0, 8.0, false, None)]);
}
/// Runs real ffmpeg over every feature at once; skipped where ffmpeg is missing.
#[test]
fn a_full_export_has_the_right_length() {
    let dir = env::temp_dir().join(format!("apex-edit-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("in.mp4");
    let made = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "testsrc=s=640x360:r=30:d=6", "-f", "lavfi", "-i", "sine=d=6", "-f", "lavfi", "-i", "sine=f=600:d=6", "-map", "0", "-map", "1", "-map", "2", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"]).arg(&src).status();
    if !made.is_ok_and(|s| s.success()) { return }
    let sig = dir.join("sig.png");
    fs::write(&sig, include_bytes!("../fonts/signature.png")).unwrap();
    let e = Edit { parts: vec![(0.0, 2.0), (3.0, 5.0)], fx: vec![Fx { kind: Kind::Zoom, at: 0.5, len: 1.0 }, Fx { kind: Kind::Slow, at: 3.0, len: 1.0 }, Fx { kind: Kind::Freeze, at: 4.0, len: 1.0 }, Fx { kind: Kind::Text("nice: 100% 'shot'".into(), 1), at: 1.0, len: 3.0 }] };
    for (gif, aspect, name) in [(false, 1, "out.mp4"), (true, 0, "out.gif")] {
        let out = dir.join(name);
        let j = Job { src: &src, out: &out, range: (0.0, 6.0), edit: &e, size: (640, 360), fps: 30.0, tracks: 2, vol: [100, 50], mute: false, aspect, res: 0, speed: 0, fade: true, precise: false, clean: true, gif, captions: Vec::new(), signature: Some(&sig) };
        assert!(Command::new("ffmpeg").args(["-n", "-v", "error"]).args(args(&j)).status().unwrap().success(), "{name}");
        let secs = duration(&out);
        assert!((secs - 6.0).abs() < 0.3, "{name} is {secs}s");
    }
    fs::remove_dir_all(dir).unwrap();
}
