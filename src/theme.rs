use crate::app_paths::{read_config_string, write_config_string};

const THEME_FILE: &str = "theme";
const LEGACY_THEME_FILE: &str = ".better-notes-theme";

#[derive(Clone, Copy)]
pub(crate) struct Theme {
    pub(crate) root_bg: u32,
    pub(crate) toolbar_bg: u32,
    pub(crate) editor_outer_bg: u32,
    pub(crate) editor_bg: u32,
    pub(crate) border: u32,
    pub(crate) toolbar_glass_bg: u32,
    pub(crate) glass_border: u32,
    pub(crate) text: u32,
    pub(crate) muted_text: u32,
    pub(crate) control_bg: u32,
    pub(crate) control_hover: u32,
    pub(crate) control_border: u32,
    pub(crate) cursor: u32,
    pub(crate) selection: u32,
}

impl Theme {
    pub(crate) fn new(dark: bool) -> Self {
        if dark {
            Self {
                root_bg: 0x101418,
                toolbar_bg: 0x171c22,
                editor_outer_bg: 0x0f1317,
                editor_bg: 0x111820,
                border: 0x2b3540,
                toolbar_glass_bg: 0x151b22d9,
                glass_border: 0xd6e4ff24,
                text: 0xd7dde5,
                muted_text: 0x8d99a6,
                control_bg: 0x202832,
                control_hover: 0x2a3440,
                control_border: 0x3b4654,
                cursor: 0x7db7ff,
                selection: 0x557db7ff,
            }
        } else {
            Self {
                root_bg: 0xf5f7fb,
                toolbar_bg: 0xffffff,
                editor_outer_bg: 0xeef2f7,
                editor_bg: 0xffffff,
                border: 0xd6dde8,
                toolbar_glass_bg: 0xffffffe0,
                glass_border: 0x5c6f8a2e,
                text: 0x1f2937,
                muted_text: 0x64748b,
                control_bg: 0xf8fafc,
                control_hover: 0xe2e8f0,
                control_border: 0xcbd5e1,
                cursor: 0x2563eb,
                selection: 0x2563eb33,
            }
        }
    }
}

pub(crate) fn read_theme_dark() -> bool {
    read_config_string(THEME_FILE, LEGACY_THEME_FILE)
        .is_some_and(|theme| theme.trim().eq_ignore_ascii_case("dark"))
}

pub(crate) fn write_theme(dark: bool) {
    let _ = write_config_string(THEME_FILE, if dark { "dark" } else { "light" });
}
