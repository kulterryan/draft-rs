use gpui::{
    div, prelude::*, px, rgb, rgba, svg, AnyElement, App, ClickEvent, InteractiveElement,
    MouseButton, MouseDownEvent, StatefulInteractiveElement, Window, WindowControlArea,
};

use crate::theme::Theme;

pub(crate) fn titlebar(
    title_label: String,
    theme: Theme,
    settings_dropdown: Option<AnyElement>,
    settings_listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let titlebar_double_click: fn(&ClickEvent, &mut Window, &mut App) = |event, window, _| {
        if event.click_count() == 2 {
            window.titlebar_double_click();
        }
    };

    div()
        .id("titlebar-region")
        .child(
            div()
                .id("titlebar")
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .pt_2()
                .pb_2()
                .pl_20()
                .pr_2()
                .border_b_1()
                .border_color(rgba(theme.glass_border))
                .bg(rgba(theme.toolbar_glass_bg))
                .text_size(px(12.))
                .child(
                    div()
                        .id("titlebar-left-drag-region")
                        .flex_1()
                        .h(px(24.))
                        .window_control_area(WindowControlArea::Drag)
                        .on_click(titlebar_double_click),
                )
                .child(
                    div()
                        .id("titlebar-title-drag-region")
                        .h(px(24.))
                        .font_family("Menlo")
                        .text_size(px(13.))
                        .text_color(rgb(theme.text))
                        .window_control_area(WindowControlArea::Drag)
                        .on_click(titlebar_double_click)
                        .child(title_label),
                )
                .child(
                    div()
                        .id("titlebar-right-drag-region")
                        .flex_1()
                        .h(px(24.))
                        .window_control_area(WindowControlArea::Drag)
                        .on_click(titlebar_double_click),
                )
                .child(
                    div()
                        .id("settings")
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(theme.text))
                        .child(
                            svg()
                                .path("icons/settings.svg")
                                .w(px(14.))
                                .h(px(14.))
                                .text_color(rgb(theme.text))
                                .flex_none(),
                        )
                        .hover(move |style| style.text_color(rgb(theme.text)).cursor_pointer())
                        .on_mouse_down(MouseButton::Left, settings_listener),
                ),
        )
        .children(settings_dropdown)
}
