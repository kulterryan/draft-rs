mod titlebar;

use gpui::{
    div, prelude::*, px, rgb, svg, App, MouseButton, MouseDownEvent, Pixels, Point, Window,
};

use crate::theme::Theme;

pub(crate) use titlebar::titlebar;

pub(crate) fn toolbar_button(
    id: &'static str,
    label: &'static str,
    icon: Option<&'static str>,
    theme: Theme,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .py(px(2.))
        .rounded_sm()
        .border_1()
        .border_color(rgb(theme.control_border))
        .bg(rgb(theme.control_bg))
        .text_color(rgb(theme.text))
        .font_family("Menlo")
        .text_size(px(12.))
        .children(icon.map(|icon| icon_element(icon, theme.text, px(14.))))
        .child(label)
        .hover(move |style| style.bg(rgb(theme.control_hover)).cursor_pointer())
        .on_mouse_down(MouseButton::Left, listener)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Menu builder wires many independent GPUI event listeners from the app shell."
)]
pub(crate) fn settings_dropdown(
    theme: Theme,
    dark_mode: bool,
    show_line_numbers: bool,
    show_footer_line_number: bool,
    autosave_edits: bool,
    new_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    open_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    save_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    save_as_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    new_tab_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    close_tab_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    next_tab_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    previous_tab_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    line_numbers_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    footer_line_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    autosave_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    theme_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme_label = if dark_mode { "Light Mode" } else { "Dark Mode" };
    let autosave_label = if autosave_edits {
        "Disable Autosave Edits"
    } else {
        "Enable Autosave Edits"
    };
    div()
        .id("settings-dropdown")
        .flex()
        .flex_col()
        .gap_1()
        .mx_2()
        .mt_1()
        .mb_2()
        .p_2()
        .border_1()
        .border_color(rgb(theme.border))
        .rounded_sm()
        .bg(rgb(theme.toolbar_bg))
        .text_size(px(12.))
        .child(dropdown_label("File", theme))
        .child(dropdown_item(
            "menu-new",
            "New",
            "icons/file.svg",
            theme,
            new_listener,
        ))
        .child(dropdown_item(
            "menu-open",
            "Open",
            "icons/open-folder.svg",
            theme,
            open_listener,
        ))
        .child(dropdown_item(
            "menu-save",
            "Save",
            "icons/save.svg",
            theme,
            save_listener,
        ))
        .child(dropdown_item(
            "menu-save-as",
            "Save As",
            "icons/save-as.svg",
            theme,
            save_as_listener,
        ))
        .child(dropdown_label("Tabs", theme))
        .child(dropdown_item(
            "menu-new-tab",
            "New Tab",
            "icons/tab.svg",
            theme,
            new_tab_listener,
        ))
        .child(dropdown_item(
            "menu-close-tab",
            "Close Tab",
            "icons/close.svg",
            theme,
            close_tab_listener,
        ))
        .child(dropdown_item(
            "menu-next-tab",
            "Next Tab",
            "icons/next.svg",
            theme,
            next_tab_listener,
        ))
        .child(dropdown_item(
            "menu-previous-tab",
            "Previous Tab",
            "icons/previous.svg",
            theme,
            previous_tab_listener,
        ))
        .child(dropdown_label("View", theme))
        .child(dropdown_item(
            "menu-line-numbers",
            format!(
                "{} Line Numbers",
                if show_line_numbers { "Hide" } else { "Show" }
            ),
            "icons/line-numbers.svg",
            theme,
            line_numbers_listener,
        ))
        .child(dropdown_item(
            "menu-footer-line",
            format!(
                "{} Footer Line Number",
                if show_footer_line_number {
                    "Hide"
                } else {
                    "Show"
                }
            ),
            "icons/footer.svg",
            theme,
            footer_line_listener,
        ))
        .child(dropdown_item(
            "menu-autosave-edits",
            autosave_label,
            "icons/autosave.svg",
            theme,
            autosave_listener,
        ))
        .child(dropdown_item(
            "menu-theme",
            theme_label,
            "icons/theme.svg",
            theme,
            theme_listener,
        ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "Context menu builder accepts one callback per editor action."
)]
pub(crate) fn context_menu(
    theme: Theme,
    position: Point<Pixels>,
    undo_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    redo_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    cut_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    copy_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    paste_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    select_all_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    close_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id("editor-context-menu")
        .absolute()
        .left(position.x)
        .top(position.y)
        .w(px(160.))
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .border_1()
        .border_color(rgb(theme.border))
        .rounded_sm()
        .bg(rgb(theme.toolbar_bg))
        .text_size(px(12.))
        .on_mouse_down_out(close_listener)
        .child(context_menu_item(
            "context-undo",
            "Undo",
            theme,
            undo_listener,
        ))
        .child(context_menu_item(
            "context-redo",
            "Redo",
            theme,
            redo_listener,
        ))
        .child(context_menu_item("context-cut", "Cut", theme, cut_listener))
        .child(context_menu_item(
            "context-copy",
            "Copy",
            theme,
            copy_listener,
        ))
        .child(context_menu_item(
            "context-paste",
            "Paste",
            theme,
            paste_listener,
        ))
        .child(context_menu_item(
            "context-select-all",
            "Select All",
            theme,
            select_all_listener,
        ))
}

pub(crate) fn update_banner(
    theme: Theme,
    current_version: String,
    latest_version: String,
    download_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    dismiss_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id("update-banner")
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(rgb(theme.border))
        .bg(rgb(theme.toolbar_bg))
        .text_color(rgb(theme.text))
        .font_family("Menlo")
        .text_size(px(12.))
        .child(div().flex_1().min_w(px(0.)).child(format!(
            "Draft {latest_version} is available. You are running {current_version}."
        )))
        .child(banner_button(
            "download-update",
            "Download Update",
            theme,
            download_listener,
        ))
        .child(banner_button(
            "dismiss-update",
            "Later",
            theme,
            dismiss_listener,
        ))
}

fn dropdown_label(label: &'static str, theme: Theme) -> impl IntoElement {
    div()
        .mt_1()
        .text_color(rgb(theme.muted_text))
        .font_family("Menlo")
        .text_size(px(11.))
        .child(label)
}

fn dropdown_item(
    id: &'static str,
    label: impl Into<String>,
    icon: &'static str,
    theme: Theme,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = label.into();

    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py(px(3.))
        .rounded_sm()
        .bg(rgb(theme.control_bg))
        .text_color(rgb(theme.text))
        .font_family("Menlo")
        .text_size(px(12.))
        .child(icon_element(icon, theme.muted_text, px(14.)))
        .child(label)
        .hover(move |style| style.bg(rgb(theme.control_hover)).cursor_pointer())
        .on_mouse_down(MouseButton::Left, listener)
}

fn context_menu_item(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py(px(4.))
        .rounded_sm()
        .bg(rgb(theme.control_bg))
        .text_color(rgb(theme.text))
        .font_family("Menlo")
        .text_size(px(12.))
        .child(label)
        .hover(move |style| style.bg(rgb(theme.control_hover)).cursor_pointer())
        .on_mouse_down(MouseButton::Left, listener)
}

fn banner_button(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .px_2()
        .py(px(3.))
        .rounded_sm()
        .border_1()
        .border_color(rgb(theme.control_border))
        .bg(rgb(theme.control_bg))
        .text_color(rgb(theme.text))
        .font_family("Menlo")
        .text_size(px(12.))
        .child(label)
        .hover(move |style| style.bg(rgb(theme.control_hover)).cursor_pointer())
        .on_mouse_down(MouseButton::Left, listener)
}

fn icon_element(path: &'static str, color: u32, size: Pixels) -> impl IntoElement {
    svg()
        .path(path)
        .w(size)
        .h(size)
        .text_color(rgb(color))
        .flex_none()
}

#[expect(
    clippy::too_many_arguments,
    reason = "Tab UI needs separate render state plus switch and close callbacks."
)]
pub(crate) fn tab_button(
    idx: usize,
    title: String,
    dirty: bool,
    active: bool,
    shortcut: Option<String>,
    width: Pixels,
    theme: Theme,
    switch_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    close_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let bg = if active {
        theme.editor_bg
    } else {
        theme.control_bg
    };

    div()
        .id(("tab", idx))
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .flex_none()
        .w(width)
        .min_w(px(72.))
        .px_2()
        .py(px(2.))
        .rounded_sm()
        .border_1()
        .border_color(rgb(if active {
            theme.cursor
        } else {
            theme.control_border
        }))
        .bg(rgb(bg))
        .text_color(rgb(theme.text))
        .font_family("Menlo")
        .text_size(px(12.))
        .hover(move |style| style.bg(rgb(theme.control_hover)).cursor_pointer())
        .on_mouse_down(MouseButton::Left, switch_listener)
        .child(div().flex_1().min_w(px(0.)).truncate().child(format!(
            "{}{}",
            title,
            if dirty { "*" } else { "" }
        )))
        .children(shortcut.map(|shortcut| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .px_1()
                .rounded_sm()
                .border_1()
                .border_color(rgb(theme.control_border))
                .text_color(rgb(theme.muted_text))
                .text_size(px(10.))
                .child(icon_element("icons/command.svg", theme.muted_text, px(9.)))
                .child(shortcut)
        }))
        .child(
            div()
                .id(("close-tab", idx))
                .p(px(2.))
                .rounded_sm()
                .text_color(rgb(theme.muted_text))
                .hover(move |style| style.bg(rgb(theme.control_hover)).cursor_pointer())
                .on_mouse_down(MouseButton::Left, close_listener)
                .child(icon_element("icons/close.svg", theme.muted_text, px(10.))),
        )
}
