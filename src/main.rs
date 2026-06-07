use std::{ops::Range, path::PathBuf};

use gpui::{
    actions, div, fill, point, prelude::*, px, relative, rgb, rgba, size, App, Application, Bounds,
    ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, KeyBinding, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine,
    SharedString, Style, TextRun, TitlebarOptions, UTF16Selection, UnderlineStyle, Window,
    WindowBounds, WindowOptions,
};
use unicode_segmentation::UnicodeSegmentation;

actions!(
    better_notes,
    [
        NewFile,
        OpenFile,
        SaveFile,
        SaveFileAs,
        Enter,
        Backspace,
        Delete,
        Left,
        Right,
        Up,
        Down,
        Home,
        End,
        SelectLeft,
        SelectRight,
        SelectAll,
        Paste,
        Copy,
        Cut,
        Quit,
    ]
);

#[derive(Clone)]
struct LineLayoutCache {
    start: usize,
    end: usize,
    line: ShapedLine,
}

#[derive(Clone, Copy)]
struct Theme {
    root_bg: u32,
    toolbar_bg: u32,
    editor_outer_bg: u32,
    editor_bg: u32,
    border: u32,
    text: u32,
    muted_text: u32,
    control_bg: u32,
    control_hover: u32,
    control_border: u32,
    cursor: u32,
    selection: u32,
}

impl Theme {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                root_bg: 0x101418,
                toolbar_bg: 0x171c22,
                editor_outer_bg: 0x0f1317,
                editor_bg: 0x111820,
                border: 0x2b3540,
                text: 0xd7dde5,
                muted_text: 0x8d99a6,
                control_bg: 0x202832,
                control_hover: 0x2a3440,
                control_border: 0x3b4654,
                cursor: 0x7db7ff,
                selection: 0x557db7ff,
            }
        } else {
            Self {
                root_bg: 0xf7f5ef,
                toolbar_bg: 0xfffcf4,
                editor_outer_bg: 0xf2efe7,
                editor_bg: 0xffffff,
                border: 0xd7d2c6,
                text: 0x1f2933,
                muted_text: 0x5f6c7b,
                control_bg: 0xf3eadb,
                control_hover: 0xe7dcc9,
                control_border: 0xc9bda9,
                cursor: 0x1f6feb,
                selection: 0x3366cc55,
            }
        }
    }
}

struct NotesApp {
    focus_handle: FocusHandle,
    content: String,
    path: Option<PathBuf>,
    dirty: bool,
    dark_mode: bool,
    status: String,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_bounds: Option<Bounds<Pixels>>,
    last_lines: Vec<LineLayoutCache>,
    is_selecting: bool,
    preferred_x: Option<Pixels>,
}

impl NotesApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut app = Self {
            focus_handle: cx.focus_handle(),
            content: String::new(),
            path: None,
            dirty: false,
            dark_mode: read_theme_dark(),
            status: String::new(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_bounds: None,
            last_lines: Vec::new(),
            is_selecting: false,
            preferred_x: None,
        };

        if let Some(path) = read_last_path().filter(|path| path.exists()) {
            app.load_path(path);
        }

        app
    }

    fn new_file(&mut self, cx: &mut Context<Self>) {
        self.content.clear();
        self.path = None;
        self.dirty = false;
        self.status = "New untitled note".to_owned();
        self.reset_selection();
        cx.notify();
    }

    fn open_file(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            self.load_path(path);
            cx.notify();
        }
    }

    fn load_path(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.content = text;
                self.path = Some(path.clone());
                self.dirty = false;
                self.status = format!("Opened {}", path.display());
                self.reset_selection();
                write_last_path(&path);
            }
            Err(err) => {
                self.status = format!("Failed to open {}: {err}", path.display());
            }
        }
    }

    fn save_file(&mut self, cx: &mut Context<Self>) {
        match self.path.clone() {
            Some(path) => self.write_to_path(path),
            None => self.save_file_as(cx),
        }
        cx.notify();
    }

    fn save_file_as(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = rfd::FileDialog::new().save_file() {
            self.write_to_path(path);
            cx.notify();
        }
    }

    fn write_to_path(&mut self, path: PathBuf) {
        match std::fs::write(&path, &self.content) {
            Ok(()) => {
                self.path = Some(path.clone());
                self.dirty = false;
                self.status = format!("Saved {}", path.display());
                write_last_path(&path);
            }
            Err(err) => {
                self.status = format!("Failed to save {}: {err}", path.display());
            }
        }
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        write_theme(self.dark_mode);
        cx.notify();
    }

    fn reset_selection(&mut self) {
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.preferred_x = None;
    }

    fn replace_selection(&mut self, new_text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, new_text, window, cx);
    }

    fn insert_newline(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_selection("\n", window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx);
        }
        self.replace_selection("", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx);
        }
        self.replace_selection("", window, cx);
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx);
        }
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx);
        }
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(-1, false, cx);
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(1, false, cx);
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self.current_line_range().map_or(0, |line| line.start);
        self.move_to(offset, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self
            .current_line_range()
            .map_or(self.content.len(), |line| line.end);
        self.move_to(offset, cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_selection(&text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_selection("", window, cx);
        }
    }

    fn on_mouse_down(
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

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        let offset = self.clamp_to_boundary(offset);
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.preferred_x = None;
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
        cx.notify();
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
        let x = self.preferred_x.unwrap_or_else(|| {
            current_line
                .line
                .x_for_index(cursor.saturating_sub(current_line.start))
        });
        let target_line = &self.last_lines[target_index];
        let offset = target_line.start + target_line.line.closest_index_for_x(x);
        self.preferred_x = Some(x);

        if selecting {
            self.select_to(offset, cx);
        } else {
            self.move_to(offset, cx);
            self.preferred_x = Some(x);
        }
    }

    fn cursor_offset(&self) -> usize {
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
        self.last_lines
            .iter()
            .position(|line| offset <= line.end)
            .unwrap_or_else(|| self.last_lines.len().saturating_sub(1))
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), false) = (self.last_bounds.as_ref(), self.last_lines.is_empty()) else {
            return 0;
        };

        let line_height = self.line_height();
        let line_index = if position.y <= bounds.top() {
            0
        } else if position.y >= bounds.bottom() {
            self.last_lines.len().saturating_sub(1)
        } else {
            (((position.y - bounds.top()) / line_height) as usize)
                .min(self.last_lines.len().saturating_sub(1))
        };

        let line = &self.last_lines[line_index];
        let x = (position.x - bounds.left()).max(px(0.));
        line.start + line.line.closest_index_for_x(x)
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

    fn line_height(&self) -> Pixels {
        px(22.)
    }

    fn theme(&self) -> Theme {
        Theme::new(self.dark_mode)
    }

    fn status_path(&self) -> String {
        self.path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Untitled".to_owned())
    }
}

impl EntityInputHandler for NotesApp {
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

        self.content =
            self.content[0..range.start].to_owned() + new_text + &self.content[range.end..];
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        self.dirty = true;
        self.preferred_x = None;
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
            .map(|new_range| new_range.start + range.start..new_range.end + range.end)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.dirty = true;
        self.preferred_x = None;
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
        let y = bounds.top() + self.line_height() * line_index;
        Some(Bounds::from_corners(
            point(
                bounds.left()
                    + line
                        .line
                        .x_for_index(range.start.saturating_sub(line.start)),
                y,
            ),
            point(
                bounds.left()
                    + line
                        .line
                        .x_for_index(range.end.min(line.end).saturating_sub(line.start)),
                y + self.line_height(),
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

struct EditorElement {
    app: Entity<NotesApp>,
}

struct PrepaintLine {
    start: usize,
    end: usize,
    line: ShapedLine,
    origin: Point<Pixels>,
}

struct EditorPrepaintState {
    lines: Vec<PrepaintLine>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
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
        let mut lines = Vec::new();
        let mut selections = Vec::new();
        let mut cursor = None;

        for (line_index, range) in line_ranges(&app.content).into_iter().enumerate() {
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
            let shaped = window
                .text_system()
                .shape_line(line_text, font_size, &runs, None);
            let y = bounds.top() + line_height * line_index;
            let line_bounds = Bounds::new(
                point(bounds.left(), y),
                size(bounds.size.width, line_height),
            );

            if !app.selected_range.is_empty() {
                let start = app.selected_range.start.max(range.start);
                let end = app.selected_range.end.min(range.end);
                if start < end || selection_includes_newline(&app.selected_range, &range) {
                    let left = shaped.x_for_index(start.saturating_sub(range.start));
                    let right_index = if end > start {
                        end.saturating_sub(range.start)
                    } else {
                        range.end - range.start
                    };
                    let right = shaped.x_for_index(right_index).max(left + px(6.));
                    selections.push(fill(
                        Bounds::from_corners(
                            point(bounds.left() + left, line_bounds.top()),
                            point(bounds.left() + right, line_bounds.bottom()),
                        ),
                        rgba(theme.selection),
                    ));
                }
            }

            let cursor_offset = app.cursor_offset();
            if cursor.is_none() && cursor_offset >= range.start && cursor_offset <= range.end {
                let x = shaped.x_for_index(cursor_offset.saturating_sub(range.start));
                cursor = Some(fill(
                    Bounds::new(point(bounds.left() + x, y), size(px(2.), line_height)),
                    rgb(theme.cursor),
                ));
            }

            lines.push(PrepaintLine {
                start: range.start,
                end: range.end,
                line: shaped,
                origin: point(bounds.left(), y),
            });
        }

        EditorPrepaintState {
            lines,
            cursor,
            selections,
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

        for line in &prepaint.lines {
            line.line
                .paint(line.origin, line_height, window, cx)
                .unwrap();
        }

        if focus_handle.is_focused(window) {
            if let Some(cursor) = prepaint.cursor.take() {
                window.paint_quad(cursor);
            }
        }

        let cache = prepaint
            .lines
            .iter()
            .map(|line| LineLayoutCache {
                start: line.start,
                end: line.end,
                line: line.line.clone(),
            })
            .collect();
        self.app.update(cx, |app, _cx| {
            app.last_bounds = Some(bounds);
            app.last_lines = cache;
        });
    }
}

impl Render for NotesApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme();
        let dirty_label = if self.dirty {
            "Unsaved changes"
        } else {
            "Saved"
        };
        let theme_label = if self.dark_mode { "Light" } else { "Dark" };
        let status_name = format!(
            "{}{}",
            self.status_path(),
            if self.dirty { "*" } else { "" }
        );

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(theme.root_bg))
            .text_color(rgb(theme.text))
            .font_family("Menlo")
            .text_size(px(13.))
            .track_focus(&self.focus_handle(cx))
            .key_context("NotesEditor")
            .on_action(cx.listener(Self::new_file_action))
            .on_action(cx.listener(Self::open_file_action))
            .on_action(cx.listener(Self::save_file_action))
            .on_action(cx.listener(Self::save_file_as_action))
            .child(
                div()
                    .id("toolbar")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.toolbar_bg))
                    .text_size(px(12.))
                    .child(toolbar_button(
                        "new",
                        "New",
                        theme,
                        cx.listener(Self::new_file_click),
                    ))
                    .child(toolbar_button(
                        "open",
                        "Open",
                        theme,
                        cx.listener(Self::open_file_click),
                    ))
                    .child(toolbar_button(
                        "save",
                        "Save",
                        theme,
                        cx.listener(Self::save_file_click),
                    ))
                    .child(toolbar_button(
                        "save-as",
                        "Save As",
                        theme,
                        cx.listener(Self::save_file_as_click),
                    ))
                    .child(toolbar_button(
                        "theme",
                        theme_label,
                        theme,
                        cx.listener(Self::theme_click),
                    ))
                    .child(div().flex_grow())
                    .child(div().text_color(rgb(theme.muted_text)).child(dirty_label)),
            )
            .child(
                div()
                    .id("editor")
                    .flex_1()
                    .p_2()
                    .bg(rgb(theme.editor_outer_bg))
                    .child(
                        div()
                            .size_full()
                            .p_2()
                            .border_1()
                            .border_color(rgb(theme.border))
                            .rounded_sm()
                            .bg(rgb(theme.editor_bg))
                            .text_color(rgb(theme.text))
                            .cursor(CursorStyle::IBeam)
                            .track_focus(&self.focus_handle(cx))
                            .key_context("NotesEditor")
                            .font_family("Menlo")
                            .text_size(px(15.))
                            .line_height(self.line_height())
                            .on_action(cx.listener(Self::insert_newline))
                            .on_action(cx.listener(Self::backspace))
                            .on_action(cx.listener(Self::delete))
                            .on_action(cx.listener(Self::left))
                            .on_action(cx.listener(Self::right))
                            .on_action(cx.listener(Self::up))
                            .on_action(cx.listener(Self::down))
                            .on_action(cx.listener(Self::home))
                            .on_action(cx.listener(Self::end))
                            .on_action(cx.listener(Self::select_left))
                            .on_action(cx.listener(Self::select_right))
                            .on_action(cx.listener(Self::select_all))
                            .on_action(cx.listener(Self::paste))
                            .on_action(cx.listener(Self::copy))
                            .on_action(cx.listener(Self::cut))
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
                            .on_mouse_move(cx.listener(Self::on_mouse_move))
                            .child(EditorElement { app: cx.entity() }),
                    ),
            )
            .child(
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
                    .child(status_name)
                    .child("|")
                    .child(self.status.clone()),
            )
    }
}

impl NotesApp {
    fn new_file_action(&mut self, _: &NewFile, _: &mut Window, cx: &mut Context<Self>) {
        self.new_file(cx);
    }

    fn open_file_action(&mut self, _: &OpenFile, _: &mut Window, cx: &mut Context<Self>) {
        self.open_file(cx);
    }

    fn save_file_action(&mut self, _: &SaveFile, _: &mut Window, cx: &mut Context<Self>) {
        self.save_file(cx);
    }

    fn save_file_as_action(&mut self, _: &SaveFileAs, _: &mut Window, cx: &mut Context<Self>) {
        self.save_file_as(cx);
    }

    fn new_file_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.new_file(cx);
    }

    fn open_file_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.open_file(cx);
    }

    fn save_file_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.save_file(cx);
    }

    fn save_file_as_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.save_file_as(cx);
    }

    fn theme_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_theme(cx);
    }
}

impl Focusable for NotesApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn toolbar_button(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2()
        .py(px(2.))
        .rounded_sm()
        .border_1()
        .border_color(rgb(theme.control_border))
        .bg(rgb(theme.control_bg))
        .text_color(rgb(theme.text))
        .font_family("Menlo")
        .text_size(px(12.))
        .child(label)
        .hover(move |style| style.bg(rgb(theme.control_hover)).cursor_pointer())
        .on_mouse_down(MouseButton::Left, listener)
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

fn last_path_file() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| PathBuf::from(home).join(".better-notes-last"))
}

fn read_last_path() -> Option<PathBuf> {
    let path = last_path_file()?;
    let content = std::fs::read_to_string(path).ok()?;
    let saved = content.trim();
    (!saved.is_empty()).then(|| PathBuf::from(saved))
}

fn write_last_path(path: &PathBuf) {
    if let Some(last_path_file) = last_path_file() {
        let _ = std::fs::write(last_path_file, path.to_string_lossy().as_bytes());
    }
}

fn theme_file() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| PathBuf::from(home).join(".better-notes-theme"))
}

fn read_theme_dark() -> bool {
    theme_file()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|theme| theme.trim().eq_ignore_ascii_case("dark"))
}

fn write_theme(dark: bool) {
    if let Some(theme_file) = theme_file() {
        let _ = std::fs::write(theme_file, if dark { "dark" } else { "light" });
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("cmd-n", NewFile, None),
            KeyBinding::new("cmd-o", OpenFile, None),
            KeyBinding::new("cmd-s", SaveFile, None),
            KeyBinding::new("cmd-shift-s", SaveFileAs, None),
            KeyBinding::new("enter", Enter, None),
            KeyBinding::new("backspace", Backspace, None),
            KeyBinding::new("delete", Delete, None),
            KeyBinding::new("left", Left, None),
            KeyBinding::new("right", Right, None),
            KeyBinding::new("up", Up, None),
            KeyBinding::new("down", Down, None),
            KeyBinding::new("home", Home, None),
            KeyBinding::new("end", End, None),
            KeyBinding::new("shift-left", SelectLeft, None),
            KeyBinding::new("shift-right", SelectRight, None),
            KeyBinding::new("cmd-a", SelectAll, None),
            KeyBinding::new("cmd-v", Paste, None),
            KeyBinding::new("cmd-c", Copy, None),
            KeyBinding::new("cmd-x", Cut, None),
        ]);
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
        cx.on_action(|_: &Quit, cx| cx.quit());

        let bounds = Bounds::centered(None, size(px(900.0), px(650.0)), cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Better Notes".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |_, cx| cx.new(NotesApp::new),
            )
            .unwrap();

        window
            .update(cx, |app, window, cx| {
                window.focus(&app.focus_handle(cx));
                cx.activate(true);
            })
            .unwrap();
    });
}
