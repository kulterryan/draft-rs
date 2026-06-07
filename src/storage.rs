use std::path::{Path, PathBuf};

fn last_path_file() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| PathBuf::from(home).join(".better-notes-last"))
}

pub(crate) fn read_last_path() -> Option<PathBuf> {
    let path = last_path_file()?;
    let content = std::fs::read_to_string(path).ok()?;
    let saved = content.trim();
    (!saved.is_empty()).then(|| PathBuf::from(saved))
}

pub(crate) fn write_last_path(path: &Path) {
    if let Some(last_path_file) = last_path_file() {
        let _ = std::fs::write(last_path_file, path.to_string_lossy().as_bytes());
    }
}
