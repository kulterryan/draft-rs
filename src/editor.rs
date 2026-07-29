use std::{collections::BTreeMap, ops::Range, sync::Arc, time::Duration};

use crate::{
    Backspace, Copy, Cut, Delete, DocumentEnd, DocumentStart, Down, DraftApp, End, Enter, Home,
    Left, PageDown, PageUp, Paste, Redo, Right, ScrollbarDragState, SelectAll, SelectDocumentEnd,
    SelectDocumentStart, SelectDown, SelectLeft, SelectRight, SelectUp, Undo, UndoState, Up,
};
use gpui::{
    fill, point, prelude::*, px, relative, rgb, rgba, size, App, Bounds, ClipboardItem, Context,
    Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, Font, GlobalElementId,
    Hsla, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels,
    Point, ScrollWheelEvent, SharedString, Style, TextAlign, TextRun, Timer, UTF16Selection,
    UnderlineStyle, Window, WrappedLine,
};

mod editing;
mod element;
mod input;
mod layout;
mod mouse;
mod navigation;
mod scrollbar;
mod selection;
mod text;

use layout::*;
use scrollbar::*;

#[derive(Clone)]
pub(crate) struct LineLayoutCache {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) line_start: usize,
    pub(crate) line_end: usize,
    pub(crate) visual_index: usize,
    pub(crate) global_visual_index: usize,
    pub(crate) logical_line_number: usize,
    pub(crate) line: Arc<WrappedLine>,
}

#[derive(Clone, PartialEq)]
pub(crate) struct ShapeCacheKey {
    pub(crate) edit_generation: u64,
    pub(crate) marked_range: Option<Range<usize>>,
    pub(crate) wrap_width: Pixels,
    pub(crate) font: Font,
    pub(crate) font_size: Pixels,
    pub(crate) text_color: Hsla,
}

#[derive(Clone)]
pub(crate) struct ShapedLogicalLine {
    pub(crate) logical_index: usize,
    pub(crate) range: Range<usize>,
    pub(crate) wrapped_lines: Vec<Arc<WrappedLine>>,
}

#[derive(Clone)]
pub(crate) struct ShapedDocumentCache {
    pub(crate) key: ShapeCacheKey,
    pub(crate) lines: BTreeMap<usize, Arc<ShapedLogicalLine>>,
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

impl DraftApp {
    pub(crate) fn line_height(&self) -> Pixels {
        px(22.)
    }

    pub(crate) fn line_number_gutter_width(&self) -> Pixels {
        if !self.show_line_numbers {
            return px(0.);
        }

        let count = self.logical_line_count().max(1);
        let digits = ((count as f32).log10().floor() as usize + 1).max(1);
        px(16. + digits as f32 * 8.)
    }

    fn logical_line_count(&self) -> usize {
        self.buffer.line_count()
    }
}
