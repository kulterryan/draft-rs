use crate::app_paths::{read_config_string, write_config_string};

const VIEW_SETTINGS_FILE: &str = "view-settings";
const LEGACY_VIEW_SETTINGS_FILE: &str = ".better-notes-view-settings";

#[derive(Clone, Copy)]
pub(crate) struct ViewSettings {
    pub(crate) show_line_numbers: bool,
    pub(crate) show_footer_line_number: bool,
    pub(crate) autosave_edits: bool,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            show_line_numbers: false,
            show_footer_line_number: true,
            autosave_edits: false,
        }
    }
}

pub(crate) fn read_view_settings() -> ViewSettings {
    let mut settings = ViewSettings::default();
    let Some(content) = read_config_string(VIEW_SETTINGS_FILE, LEGACY_VIEW_SETTINGS_FILE) else {
        return settings;
    };

    for line in content.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let enabled = value.trim().eq_ignore_ascii_case("true");
        match key.trim() {
            "line_numbers" => settings.show_line_numbers = enabled,
            "footer_line_number" => settings.show_footer_line_number = enabled,
            "autosave_edits" => settings.autosave_edits = enabled,
            _ => {}
        }
    }

    settings
}

pub(crate) fn write_view_settings(settings: ViewSettings) {
    let content = format!(
        "line_numbers={}\nfooter_line_number={}\nautosave_edits={}\n",
        settings.show_line_numbers, settings.show_footer_line_number, settings.autosave_edits
    );
    let _ = write_config_string(VIEW_SETTINGS_FILE, content);
}
