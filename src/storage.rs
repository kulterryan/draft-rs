use std::{
    io,
    path::{Path, PathBuf},
};

use crate::app_paths::{read_config_string, write_config_string};

const LAST_PATH_FILE: &str = "last-path";
const LEGACY_LAST_PATH_FILE: &str = ".better-notes-last";
const SESSION_FILE: &str = "notes-session";
const LEGACY_SESSION_FILE: &str = ".better-notes-session";

pub(crate) struct SessionState {
    pub(crate) active_tab: usize,
    pub(crate) paths: Vec<PathBuf>,
}

pub(crate) fn read_last_path() -> Option<PathBuf> {
    let content = read_config_string(LAST_PATH_FILE, LEGACY_LAST_PATH_FILE)?;
    let saved = content.trim();
    (!saved.is_empty()).then(|| PathBuf::from(saved))
}

pub(crate) fn write_last_path(path: &Path) {
    let _ = write_config_string(LAST_PATH_FILE, path.to_string_lossy().as_bytes());
}

pub(crate) fn read_session() -> Option<SessionState> {
    let content = read_config_string(SESSION_FILE, LEGACY_SESSION_FILE)?;
    let mut lines = content.lines();
    let first = lines.next();
    let mut active_tab = 0;
    let mut paths = Vec::new();

    match first {
        Some(line) if line.starts_with("active=") => {
            active_tab = line["active=".len()..].parse().unwrap_or(0);
        }
        Some(line) if !line.is_empty() => paths.push(PathBuf::from(line)),
        _ => {}
    }

    paths.extend(lines.filter(|line| !line.is_empty()).map(PathBuf::from));

    if paths.is_empty() {
        None
    } else {
        active_tab = active_tab.min(paths.len() - 1);
        Some(SessionState { active_tab, paths })
    }
}

pub(crate) fn write_session(session: &SessionState) -> io::Result<()> {
    let mut content = format!("active={}\n", session.active_tab);
    for path in &session.paths {
        content.push_str(&path.to_string_lossy());
        content.push('\n');
    }
    write_config_string(SESSION_FILE, content)
}
