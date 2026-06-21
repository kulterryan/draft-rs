use gpui::{div, prelude::*, px, rgb, Context, Render, Window};

use crate::theme::Theme;

#[expect(
    clippy::too_many_arguments,
    reason = "Footer rendering receives independent status fields from the app state."
)]
pub(crate) fn footer(
    theme: Theme,
    status_name: String,
    full_status_path: Option<String>,
    show_footer_line_number: bool,
    footer_line: String,
    status: String,
    status_detail: Option<String>,
    dirty_label: &'static str,
) -> impl IntoElement {
    div()
        .id("status")
        .flex()
        .flex_row()
        .gap_2()
        .px_2()
        .py_1()
        .border_t_1()
        .border_color(rgb(theme.border))
        .bg(rgb(theme.toolbar_bg))
        .text_color(rgb(theme.muted_text))
        .font_family("Menlo")
        .text_size(px(11.))
        .child(if let Some(full_status_path) = full_status_path {
            div()
                .id("status-path")
                .hover(move |style| style.text_color(rgb(theme.text)))
                .child(status_name)
                .tooltip(move |_, cx| {
                    cx.new(|_| TooltipView {
                        theme,
                        text: full_status_path.clone(),
                    })
                    .into()
                })
                .into_any_element()
        } else {
            div()
                .id("status-path")
                .child(status_name)
                .into_any_element()
        })
        .children(show_footer_line_number.then(|| div().child("|")))
        .children(show_footer_line_number.then(|| div().child(footer_line)))
        .child("|")
        .child(if let Some(status_detail) = status_detail {
            div()
                .id("status-message")
                .hover(move |style| style.text_color(rgb(theme.text)))
                .child(status)
                .tooltip(move |_, cx| {
                    cx.new(|_| TooltipView {
                        theme,
                        text: status_detail.clone(),
                    })
                    .into()
                })
                .into_any_element()
        } else {
            div().id("status-message").child(status).into_any_element()
        })
        .child(div().flex_1())
        .child(div().text_color(rgb(theme.muted_text)).child(dirty_label))
}

struct TooltipView {
    theme: Theme,
    text: String,
}

impl Render for TooltipView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;

        div()
            .px_2()
            .py_1()
            .border_1()
            .border_color(rgb(theme.border))
            .rounded_sm()
            .bg(rgb(theme.control_bg))
            .text_color(rgb(theme.text))
            .font_family("Menlo")
            .text_size(px(11.))
            .child(self.text.clone())
    }
}
