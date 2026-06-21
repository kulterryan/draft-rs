use std::{
    io,
    path::{Path, PathBuf},
};

use crate::app_paths::{read_config_file_string, read_config_string, write_config_string};

const LAST_PATH_FILE: &str = "last-path";
const LEGACY_LAST_PATH_FILE: &str = ".better-notes-last";
const SESSION_FILE: &str = "notes-session";
const LEGACY_SESSION_FILE: &str = ".better-notes-session";
const SESSION_VERSION: &str = "session-version=1";
const SESSION_DRAFT_DIR: &str = "notes-session-drafts";

pub(crate) struct SessionManifest {
    pub(crate) active_tab: usize,
    pub(crate) tabs: Vec<SessionTabState>,
}

pub(crate) struct SessionTabState {
    pub(crate) path: Option<PathBuf>,
    pub(crate) content: Option<String>,
    pub(crate) dirty: bool,
}

pub(crate) fn read_last_path() -> Option<PathBuf> {
    let content = read_config_string(LAST_PATH_FILE, LEGACY_LAST_PATH_FILE)?;
    let saved = content.trim();
    (!saved.is_empty()).then(|| PathBuf::from(saved))
}

pub(crate) fn write_last_path(path: &Path) {
    let _ = write_config_string(LAST_PATH_FILE, path.to_string_lossy().as_bytes());
}

pub(crate) fn read_session_manifest() -> Option<SessionManifest> {
    let content = read_config_string(SESSION_FILE, LEGACY_SESSION_FILE)?;
    if is_session_manifest(&content) {
        read_session_manifest_from(&content)
    } else {
        read_legacy_session(&content).map(|(active_tab, paths)| SessionManifest {
            active_tab,
            tabs: paths
                .into_iter()
                .map(|path| SessionTabState {
                    path: Some(path),
                    content: None,
                    dirty: false,
                })
                .collect(),
        })
    }
}

pub(crate) fn write_session_manifest(session: &SessionManifest) -> io::Result<()> {
    let mut content = format!("{SESSION_VERSION}\nactive={}\n", session.active_tab);

    for (idx, tab) in session.tabs.iter().enumerate() {
        content.push_str("tab\n");
        if let Some(path) = &tab.path {
            content.push_str("path=");
            content.push_str(&encode_field(&path.to_string_lossy()));
            content.push('\n');
        }
        content.push_str(if tab.dirty { "dirty=1\n" } else { "dirty=0\n" });
        if let Some(draft) = write_draft_file(idx, tab.content.as_deref())? {
            content.push_str("draft=");
            content.push_str(&encode_field(&draft));
            content.push('\n');
        }
        content.push_str("end\n");
    }

    write_config_string(SESSION_FILE, content)
}

fn is_session_manifest(content: &str) -> bool {
    content.lines().next() == Some(SESSION_VERSION)
}

fn read_legacy_session(content: &str) -> Option<(usize, Vec<PathBuf>)> {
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
        Some((active_tab, paths))
    }
}

fn read_session_manifest_from(content: &str) -> Option<SessionManifest> {
    let mut active_tab = 0;
    let mut tabs = Vec::new();
    let mut lines = content.lines();

    if lines.next() != Some(SESSION_VERSION) {
        return None;
    }

    while let Some(line) = lines.next() {
        if let Some(value) = line.strip_prefix("active=") {
            active_tab = value.parse().unwrap_or(0);
        } else if line == "tab" {
            tabs.push(read_session_tab(&mut lines));
        }
    }

    if tabs.is_empty() {
        None
    } else {
        active_tab = active_tab.min(tabs.len() - 1);
        Some(SessionManifest { active_tab, tabs })
    }
}

fn read_session_tab<'a>(lines: &mut impl Iterator<Item = &'a str>) -> SessionTabState {
    let mut path = None;
    let mut draft = None;
    let mut dirty = false;

    for line in lines {
        if line == "end" {
            break;
        } else if let Some(value) = line.strip_prefix("path=") {
            path = decode_field(value).map(PathBuf::from);
        } else if let Some(value) = line.strip_prefix("dirty=") {
            dirty = value == "1" || value.eq_ignore_ascii_case("true");
        } else if let Some(value) = line.strip_prefix("draft=") {
            draft = decode_field(value);
        }
    }

    SessionTabState {
        path,
        content: draft.and_then(|name| read_config_file_string(&name)),
        dirty,
    }
}

fn write_draft_file(tab_idx: usize, content: Option<&str>) -> io::Result<Option<String>> {
    let Some(content) = content else {
        return Ok(None);
    };

    let name = draft_file_name(tab_idx);
    write_config_string(&name, content)?;
    Ok(Some(name))
}

fn draft_file_name(tab_idx: usize) -> String {
    format!("{SESSION_DRAFT_DIR}/tab-{tab_idx}.txt")
}

fn encode_field(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(value.len() * 2);
    for byte in value.as_bytes() {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

fn decode_field(value: &str) -> Option<String> {
    if !value.len().is_multiple_of(2) {
        return None;
    }

    let mut bytes = Vec::with_capacity(value.len() / 2);
    for chunk in value.as_bytes().chunks_exact(2) {
        let high = hex_value(chunk[0])?;
        let low = hex_value(chunk[1])?;
        bytes.push((high << 4) | low);
    }

    String::from_utf8(bytes).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
