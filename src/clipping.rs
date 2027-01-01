//! Bookmarks, loud-moment highlights and montages.
use crate::*;
use std::path::Path;

pub fn marks(p: &Path) -> Vec<f64> { fs::read_to_string(folders::note(p)).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).collect() }
pub fn save_marks(p: &Path, m: &[f64]) -> Result<(), String> { fs::write(folders::note(p), m.iter().map(|t| format!("{t:.2}\n")).collect::<String>()).map_err(|e| e.to_string()) }

/// Up to 3 loudest half-seconds, at least 5 s apart: shouting, gunfights, explosions.
fn peaks(pcm: &[i16]) -> Vec<f64> {
    let mut e: Vec<(u64, usize)> = pcm.chunks(4000).enumerate().map(|(i, c)| (c.iter().map(|&s| (s as i64 * s as i64) as u64).sum::<u64>() / c.len() as u64, i)).collect();
    e.sort_by(|a, b| b.cmp(a));
    let mut out: Vec<f64> = Vec::new();
    for (power, i) in e { let t = i as f64 * 0.5; if out.len() < 3 && power > 10_000 && out.iter().all(|o| (o - t).abs() >= 5.0) { out.push(t) } }
    out.sort_by(f64::total_cmp);
    out
}
pub fn highlights(p: &Path) -> Vec<f64> {
    let Ok(o) = Command::new("ffmpeg").args(["-v", "quiet", "-i"]).arg(p).args(["-vn", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"]).output() else { return Vec::new() };
    peaks(&o.stdout.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
}
/// Joins clips (same recording settings assumed) into one new file, oldest first.
pub fn montage(clips: &[PathBuf]) -> Result<std::process::Child, String> {
    let list = home().join(".cache/apex/montage.txt");
    let text: String = clips.iter().rev().map(|p| format!("file '{}'\n", p.display().to_string().replace('\'', "'\\''"))).collect();
    fs::create_dir_all(list.parent().unwrap()).and_then(|_| fs::write(&list, text)).map_err(|e| e.to_string())?;
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    Command::new("ffmpeg").args(["-n", "-v", "error", "-f", "concat", "-safe", "0", "-i"]).arg(&list).args(["-c:v", "libx264", "-crf", "20", "-preset", "veryfast", "-c:a", "aac"]).arg(folders::sub("Clips").join(format!("Montage_{t}.mp4"))).stderr(crate::extra::errors_to_log()).spawn().map_err(|e| e.to_string())
}
#[test]
fn finds_the_loud_bit() { let mut a = vec![0i16; 80_000]; a[40_000..44_000].fill(9000); assert_eq!(peaks(&a), vec![5.0]); }
