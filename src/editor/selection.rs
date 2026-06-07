use super::*;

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

    pub(super) fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        let offset = self.clamp_to_boundary(offset);
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        cx.notify();
    }

    pub(super) fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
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

    pub(super) fn select_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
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

    pub(super) fn select_for_mouse_position(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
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

    pub(super) fn select_for_mouse_position_preserving_scroll(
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

    pub(crate) fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    pub(super) fn selection_anchor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.end
        } else {
            self.selected_range.start
        }
    }

    pub(super) fn select_to_range(&mut self, target: Range<usize>, cx: &mut Context<Self>) {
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
}
