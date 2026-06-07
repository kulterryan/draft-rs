use std::path::PathBuf;

#[derive(Clone, Copy)]
pub(crate) struct Theme {
    pub(crate) root_bg: u32,
    pub(crate) toolbar_bg: u32,
    pub(crate) editor_outer_bg: u32,
    pub(crate) editor_bg: u32,
    pub(crate) border: u32,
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
                root_bg: 0xf7f5ef,
                toolbar_bg: 0xfffcf4,
                editor_outer_bg: 0xf2efe7,
                editor_bg: 0xffffff,
                border: 0xd7d2c6,
                text: 0x1f2933,
                muted_text: 0x5f6c7b,
                control_bg: 0xf3eadb,
                control_hover: 0xe7dcc9,
                control_border: 0xc9bda9,
                cursor: 0x1f6feb,
                selection: 0x3366cc55,
            }
        }
    }
}

fn theme_file() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| PathBuf::from(home).join(".better-notes-theme"))
}

pub(crate) fn read_theme_dark() -> bool {
    theme_file()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|theme| theme.trim().eq_ignore_ascii_case("dark"))
}

pub(crate) fn write_theme(dark: bool) {
    if let Some(theme_file) = theme_file() {
        let _ = std::fs::write(theme_file, if dark { "dark" } else { "light" });
    }
}
