use std::ops::Range;

use gpui::{
    fill, point, prelude::*, px, relative, rgb, rgba, size, App, Bounds, ClipboardItem, Context,
    Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, GlobalElementId, LayoutId,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ScrollWheelEvent,
    SharedString, Style, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, WrappedLine,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    Backspace, Copy, Cut, Delete, Down, DraftApp, End, Enter, Home, Left, Paste, Right, SelectAll,
    SelectLeft, SelectRight, Undo, UndoState, Up,
};

#[derive(Clone)]
pub(crate) struct LineLayoutCache {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) line_start: usize,
    pub(crate) line_end: usize,
    pub(crate) visual_index: usize,
    pub(crate) line: WrappedLine,
}

pub(crate) struct EditorElement {
    app: Entity<DraftApp>,
}

impl EditorElement {
    pub(crate) fn new(app: Entity<DraftApp>) -> Self {
        Self { app }
    }
}

struct PrepaintParagraph {
    line: WrappedLine,
    origin: Point<Pixels>,
}

pub(crate) struct EditorPrepaintState {
    paragraphs: Vec<PrepaintParagraph>,
    lines: Vec<LineLayoutCache>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
    scroll_y: Pixels,
    max_scroll_y: Pixels,
}

impl DraftApp {
    pub(crate) fn reset_selection(&mut self) {
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.preferred_x = None;
    }

    fn replace_selection(&mut self, new_text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, new_text, window, cx);
    }

    fn undo_snapshot(&self) -> UndoState {
        UndoState {
            content: self.content.clone(),
            dirty: self.dirty,
            selected_range: self.selected_range.clone(),
            selection_reversed: self.selection_reversed,
            marked_range: self.marked_range.clone(),
            preferred_x: self.preferred_x,
        }
    }

    fn push_undo_for_replacement(&mut self, range: &Range<usize>, new_text: &str) {
        if self.content.get(range.clone()) != Some(new_text) {
            self.undo_stack.push(self.undo_snapshot());
        }
    }

    pub(crate) fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.undo_stack.pop() else {
            return;
        };

        self.content = state.content;
        self.dirty = state.dirty;
        self.selected_range = state.selected_range;
        self.selection_reversed = state.selection_reversed;
        self.marked_range = state.marked_range;
        self.preferred_x = state.preferred_x;
        self.ensure_cursor_visible();
        cx.notify();
    }

    pub(crate) fn insert_newline(
        &mut self,
        _: &Enter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_selection("\n", window, cx);
    }

    pub(crate) fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx);
        }
        self.replace_selection("", window, cx);
    }

    pub(crate) fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx);
        }
        self.replace_selection("", window, cx);
    }

    pub(crate) fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx);
        }
    }

    pub(crate) fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx);
        }
    }

    pub(crate) fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    pub(crate) fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    pub(crate) fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(-1, false, cx);
    }

    pub(crate) fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(1, false, cx);
    }

    pub(crate) fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self.current_line_range().map_or(0, |line| line.start);
        self.move_to(offset, cx);
    }

    pub(crate) fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self
            .current_line_range()
            .map_or(self.content.len(), |line| line.end);
        self.move_to(offset, cx);
    }

    pub(crate) fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx);
    }

    pub(crate) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_selection(&text, window, cx);
        }
    }

    pub(crate) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    pub(crate) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_selection("", window, cx);
        }
    }

    pub(crate) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.is_selecting = true;
        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), cx);
        }
    }

    pub(crate) fn on_mouse_up(
        &mut self,
        _: &MouseUpEvent,
        _window: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.is_selecting = false;
    }

    pub(crate) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        }
    }

    pub(crate) fn on_scroll_wheel(
        &mut self,
        event: &ScrollWheelEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta_y = event.delta.pixel_delta(self.line_height()).y;
        let scroll_y = (self.scroll_y - delta_y).max(px(0.)).min(self.max_scroll_y);
        if scroll_y != self.scroll_y {
            self.scroll_y = scroll_y;
            cx.notify();
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        let offset = self.clamp_to_boundary(offset);
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        let offset = self.clamp_to_boundary(offset);
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        self.preferred_x = None;
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn ensure_cursor_visible(&mut self) {
        let (Some(bounds), false) = (self.last_bounds.as_ref(), self.last_lines.is_empty()) else {
            return;
        };

        let line_height = self.line_height();
        let line_index = self.line_index_for_offset(self.cursor_offset());
        let line_top = line_height * line_index;
        let line_bottom = line_top + line_height;
        let viewport_bottom = self.scroll_y + bounds.size.height;

        if line_top < self.scroll_y {
            self.scroll_y = line_top.max(px(0.));
        } else if line_bottom > viewport_bottom {
            self.scroll_y = (line_bottom - bounds.size.height).max(px(0.));
        }
        self.scroll_y = self.scroll_y.min(self.max_scroll_y);
    }

    fn move_vertical(&mut self, direction: isize, selecting: bool, cx: &mut Context<Self>) {
        if self.last_lines.is_empty() {
            return;
        }

        let cursor = self.cursor_offset();
        let line_index = self.line_index_for_offset(cursor);
        let target_index = if direction < 0 {
            line_index.saturating_sub(1)
        } else {
            (line_index + 1).min(self.last_lines.len().saturating_sub(1))
        };

        if target_index == line_index {
            return;
        }

        let current_line = &self.last_lines[line_index];
        let line_height = self.line_height();
        let x = self
            .preferred_x
            .unwrap_or_else(|| x_for_offset(current_line, cursor, line_height));
        let target_line = &self.last_lines[target_index];
        let offset = offset_for_visual_x(target_line, x, line_height);
        self.preferred_x = Some(x);

        if selecting {
            self.select_to(offset, cx);
            self.preferred_x = Some(x);
        } else {
            self.move_to(offset, cx);
            self.preferred_x = Some(x);
        }
    }

    pub(crate) fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn current_line_range(&self) -> Option<&LineLayoutCache> {
        self.last_lines
            .get(self.line_index_for_offset(self.cursor_offset()))
    }

    fn line_index_for_offset(&self, offset: usize) -> usize {
        if let Some(index) = self.last_lines.iter().position(|line| offset == line.start) {
            return index;
        }

        self.last_lines
            .iter()
            .position(|line| offset > line.start && offset <= line.end)
            .unwrap_or_else(|| self.last_lines.len().saturating_sub(1))
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), false) = (self.last_bounds.as_ref(), self.last_lines.is_empty()) else {
            return 0;
        };

        let line_height = self.line_height();
        let local_y = (position.y - bounds.top())
            .max(px(0.))
            .min(bounds.size.height)
            + self.scroll_y;
        let line_index =
            ((local_y / line_height) as usize).min(self.last_lines.len().saturating_sub(1));

        let line = &self.last_lines[line_index];
        let x = (position.x - bounds.left()).max(px(0.));
        offset_for_visual_x(line, x, line_height)
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    fn clamp_to_boundary(&self, offset: usize) -> usize {
        if offset >= self.content.len() || self.content.is_char_boundary(offset) {
            offset.min(self.content.len())
        } else {
            self.previous_boundary(offset)
        }
    }

    pub(crate) fn line_height(&self) -> Pixels {
        px(22.)
    }
}

impl EntityInputHandler for DraftApp {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let replacement_selection = range.start + new_text.len()..range.start + new_text.len();
        if self.content.get(range.clone()) == Some(new_text)
            && self.selected_range == replacement_selection
            && !self.selection_reversed
            && self.marked_range.is_none()
            && self.preferred_x.is_none()
        {
            return;
        }

        self.push_undo_for_replacement(&range, new_text);
        self.content =
            self.content[0..range.start].to_owned() + new_text + &self.content[range.end..];
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        self.dirty = true;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.push_undo_for_replacement(&range, new_text);
        self.content =
            self.content[0..range.start].to_owned() + new_text + &self.content[range.end..];
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .map(|new_range| new_range.start + range.start..new_range.end + range.start)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.dirty = true;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let line_index = self.line_index_for_offset(range.start);
        let line = self.last_lines.get(line_index)?;
        let line_height = self.line_height();
        let y = bounds.top() + line_height * line_index - self.scroll_y;
        let end = range.end.min(line.end).max(line.start);
        Some(Bounds::from_corners(
            point(
                bounds.left() + x_for_offset(line, range.start, line_height),
                y,
            ),
            point(
                bounds.left() + x_for_offset(line, end, line_height),
                y + line_height,
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.offset_to_utf16(self.index_for_mouse_position(point)))
    }
}

impl IntoElement for EditorElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for EditorElement {
    type RequestLayoutState = ();
    type PrepaintState = EditorPrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let app = self.app.read(cx);
        let theme = app.theme();
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = app.line_height();
        let text_color = style.color;
        let wrap_width = if bounds.size.width > px(1.) {
            bounds.size.width
        } else {
            px(1.)
        };
        let mut paragraphs = Vec::new();
        let mut lines = Vec::new();
        let mut selections = Vec::new();
        let mut cursor = None;
        let mut visual_line_index = 0;

        for range in line_ranges(&app.content) {
            let line_text: SharedString = app.content[range.clone()].to_string().into();
            let base_run = TextRun {
                len: line_text.len(),
                font: style.font(),
                color: text_color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let runs = marked_runs(&base_run, &app.marked_range, &range);
            let wrapped_lines = match window.text_system().shape_text(
                line_text,
                font_size,
                &runs,
                Some(wrap_width),
                None,
            ) {
                Ok(wrapped_lines) => wrapped_lines,
                Err(error) => {
                    eprintln!("failed to shape editor text: {error}");
                    lines.push(LineLayoutCache {
                        start: range.start,
                        end: range.end,
                        line_start: range.start,
                        line_end: range.end,
                        visual_index: 0,
                        line: WrappedLine::default(),
                    });
                    visual_line_index += 1;
                    continue;
                }
            };

            for wrapped in wrapped_lines {
                let paragraph_origin = point(
                    bounds.left(),
                    bounds.top() + line_height * visual_line_index,
                );
                for (visual_index, visual_range) in
                    visual_ranges(&wrapped, range.start).into_iter().enumerate()
                {
                    lines.push(LineLayoutCache {
                        start: visual_range.start,
                        end: visual_range.end,
                        line_start: range.start,
                        line_end: range.end,
                        visual_index,
                        line: wrapped.clone(),
                    });
                    visual_line_index += 1;
                }
                paragraphs.push(PrepaintParagraph {
                    line: wrapped,
                    origin: paragraph_origin,
                });
            }
        }

        let content_height = line_height * lines.len().max(1);
        let max_scroll_y = (content_height - bounds.size.height).max(px(0.));
        let scroll_y = app.scroll_y.max(px(0.)).min(max_scroll_y);
        for paragraph in &mut paragraphs {
            paragraph.origin.y -= scroll_y;
        }

        for (line_index, line) in lines.iter().enumerate() {
            let y = bounds.top() + line_height * line_index - scroll_y;
            let line_bounds = Bounds::new(
                point(bounds.left(), y),
                size(bounds.size.width, line_height),
            );
            let visible_top = line_bounds.top().max(bounds.top());
            let visible_bottom = line_bounds.bottom().min(bounds.bottom());
            let line_is_visible = visible_top < visible_bottom;

            if line_is_visible && !app.selected_range.is_empty() {
                let start = app.selected_range.start.max(line.start);
                let end = app.selected_range.end.min(line.end);
                let includes_newline = line.end == line.line_end
                    && selection_includes_newline(
                        &app.selected_range,
                        &(line.line_start..line.line_end),
                    );
                if start < end || includes_newline {
                    let left = x_for_offset(line, start, line_height);
                    let mut right =
                        x_for_offset(line, if end > start { end } else { line.end }, line_height);
                    if includes_newline {
                        right += px(6.);
                    } else {
                        right = right.max(left + px(6.));
                    }
                    selections.push(fill(
                        Bounds::from_corners(
                            point(bounds.left() + left, visible_top),
                            point(bounds.left() + right, visible_bottom),
                        ),
                        rgba(theme.selection),
                    ));
                }
            }

            let cursor_offset = app.cursor_offset();
            if line_is_visible
                && cursor.is_none()
                && line_index == visual_index_for_offset(&lines, cursor_offset)
            {
                let x = x_for_offset(line, cursor_offset, line_height);
                cursor = Some(fill(
                    Bounds::from_corners(
                        point(bounds.left() + x, visible_top),
                        point(bounds.left() + x + px(2.), visible_bottom),
                    ),
                    rgb(theme.cursor),
                ));
            }
        }

        EditorPrepaintState {
            paragraphs,
            lines,
            cursor,
            selections,
            scroll_y,
            max_scroll_y,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (focus_handle, line_height) = {
            let app = self.app.read(cx);
            (app.focus_handle.clone(), app.line_height())
        };
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.app.clone()),
            cx,
        );

        for selection in prepaint.selections.drain(..) {
            window.paint_quad(selection);
        }

        for line in &prepaint.paragraphs {
            line.line
                .paint(
                    line.origin,
                    line_height,
                    TextAlign::default(),
                    Some(bounds),
                    window,
                    cx,
                )
                .unwrap();
        }

        if focus_handle.is_focused(window) {
            if let Some(cursor) = prepaint.cursor.take() {
                window.paint_quad(cursor);
            }
        }

        let cache = prepaint.lines.clone();
        let scroll_y = prepaint.scroll_y;
        let max_scroll_y = prepaint.max_scroll_y;
        self.app.update(cx, |app, _cx| {
            app.last_bounds = Some(bounds);
            app.last_lines = cache;
            app.scroll_y = scroll_y;
            app.max_scroll_y = max_scroll_y;
        });
    }
}

fn line_ranges(content: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for line in content.split('\n') {
        let end = start + line.len();
        ranges.push(start..end);
        start = end + 1;
    }
    if ranges.is_empty() {
        ranges.push(0..0);
    }
    ranges
}

fn visual_ranges(line: &WrappedLine, start_offset: usize) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for boundary in line.wrap_boundaries() {
        let end = line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index;
        ranges.push(start_offset + start..start_offset + end);
        start = end;
    }
    ranges.push(start_offset + start..start_offset + line.len());
    ranges
}

fn visual_index_for_offset(lines: &[LineLayoutCache], offset: usize) -> usize {
    if let Some(index) = lines.iter().position(|line| offset == line.start) {
        return index;
    }

    lines
        .iter()
        .position(|line| offset > line.start && offset <= line.end)
        .unwrap_or_else(|| lines.len().saturating_sub(1))
}

fn x_for_offset(line: &LineLayoutCache, offset: usize, line_height: Pixels) -> Pixels {
    let offset = offset
        .clamp(line.start, line.end)
        .saturating_sub(line.line_start);
    let row_start = line.start.saturating_sub(line.line_start);
    if offset == row_start && line.visual_index > 0 {
        return px(0.);
    }

    line.line
        .position_for_index(offset, line_height)
        .map(|position| position.x)
        .unwrap_or(px(0.))
}

fn offset_for_visual_x(line: &LineLayoutCache, x: Pixels, line_height: Pixels) -> usize {
    let y = line_height * line.visual_index;
    let relative = line
        .line
        .closest_index_for_position(point(x, y), line_height)
        .unwrap_or_else(|index| index);
    line.line_start + relative
}

fn marked_runs(
    base_run: &TextRun,
    marked_range: &Option<Range<usize>>,
    line_range: &Range<usize>,
) -> Vec<TextRun> {
    let Some(marked_range) = marked_range else {
        return if base_run.len > 0 {
            vec![base_run.clone()]
        } else {
            Vec::new()
        };
    };

    let start = marked_range.start.max(line_range.start);
    let end = marked_range.end.min(line_range.end);
    if start >= end {
        return if base_run.len > 0 {
            vec![base_run.clone()]
        } else {
            Vec::new()
        };
    }

    vec![
        TextRun {
            len: start - line_range.start,
            ..base_run.clone()
        },
        TextRun {
            len: end - start,
            underline: Some(UnderlineStyle {
                color: Some(base_run.color),
                thickness: px(1.0),
                wavy: false,
            }),
            ..base_run.clone()
        },
        TextRun {
            len: line_range.end - end,
            ..base_run.clone()
        },
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect()
}

fn selection_includes_newline(selection: &Range<usize>, line: &Range<usize>) -> bool {
    selection.start <= line.end && selection.end > line.end
}
