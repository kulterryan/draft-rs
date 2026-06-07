use std::{io, path::PathBuf};

pub(crate) fn read_config_string(name: &str, legacy_name: &str) -> Option<String> {
    let path = config_file(name)?;
    if path.exists() {
        return std::fs::read_to_string(path).ok();
    }

    let legacy_path = legacy_file(legacy_name)?;
    let content = std::fs::read_to_string(legacy_path).ok()?;
    let _ = write_config_string(name, &content);
    Some(content)
}

pub(crate) fn read_config_file_string(name: &str) -> Option<String> {
    std::fs::read_to_string(config_file(name)?).ok()
}

pub(crate) fn write_config_string(name: &str, content: impl AsRef<[u8]>) -> io::Result<()> {
    let Some(path) = config_file(name) else {
        return Ok(());
    };

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    std::fs::write(path, content)
}

fn config_file(name: &str) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;

    Some(base.join("draft-app").join(name))
}

fn legacy_file(name: &str) -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(name))
}
