use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

pub(crate) struct EmbeddedAssets;

const ICONS: &[(&str, &[u8])] = &[
    (
        "icons/autosave.svg",
        include_bytes!("../assets/icons/autosave.svg"),
    ),
    (
        "icons/close.svg",
        include_bytes!("../assets/icons/close.svg"),
    ),
    (
        "icons/command.svg",
        include_bytes!("../assets/icons/command.svg"),
    ),
    ("icons/file.svg", include_bytes!("../assets/icons/file.svg")),
    (
        "icons/footer.svg",
        include_bytes!("../assets/icons/footer.svg"),
    ),
    (
        "icons/line-numbers.svg",
        include_bytes!("../assets/icons/line-numbers.svg"),
    ),
    ("icons/next.svg", include_bytes!("../assets/icons/next.svg")),
    (
        "icons/open-folder.svg",
        include_bytes!("../assets/icons/open-folder.svg"),
    ),
    ("icons/plus.svg", include_bytes!("../assets/icons/plus.svg")),
    (
        "icons/previous.svg",
        include_bytes!("../assets/icons/previous.svg"),
    ),
    (
        "icons/save-as.svg",
        include_bytes!("../assets/icons/save-as.svg"),
    ),
    ("icons/save.svg", include_bytes!("../assets/icons/save.svg")),
    (
        "icons/settings.svg",
        include_bytes!("../assets/icons/settings.svg"),
    ),
    ("icons/tab.svg", include_bytes!("../assets/icons/tab.svg")),
    (
        "icons/theme.svg",
        include_bytes!("../assets/icons/theme.svg"),
    ),
];

impl AssetSource for EmbeddedAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find_map(|(asset_path, bytes)| (*asset_path == path).then_some(Cow::Borrowed(*bytes))))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let prefix = match path {
            "" => "",
            "icons" | "icons/" => "icons/",
            _ => return Ok(Vec::new()),
        };

        Ok(ICONS
            .iter()
            .filter_map(|(asset_path, _)| asset_path.strip_prefix(prefix))
            .map(SharedString::from)
            .collect())
    }
}
