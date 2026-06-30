use super::*;

impl DraftApp {
    pub(super) fn replace_selection(
        &mut self,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(None, new_text, window, cx);
    }

    fn undo_snapshot(&self) -> UndoState {
        UndoState {
            content: self.buffer.clone(),
            dirty: self.dirty,
            selected_range: self.selected_range.clone(),
            selection_reversed: self.selection_reversed,
            marked_range: self.marked_range.clone(),
            preferred_x: self.preferred_x,
        }
    }

    pub(super) fn push_undo_for_replacement(&mut self, range: &Range<usize>, new_text: &str) {
        if self.buffer.slice(range.clone()) != new_text {
            self.undo_stack.push(self.undo_snapshot());
            self.redo_stack.clear();
        }
    }

    fn restore_undo_state(&mut self, state: UndoState) {
        self.buffer = state.content;
        self.content_changed();
        self.dirty = state.dirty;
        self.selected_range = state.selected_range;
        self.selection_reversed = state.selection_reversed;
        self.marked_range = state.marked_range;
        self.preferred_x = state.preferred_x;
        self.ensure_cursor_visible();
    }

    pub(crate) fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.undo_stack.pop() else {
            return;
        };

        self.redo_stack.push(self.undo_snapshot());
        self.restore_undo_state(state);
        self.document_did_change(cx);
        cx.notify();
    }

    pub(crate) fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.redo_stack.pop() else {
            return;
        };

        self.undo_stack.push(self.undo_snapshot());
        self.restore_undo_state(state);
        self.document_did_change(cx);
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

    pub(crate) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_selection(&text, window, cx);
        }
    }

    pub(crate) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.buffer.slice(self.selected_range.clone()),
            ));
        }
    }

    pub(crate) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.buffer.slice(self.selected_range.clone()),
            ));
            self.replace_selection("", window, cx);
        }
    }
}
