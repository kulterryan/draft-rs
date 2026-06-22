use super::*;

#[derive(PartialEq)]
struct SelectionDisplayState {
    selected_range: Range<usize>,
    selection_reversed: bool,
    cursor_offset: usize,
    scroll_y: Pixels,
    marked_range: Option<Range<usize>>,
}

impl DraftApp {
    fn selection_display_state(&self) -> SelectionDisplayState {
        SelectionDisplayState {
            selected_range: self.selected_range.clone(),
            selection_reversed: self.selection_reversed,
            cursor_offset: self.cursor_offset(),
            scroll_y: self.scroll_y,
            marked_range: self.marked_range.clone(),
        }
    }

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

    pub(super) fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) -> bool {
        let changed = self.apply_move_to(offset);
        if changed {
            cx.notify();
        }
        changed
    }

    fn apply_move_to(&mut self, offset: usize) -> bool {
        let before = self.selection_display_state();
        let offset = self.clamp_to_boundary(offset);
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        self.selection_display_state() != before
    }

    pub(super) fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) -> bool {
        let changed = self.apply_select_to(offset);
        if changed {
            cx.notify();
        }
        changed
    }

    fn apply_select_to(&mut self, offset: usize) -> bool {
        let before = self.selection_display_state();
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
        self.selection_display_state() != before
    }

    pub(crate) fn select_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> bool {
        self.set_selected_range(range, false, cx)
    }

    fn set_selected_range(
        &mut self,
        range: Range<usize>,
        reversed: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let changed = self.apply_set_selected_range(range, reversed);
        if changed {
            cx.notify();
        }
        changed
    }

    fn apply_set_selected_range(&mut self, range: Range<usize>, reversed: bool) -> bool {
        let before = self.selection_display_state();
        let start = self.clamp_to_boundary(range.start);
        let end = self.clamp_to_boundary(range.end).max(start);
        self.selected_range = start..end;
        self.selection_reversed = reversed && start < end;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        self.selection_display_state() != before
    }

    fn apply_select_granular_range(&mut self, target: Range<usize>, offset: usize) -> bool {
        let Some(anchor) = self.drag_anchor_range.clone() else {
            return self.apply_select_to(offset);
        };

        let range = if offset < anchor.start {
            target.start..anchor.end
        } else {
            anchor.start..target.end
        };
        self.apply_set_selected_range(range, offset < anchor.start)
    }

    pub(super) fn select_for_mouse_position(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        let changed = self.apply_select_for_mouse_position(position);
        if changed {
            cx.notify();
        }
        changed
    }

    fn apply_select_for_mouse_position(&mut self, position: Point<Pixels>) -> bool {
        let offset = self.index_for_mouse_position(position);
        match self.drag_selection_mode {
            DragSelectionMode::Character => self.apply_select_to(offset),
            DragSelectionMode::Word => {
                let target = self.word_range_at(offset);
                self.apply_select_granular_range(target, offset)
            }
            DragSelectionMode::Paragraph => {
                let target = self.paragraph_range_at(offset);
                self.apply_select_granular_range(target, offset)
            }
        }
    }

    pub(super) fn select_for_mouse_position_preserving_scroll(
        &mut self,
        position: Point<Pixels>,
        scroll_y: Pixels,
        cx: &mut Context<Self>,
    ) -> bool {
        let before = self.selection_display_state();
        self.apply_select_for_mouse_position(position);
        if self.scroll_y != scroll_y {
            self.scroll_y = scroll_y;
        }
        let changed = self.selection_display_state() != before;
        if changed {
            cx.notify();
        }
        changed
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

    pub(super) fn select_to_range(&mut self, target: Range<usize>, cx: &mut Context<Self>) -> bool {
        let anchor = self.selection_anchor_offset();
        let (range, reversed) = if target.end <= anchor {
            (target.start..anchor, true)
        } else if target.start >= anchor {
            (anchor..target.end, false)
        } else {
            (target, self.selection_reversed)
        };
        self.set_selected_range(range, reversed, cx)
    }
}
