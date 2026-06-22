use super::*;

impl DraftApp {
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

    pub(crate) fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(-1, true, cx);
    }

    pub(crate) fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(1, true, cx);
    }

    pub(crate) fn page_up(&mut self, _: &PageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(-self.page_line_count(), false, cx);
    }

    pub(crate) fn page_down(&mut self, _: &PageDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(self.page_line_count(), false, cx);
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

    pub(crate) fn document_start(
        &mut self,
        _: &DocumentStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(0, cx);
    }

    pub(crate) fn document_end(&mut self, _: &DocumentEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }

    pub(crate) fn select_document_start(
        &mut self,
        _: &SelectDocumentStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(0, cx);
    }

    pub(crate) fn select_document_end(
        &mut self,
        _: &SelectDocumentEnd,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.content.len(), cx);
    }

    pub(crate) fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx);
    }

    pub(crate) fn ensure_cursor_visible(&mut self) {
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
        let line_delta = direction.unsigned_abs();
        let target_index = if direction < 0 {
            line_index.saturating_sub(line_delta)
        } else {
            (line_index + line_delta).min(self.last_lines.len().saturating_sub(1))
        };

        let current_line = &self.last_lines[line_index];
        let line_height = self.line_height();
        let x = self
            .preferred_x
            .unwrap_or_else(|| x_for_offset(current_line, cursor, line_height));
        let offset = if target_index == line_index {
            if direction < 0 {
                0
            } else {
                self.content.len()
            }
        } else {
            let target_line = &self.last_lines[target_index];
            offset_for_visual_x(target_line, x, line_height)
        };
        self.preferred_x = Some(x);

        if selecting {
            self.select_to(offset, cx);
            self.preferred_x = Some(x);
        } else {
            self.move_to(offset, cx);
            self.preferred_x = Some(x);
        }
    }

    fn current_line_range(&self) -> Option<&LineLayoutCache> {
        self.last_lines
            .get(self.line_index_for_offset(self.cursor_offset()))
    }

    fn page_line_count(&self) -> isize {
        self.last_bounds
            .as_ref()
            .map(|bounds| (bounds.size.height / self.line_height()) as isize)
            .unwrap_or(1)
            .max(1)
    }

    pub(super) fn line_index_for_offset(&self, offset: usize) -> usize {
        if let Some(index) = self.last_lines.iter().position(|line| offset == line.start) {
            return index;
        }

        self.last_lines
            .iter()
            .position(|line| offset > line.start && offset <= line.end)
            .unwrap_or_else(|| self.last_lines.len().saturating_sub(1))
    }

    pub(super) fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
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
        let gutter_width = self.line_number_gutter_width();
        let right_padding = if self.max_scroll_y > px(0.)
            && bounds.size.width > gutter_width + scrollbar_reserved_width() + px(1.)
        {
            scrollbar_reserved_width()
        } else {
            px(0.)
        };
        let max_x = (bounds.size.width - gutter_width - right_padding).max(px(0.));
        let x = (position.x - bounds.left() - gutter_width)
            .max(px(0.))
            .min(max_x);
        offset_for_visual_x(line, x, line_height)
    }
}
