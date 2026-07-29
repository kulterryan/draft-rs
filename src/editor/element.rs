use super::*;

struct PrepaintParagraph {
    line: Arc<WrappedLine>,
    origin: Point<Pixels>,
}

struct PrepaintLineNumber {
    line: WrappedLine,
    origin: Point<Pixels>,
}

pub(crate) struct EditorPrepaintState {
    paragraphs: Vec<PrepaintParagraph>,
    line_numbers: Vec<PrepaintLineNumber>,
    lines: Vec<LineLayoutCache>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
    scrollbar_track: Option<PaintQuad>,
    scrollbar_thumb: Option<PaintQuad>,
    scroll_y: Pixels,
    max_scroll_y: Pixels,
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
        let font = style.font();
        let line_height = app.line_height();
        let gutter_width = app.line_number_gutter_width();
        let text_left = bounds.left() + gutter_width;
        let text_color = style.color;

        let full_wrap_width = (bounds.size.width - gutter_width).max(px(1.));
        let can_reserve_scrollbar =
            bounds.size.width > gutter_width + scrollbar_reserved_width() + px(1.);
        let reserved_wrap_width =
            (bounds.size.width - gutter_width - scrollbar_reserved_width()).max(px(1.));
        let wrap_width = if can_reserve_scrollbar {
            reserved_wrap_width
        } else {
            full_wrap_width
        };

        // Determine the logical-line range that should be shaped this frame.
        let viewport_lines = ((bounds.size.height / line_height).ceil() as usize).max(1);
        let overscroll = viewport_lines.saturating_mul(2);
        let scroll_y = app.scroll_y.max(px(0.)).min(app.max_scroll_y);
        let first_visible_logical = (scroll_y / line_height).floor() as usize;
        let start_line = first_visible_logical.saturating_sub(overscroll);
        let end_line =
            (first_visible_logical + viewport_lines + overscroll).min(app.buffer.line_count());

        let key = ShapeCacheKey {
            edit_generation: app.edit_generation,
            marked_range: app.marked_range.clone(),
            wrap_width,
            font: font.clone(),
            font_size,
            text_color,
        };

        let shaped_lines = self.app.update(cx, |app, _cx| {
            if app
                .shaped_cache
                .as_ref()
                .is_none_or(|cache| cache.key != key)
            {
                app.shaped_cache = Some(ShapedDocumentCache {
                    key: key.clone(),
                    lines: BTreeMap::new(),
                });
            }

            let mut shaped_lines = Vec::with_capacity(end_line.saturating_sub(start_line));

            for logical_index in start_line..end_line {
                if let Some(line) = app
                    .shaped_cache
                    .as_ref()
                    .and_then(|cache| cache.lines.get(&logical_index))
                {
                    shaped_lines.push(Arc::clone(line));
                    continue;
                }

                let range = app.buffer.line_range(logical_index);
                let line_text: SharedString = app.buffer.line_text(logical_index).into();
                let base_run = TextRun {
                    len: line_text.len(),
                    font: font.clone(),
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
                    Ok(wrapped_lines) => {
                        wrapped_lines.into_vec().into_iter().map(Arc::new).collect()
                    }
                    Err(error) => {
                        eprintln!("failed to shape editor text: {error}");
                        vec![Arc::new(WrappedLine::default())]
                    }
                };

                let shaped_line = Arc::new(ShapedLogicalLine {
                    logical_index,
                    range,
                    wrapped_lines,
                });
                app.shaped_cache
                    .as_mut()
                    .unwrap()
                    .lines
                    .insert(logical_index, Arc::clone(&shaped_line));
                shaped_lines.push(shaped_line);
            }

            let prune_margin = viewport_lines.saturating_mul(4);
            let keep_start = start_line.saturating_sub(prune_margin);
            let keep_end = (end_line + prune_margin).min(app.buffer.line_count());
            app.shaped_cache
                .as_mut()
                .unwrap()
                .lines
                .retain(|logical_index, _| {
                    *logical_index >= keep_start && *logical_index < keep_end
                });

            shaped_lines
        });

        let starting_visual_line = start_line;
        let top = bounds.top() - scroll_y + line_height * starting_visual_line;
        let (paragraphs, lines) = prepaint_from_shaped_lines(
            &shaped_lines,
            text_left,
            top,
            line_height,
            starting_visual_line,
        );

        let app = self.app.read(cx);
        // Estimate the total number of visual lines in the document from what we shaped,
        // so the scrollbar thumb has a reasonable size even before everything is measured.
        let shaped_logical_count = end_line - start_line;
        let shaped_visual_count = lines.len();
        let avg_visual_per_logical = if shaped_logical_count > 0 {
            shaped_visual_count as f32 / shaped_logical_count as f32
        } else {
            1.0
        };
        let remaining_logical = app.buffer.line_count().saturating_sub(shaped_logical_count);
        let total_visual_estimate = shaped_visual_count
            + (avg_visual_per_logical * remaining_logical as f32).ceil() as usize;
        let content_height = line_height * total_visual_estimate.max(1);
        let max_scroll_y = (content_height - bounds.size.height).max(px(0.));
        let scroll_y = scroll_y.min(max_scroll_y);

        let mut selections = Vec::new();
        let mut line_numbers = Vec::new();
        let mut cursor = None;
        let line_count = app.logical_line_count().max(1);
        let line_number_width = ((line_count as f32).log10().floor() as usize + 1).max(1);
        let cursor_offset = app.cursor_offset();
        let cursor_line_index = visual_index_for_offset(&lines, cursor_offset);

        for (line_index, line) in lines.iter().enumerate() {
            let y = bounds.top() + line_height * line.global_visual_index - scroll_y;
            let line_bounds = Bounds::new(
                point(text_left, y),
                size((bounds.size.width - gutter_width).max(px(0.)), line_height),
            );
            let visible_top = line_bounds.top().max(bounds.top());
            let visible_bottom = line_bounds.bottom().min(bounds.bottom());
            let line_is_visible = visible_top < visible_bottom;

            if app.show_line_numbers
                && line_is_visible
                && (line_index == 0
                    || line.logical_line_number != lines[line_index - 1].logical_line_number)
            {
                let number_text: SharedString = format!(
                    "{:>width$}",
                    line.logical_line_number,
                    width = line_number_width
                )
                .into();
                let number_run = TextRun {
                    len: number_text.len(),
                    font: style.font(),
                    color: rgb(theme.muted_text).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                if let Ok(mut shaped) = window.text_system().shape_text(
                    number_text,
                    font_size,
                    &[number_run],
                    None,
                    None,
                ) {
                    if let Some(line) = shaped.pop() {
                        line_numbers.push(PrepaintLineNumber {
                            line,
                            origin: point(bounds.left() + px(4.), y),
                        });
                    }
                }
            }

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
                    let selection_top = (line_bounds.top() - px(1.)).max(bounds.top());
                    let selection_bottom = (line_bounds.bottom() + px(1.)).min(bounds.bottom());
                    if includes_newline {
                        right += px(6.);
                    } else {
                        right = right.max(left + px(6.));
                    }
                    selections.push(fill(
                        Bounds::from_corners(
                            point(text_left + left, selection_top),
                            point(text_left + right, selection_bottom),
                        ),
                        rgba(theme.selection),
                    ));
                }
            }

            if line_is_visible && cursor.is_none() && line_index == cursor_line_index {
                let x = x_for_offset(line, cursor_offset, line_height);
                cursor = Some(fill(
                    Bounds::from_corners(
                        point(text_left + x, visible_top),
                        point(text_left + x + px(2.), visible_bottom),
                    ),
                    rgb(theme.cursor),
                ));
            }
        }

        let scrollbar_geometry = scrollbar_geometry(bounds, scroll_y, max_scroll_y);

        EditorPrepaintState {
            paragraphs,
            line_numbers,
            lines,
            cursor,
            selections,
            scrollbar_track: scrollbar_geometry
                .as_ref()
                .map(|geometry| fill(geometry.track, rgb(theme.control_bg))),
            scrollbar_thumb: scrollbar_geometry
                .as_ref()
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

        for line_number in &prepaint.line_numbers {
            line_number
                .line
                .paint(
                    line_number.origin,
                    line_height,
                    TextAlign::default(),
                    Some(bounds),
                    window,
                    cx,
                )
                .unwrap();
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

        let scroll_y = prepaint.scroll_y;
        let max_scroll_y = prepaint.max_scroll_y;
        self.app.update(cx, |app, _cx| {
            app.last_bounds = Some(bounds);
            app.last_lines = std::mem::take(&mut prepaint.lines);
            app.scroll_y = scroll_y;
            app.max_scroll_y = max_scroll_y;
        });
    }
}

fn prepaint_from_shaped_lines(
    shaped_lines: &[Arc<ShapedLogicalLine>],
    text_left: Pixels,
    top: Pixels,
    line_height: Pixels,
    starting_visual_line: usize,
) -> (Vec<PrepaintParagraph>, Vec<LineLayoutCache>) {
    let mut paragraphs = Vec::new();
    let mut lines = Vec::new();
    let mut visual_line_index = 0;

    for shaped_line in shaped_lines {
        for wrapped in &shaped_line.wrapped_lines {
            let paragraph_origin = point(text_left, top + line_height * visual_line_index);
            for (local_visual_index, visual_range) in
                visual_ranges(wrapped.as_ref(), shaped_line.range.start)
                    .into_iter()
                    .enumerate()
            {
                lines.push(LineLayoutCache {
                    start: visual_range.start,
                    end: visual_range.end,
                    line_start: shaped_line.range.start,
                    line_end: shaped_line.range.end,
                    visual_index: local_visual_index,
                    global_visual_index: starting_visual_line + visual_line_index,
                    logical_line_number: shaped_line.logical_index + 1,
                    line: Arc::clone(wrapped),
                });
                visual_line_index += 1;
            }
            paragraphs.push(PrepaintParagraph {
                line: Arc::clone(wrapped),
                origin: paragraph_origin,
            });
        }
    }

    (paragraphs, lines)
}
