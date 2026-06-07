use std::{ops::Range, time::Duration};

use gpui::{
    fill, point, prelude::*, px, relative, rgb, rgba, size, App, Bounds, ClipboardItem, Context,
    Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, GlobalElementId, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    ScrollWheelEvent, SharedString, Style, TextAlign, TextRun, Timer, UTF16Selection,
    UnderlineStyle, Window, WrappedLine,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    Backspace, Copy, Cut, Delete, Down, DraftApp, End, Enter, Home, Left, Paste, Right,
    ScrollbarDragState, SelectAll, SelectLeft, SelectRight, Undo, UndoState, Up,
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DragSelectionMode {
    Character,
    Word,
    Paragraph,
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
    scrollbar_track: Option<PaintQuad>,
    scrollbar_thumb: Option<PaintQuad>,
    scroll_y: Pixels,
    max_scroll_y: Pixels,
}

struct ScrollbarGeometry {
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
}

impl DraftApp {
    pub(crate) fn reset_selection(&mut self) {
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.is_selecting = false;
        self.mouse_drag_position = None;
        self.mouse_autoscroll_active = false;
        self.mouse_autoscroll_generation = self.mouse_autoscroll_generation.wrapping_add(1);
        self.drag_selection_mode = DragSelectionMode::Character;
        self.drag_anchor_range = None;
        self.preferred_x = None;
        self.scrollbar_drag = None;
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
        if self.handle_scrollbar_mouse_down(event, cx) {
            return;
        }

        self.is_selecting = true;
        self.mouse_drag_position = Some(event.position);
        self.drag_selection_mode = DragSelectionMode::Character;
        self.drag_anchor_range = None;
        self.marked_range = None;
        let offset = self.index_for_mouse_position(event.position);
        if event.click_count >= 3 {
            let range = self.paragraph_range_at(offset);
            self.drag_selection_mode = DragSelectionMode::Paragraph;
            if event.modifiers.shift {
                let anchor = self.selection_anchor_offset();
                self.drag_anchor_range = Some(anchor..anchor);
                self.select_to_range(range, cx);
            } else {
                self.drag_anchor_range = Some(range.clone());
                self.select_range(range, cx);
            }
        } else if event.click_count == 2 {
            let range = self.word_range_at(offset);
            self.drag_selection_mode = DragSelectionMode::Word;
            if event.modifiers.shift {
                let anchor = self.selection_anchor_offset();
                self.drag_anchor_range = Some(anchor..anchor);
                self.select_to_range(range, cx);
            } else {
                self.drag_anchor_range = Some(range.clone());
                self.select_range(range, cx);
            }
        } else if event.modifiers.shift {
            self.select_to(offset, cx);
        } else {
            self.move_to(offset, cx);
        }
    }

    pub(crate) fn on_mouse_up(
        &mut self,
        _: &MouseUpEvent,
        _window: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.is_selecting = false;
        self.mouse_drag_position = None;
        self.mouse_autoscroll_active = false;
        self.mouse_autoscroll_generation = self.mouse_autoscroll_generation.wrapping_add(1);
        self.drag_selection_mode = DragSelectionMode::Character;
        self.drag_anchor_range = None;
        self.scrollbar_drag = None;
    }

    pub(crate) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scrollbar_drag.is_some() {
            self.drag_scrollbar_thumb(event.position.y, cx);
            return;
        }

        if self.is_selecting {
            self.mouse_drag_position = Some(event.position);
            if self.autoscroll_for_mouse_position(event.position, cx) {
                let scroll_y = self.scroll_y;
                self.select_for_mouse_position_preserving_scroll(event.position, scroll_y, cx);
            } else {
                self.select_for_mouse_position(event.position, cx);
            }
            self.start_mouse_autoscroll(cx);
        }
    }

    fn handle_scrollbar_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if event.button != MouseButton::Left {
            return false;
        }

        let Some(geometry) = self.scrollbar_geometry() else {
            return false;
        };
        if !point_in_bounds(event.position, geometry.track) {
            return false;
        }

        cx.stop_propagation();
        self.is_selecting = false;
        self.mouse_drag_position = None;
        self.cancel_mouse_autoscroll();
        self.drag_selection_mode = DragSelectionMode::Character;
        self.drag_anchor_range = None;

        if point_in_bounds(event.position, geometry.thumb) {
            self.scrollbar_drag = Some(ScrollbarDragState {
                thumb_offset_y: event.position.y - geometry.thumb.top(),
            });
        } else {
            let page = self
                .last_bounds
                .as_ref()
                .map(|bounds| (bounds.size.height - self.line_height()).max(self.line_height()))
                .unwrap_or_else(|| self.line_height());
            let scroll_y = if event.position.y < geometry.thumb.top() {
                self.scroll_y - page
            } else {
                self.scroll_y + page
            }
            .max(px(0.))
            .min(self.max_scroll_y);
            if scroll_y != self.scroll_y {
                self.scroll_y = scroll_y;
                cx.notify();
            }
        }

        true
    }

    fn drag_scrollbar_thumb(&mut self, mouse_y: Pixels, cx: &mut Context<Self>) {
        let (Some(geometry), Some(drag)) =
            (self.scrollbar_geometry(), self.scrollbar_drag.as_ref())
        else {
            self.scrollbar_drag = None;
            return;
        };

        let travel = (geometry.track.size.height - geometry.thumb.size.height).max(px(0.));
        if travel <= px(0.) {
            return;
        }

        let thumb_top = (mouse_y - drag.thumb_offset_y)
            .max(geometry.track.top())
            .min(geometry.track.bottom() - geometry.thumb.size.height);
        let scroll_y = (self.max_scroll_y * ((thumb_top - geometry.track.top()) / travel))
            .max(px(0.))
            .min(self.max_scroll_y);

        if scroll_y != self.scroll_y {
            self.scroll_y = scroll_y;
            cx.notify();
        }
    }

    fn scrollbar_geometry(&self) -> Option<ScrollbarGeometry> {
        let bounds = *self.last_bounds.as_ref()?;
        scrollbar_geometry(bounds, self.scroll_y, self.max_scroll_y)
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

    fn select_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        self.set_selected_range(range, false, cx);
    }

    fn set_selected_range(&mut self, range: Range<usize>, reversed: bool, cx: &mut Context<Self>) {
        let start = self.clamp_to_boundary(range.start);
        let end = self.clamp_to_boundary(range.end).max(start);
        self.selected_range = start..end;
        self.selection_reversed = reversed && start < end;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        cx.notify();
    }

    fn select_granular_range(
        &mut self,
        target: Range<usize>,
        offset: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(anchor) = self.drag_anchor_range.clone() else {
            self.select_to(offset, cx);
            return;
        };

        let range = if offset < anchor.start {
            target.start..anchor.end
        } else {
            anchor.start..target.end
        };
        self.set_selected_range(range, offset < anchor.start, cx);
    }

    fn select_for_mouse_position(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let offset = self.index_for_mouse_position(position);
        match self.drag_selection_mode {
            DragSelectionMode::Character => self.select_to(offset, cx),
            DragSelectionMode::Word => {
                let target = self.word_range_at(offset);
                self.select_granular_range(target, offset, cx);
            }
            DragSelectionMode::Paragraph => {
                let target = self.paragraph_range_at(offset);
                self.select_granular_range(target, offset, cx);
            }
        }
    }

    fn select_for_mouse_position_preserving_scroll(
        &mut self,
        position: Point<Pixels>,
        scroll_y: Pixels,
        cx: &mut Context<Self>,
    ) {
        self.select_for_mouse_position(position, cx);
        if self.scroll_y != scroll_y {
            self.scroll_y = scroll_y;
            cx.notify();
        }
    }

    fn cancel_mouse_autoscroll(&mut self) {
        if self.mouse_autoscroll_active {
            self.mouse_autoscroll_active = false;
            self.mouse_autoscroll_generation = self.mouse_autoscroll_generation.wrapping_add(1);
        }
    }

    fn start_mouse_autoscroll(&mut self, cx: &mut Context<Self>) {
        if self.mouse_autoscroll_active || !self.should_autoscroll_mouse_drag() {
            return;
        }

        self.mouse_autoscroll_active = true;
        self.mouse_autoscroll_generation = self.mouse_autoscroll_generation.wrapping_add(1);
        let generation = self.mouse_autoscroll_generation;
        cx.spawn(async move |app, cx| loop {
            Timer::after(Duration::from_millis(50)).await;
            let should_continue = app
                .update(cx, |app, cx| app.autoscroll_mouse_drag(generation, cx))
                .unwrap_or(false);
            if !should_continue {
                break;
            }
        })
        .detach();
    }

    fn autoscroll_mouse_drag(&mut self, generation: u64, cx: &mut Context<Self>) -> bool {
        if generation != self.mouse_autoscroll_generation {
            return false;
        }

        let Some(position) = self.mouse_drag_position else {
            self.mouse_autoscroll_active = false;
            return false;
        };

        if !self.is_selecting || !self.should_autoscroll_mouse_drag() {
            self.mouse_autoscroll_active = false;
            return false;
        }

        if self.autoscroll_for_mouse_position(position, cx) {
            let scroll_y = self.scroll_y;
            self.select_for_mouse_position_preserving_scroll(position, scroll_y, cx);
        }

        if self.should_autoscroll_mouse_drag() {
            true
        } else {
            self.mouse_autoscroll_active = false;
            false
        }
    }

    fn should_autoscroll_mouse_drag(&self) -> bool {
        let (Some(bounds), Some(position)) = (self.last_bounds.as_ref(), self.mouse_drag_position)
        else {
            return false;
        };

        (position.y < bounds.top() && self.scroll_y > px(0.))
            || (position.y > bounds.bottom() && self.scroll_y < self.max_scroll_y)
    }

    fn autoscroll_for_mouse_position(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(bounds) = self.last_bounds.as_ref() else {
            return false;
        };

        let scroll_y = if position.y < bounds.top() {
            self.scroll_y - self.line_height()
        } else if position.y > bounds.bottom() {
            self.scroll_y + self.line_height()
        } else {
            self.scroll_y
        }
        .max(px(0.))
        .min(self.max_scroll_y);

        if scroll_y == self.scroll_y {
            return false;
        }

        self.scroll_y = scroll_y;
        cx.notify();
        true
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

    fn selection_anchor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.end
        } else {
            self.selected_range.start
        }
    }

    fn select_to_range(&mut self, target: Range<usize>, cx: &mut Context<Self>) {
        let anchor = self.selection_anchor_offset();
        let (range, reversed) = if target.end <= anchor {
            (target.start..anchor, true)
        } else if target.start >= anchor {
            (anchor..target.end, false)
        } else {
            (target, self.selection_reversed)
        };
        self.set_selected_range(range, reversed, cx);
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
        let right_padding = if self.max_scroll_y > px(0.)
            && bounds.size.width > scrollbar_reserved_width() + px(1.)
        {
            scrollbar_reserved_width()
        } else {
            px(0.)
        };
        let max_x = (bounds.size.width - right_padding).max(px(0.));
        let x = (position.x - bounds.left()).max(px(0.)).min(max_x);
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

    fn word_range_at(&self, offset: usize) -> Range<usize> {
        let offset = self.clamp_to_boundary(offset);
        let Some((mut start, ch)) = self.word_char_at(offset) else {
            return offset..offset;
        };
        let class = WordCharClass::of(ch);

        while let Some((idx, ch)) = self.content[..start].char_indices().next_back() {
            if WordCharClass::of(ch) != class {
                break;
            }
            start = idx;
        }

        let mut end = start;
        while let Some(ch) = self.content[end..].chars().next() {
            if WordCharClass::of(ch) != class {
                break;
            }
            end += ch.len_utf8();
        }

        start..end
    }

    fn word_char_at(&self, offset: usize) -> Option<(usize, char)> {
        let next = self.content[offset..].chars().next();
        let previous = self.content[..offset].char_indices().next_back();

        match (previous, next) {
            (_, Some(ch)) if offset == 0 => Some((offset, ch)),
            (Some((idx, prev)), None) => Some((idx, prev)),
            (Some((idx, prev)), Some(ch)) => {
                let next_class = WordCharClass::of(ch);
                let previous_class = WordCharClass::of(prev);
                if next_class == WordCharClass::Whitespace
                    && previous_class != WordCharClass::Whitespace
                {
                    Some((idx, prev))
                } else {
                    Some((offset, ch))
                }
            }
            (_, Some(ch)) => Some((offset, ch)),
            _ => None,
        }
    }

    fn paragraph_range_at(&self, offset: usize) -> Range<usize> {
        let lines = line_ranges(&self.content);
        let offset = self.clamp_to_boundary(offset);
        let mut line_index = lines
            .iter()
            .position(|line| offset >= line.start && offset <= line.end)
            .unwrap_or_else(|| lines.len().saturating_sub(1));

        if lines[line_index].is_empty()
            && lines[line_index].start == self.content.len()
            && line_index > 0
            && !self.content[lines[line_index - 1].clone()]
                .trim()
                .is_empty()
        {
            line_index -= 1;
        }

        if self.content[lines[line_index].clone()].trim().is_empty() {
            return lines[line_index].start
                ..line_end_with_newline(&lines[line_index], &self.content);
        }

        let mut start_line = line_index;
        while start_line > 0
            && !self.content[lines[start_line - 1].clone()]
                .trim()
                .is_empty()
        {
            start_line -= 1;
        }

        let mut end_line = line_index;
        while end_line + 1 < lines.len()
            && !self.content[lines[end_line + 1].clone()].trim().is_empty()
        {
            end_line += 1;
        }

        lines[start_line].start..line_end_with_newline(&lines[end_line], &self.content)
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
        let shape_lines = |wrap_width: Pixels, window: &mut Window| {
            let mut paragraphs = Vec::new();
            let mut lines = Vec::new();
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

            (paragraphs, lines)
        };

        let full_wrap_width = bounds.size.width.max(px(1.));
        let (mut paragraphs, mut lines) = shape_lines(full_wrap_width, window);
        let content_height = line_height * lines.len().max(1);
        let mut max_scroll_y = (content_height - bounds.size.height).max(px(0.));
        if max_scroll_y > px(0.) && bounds.size.width > scrollbar_reserved_width() + px(1.) {
            let reserved_wrap_width = bounds.size.width - scrollbar_reserved_width();
            (paragraphs, lines) = shape_lines(reserved_wrap_width, window);
            let content_height = line_height * lines.len().max(1);
            max_scroll_y = (content_height - bounds.size.height).max(px(0.));
        }

        let mut selections = Vec::new();
        let mut cursor = None;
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
            scrollbar_track: scrollbar_geometry(bounds, scroll_y, max_scroll_y)
                .map(|geometry| fill(geometry.track, rgb(theme.control_bg))),
            scrollbar_thumb: scrollbar_geometry(bounds, scroll_y, max_scroll_y)
                .map(|geometry| fill(geometry.thumb, rgb(theme.control_border))),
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

        if let Some(track) = prepaint.scrollbar_track.take() {
            window.paint_quad(track);
        }
        if let Some(thumb) = prepaint.scrollbar_thumb.take() {
            window.paint_quad(thumb);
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

fn scrollbar_reserved_width() -> Pixels {
    px(14.)
}

fn scrollbar_geometry(
    bounds: Bounds<Pixels>,
    scroll_y: Pixels,
    max_scroll_y: Pixels,
) -> Option<ScrollbarGeometry> {
    if max_scroll_y <= px(0.) || bounds.size.height <= px(0.) {
        return None;
    }

    let margin = px(2.);
    let width = px(8.);
    let right = bounds.right() - margin;
    let track = Bounds::from_corners(
        point(right - width, bounds.top() + margin),
        point(right, bounds.bottom() - margin),
    );
    if track.size.height <= px(0.) {
        return None;
    }

    let content_height = bounds.size.height + max_scroll_y;
    let thumb_height = (track.size.height * (bounds.size.height / content_height))
        .max(px(24.))
        .min(track.size.height);
    let travel = (track.size.height - thumb_height).max(px(0.));
    let thumb_top = track.top()
        + if travel > px(0.) {
            travel * (scroll_y / max_scroll_y)
        } else {
            px(0.)
        };

    Some(ScrollbarGeometry {
        track,
        thumb: Bounds::new(
            point(track.left(), thumb_top),
            size(track.size.width, thumb_height),
        ),
    })
}

fn point_in_bounds(point: Point<Pixels>, bounds: Bounds<Pixels>) -> bool {
    point.x >= bounds.left()
        && point.x <= bounds.right()
        && point.y >= bounds.top()
        && point.y <= bounds.bottom()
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum WordCharClass {
    Word,
    Whitespace,
    Punctuation,
}

impl WordCharClass {
    fn of(ch: char) -> Self {
        if ch.is_alphanumeric() || ch == '_' {
            Self::Word
        } else if ch.is_whitespace() {
            Self::Whitespace
        } else {
            Self::Punctuation
        }
    }
}

fn line_end_with_newline(line: &Range<usize>, content: &str) -> usize {
    if line.end < content.len() && content[line.end..].starts_with('\n') {
        line.end + 1
    } else {
        line.end
    }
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
