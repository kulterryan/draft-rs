use super::*;

impl DraftApp {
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
        let marked_range_changed = self.marked_range.take().is_some();
        let offset = self.index_for_mouse_position(event.position);
        let changed = if event.click_count >= 3 {
            let range = self.paragraph_range_at(offset);
            self.drag_selection_mode = DragSelectionMode::Paragraph;
            if event.modifiers.shift {
                let anchor = self.selection_anchor_offset();
                self.drag_anchor_range = Some(anchor..anchor);
                self.select_to_range(range, cx)
            } else {
                self.drag_anchor_range = Some(range.clone());
                self.select_range(range, cx)
            }
        } else if event.click_count == 2 {
            let range = self.word_range_at(offset);
            self.drag_selection_mode = DragSelectionMode::Word;
            if event.modifiers.shift {
                let anchor = self.selection_anchor_offset();
                self.drag_anchor_range = Some(anchor..anchor);
                self.select_to_range(range, cx)
            } else {
                self.drag_anchor_range = Some(range.clone());
                self.select_range(range, cx)
            }
        } else if event.modifiers.shift {
            self.select_to(offset, cx)
        } else {
            self.move_to(offset, cx)
        };
        if marked_range_changed && !changed {
            cx.notify();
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
        let scroll_ratio = (thumb_top - geometry.track.top()) / travel;
        let scroll_y = (self.max_scroll_y * scroll_ratio)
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
        } else {
            self.select_for_mouse_position(position, cx);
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
}
