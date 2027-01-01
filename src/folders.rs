//! One subfolder per file type, so the Apex folder stays tidy.
use crate::*;
use std::path::Path;

pub fn sub(name: &str) -> PathBuf { let d = clips_dir().join(name); let _ = fs::create_dir_all(&d); d }
pub fn note(clip: &Path) -> PathBuf { sub("Notes").join(format!("{}.txt", clip.file_stem().unwrap_or_default().to_string_lossy())) }
/// Moves loose files from older versions. `all` is false for a user-chosen folder: only Apex's own names move there.
fn sort(root: &Path, all: bool) {
    for p in fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()) {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !all && !["Replay_", "Video_", "Shot_", "Montage_"].iter().any(|x| name.starts_with(x)) { continue }
        let (dir, to) = match p.extension().and_then(|x| x.to_str()) {
            Some("mp4") => ("Clips", name.clone()),
            Some("png") => ("Screenshots", name.clone()),
            Some("gif") => ("GIFs", name.clone()),
            Some("marks") => ("Notes", format!("{}.txt", name.trim_end_matches(".marks"))),
            _ => continue,
        };
        let to = root.join(dir).join(to);
        // never overwrite
        if !to.exists() && fs::create_dir_all(root.join(dir)).is_ok() { let _ = fs::rename(&p, to); }
    }
}
pub fn organize() { sort(&clips_dir(), !extra::dir_file().exists()) }
#[test]
fn sorts_without_touching_strangers() {
    let d = env::temp_dir().join(format!("apex-sort-{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    for f in ["Replay_1.mp4", "Replay_1.marks", "holiday.mp4"] { fs::write(d.join(f), "").unwrap() }
    sort(&d, false);
    assert!(d.join("Clips/Replay_1.mp4").exists() && d.join("Notes/Replay_1.txt").exists() && d.join("holiday.mp4").exists());
    fs::remove_dir_all(d).unwrap();
}
