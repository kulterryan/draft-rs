use super::*;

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
        Some(self.buffer.slice(range))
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
        if self.buffer.slice(range.clone()) == new_text
            && self.selected_range == replacement_selection
            && !self.selection_reversed
            && self.marked_range.is_none()
            && self.preferred_x.is_none()
        {
            return;
        }

        self.push_undo_for_replacement(&range, new_text);
        self.buffer.replace(range.clone(), new_text);
        self.content_changed();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        self.dirty = true;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        self.document_did_change(cx);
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
        self.buffer.replace(range.clone(), new_text);
        self.content_changed();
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
        self.document_did_change(cx);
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
        let line_index = self
            .last_lines
            .iter()
            .position(|line| range.start == line.start)
            .or_else(|| {
                self.last_lines
                    .iter()
                    .position(|line| range.start > line.start && range.start <= line.end)
            })?;
        let line = self.last_lines.get(line_index)?;
        let line_height = self.line_height();
        let y = bounds.top() + line_height * line.global_visual_index - self.scroll_y;
        let end = range.end.min(line.end).max(line.start);
        Some(Bounds::from_corners(
            point(
                bounds.left()
                    + self.line_number_gutter_width()
                    + x_for_offset(line, range.start, line_height),
                y,
            ),
            point(
                bounds.left()
                    + self.line_number_gutter_width()
                    + x_for_offset(line, end, line_height),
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
