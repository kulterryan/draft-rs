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
    Backspace, Copy, Cut, Delete, DocumentEnd, DocumentStart, Down, DraftApp, End, Enter, Home,
    Left, PageDown, PageUp, Paste, Redo, Right, ScrollbarDragState, SelectAll, SelectDocumentEnd,
    SelectDocumentStart, SelectDown, SelectLeft, SelectRight, SelectUp, Undo, UndoState, Up,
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
use text::*;

#[derive(Clone)]
pub(crate) struct LineLayoutCache {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) line_start: usize,
    pub(crate) line_end: usize,
    pub(crate) visual_index: usize,
    pub(crate) logical_line_number: usize,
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

impl DraftApp {
    pub(crate) fn line_height(&self) -> Pixels {
        px(22.)
    }

    pub(crate) fn line_number_gutter_width(&self) -> Pixels {
        if !self.show_line_numbers {
            return px(0.);
        }

        let digits = self.logical_line_count().max(1).to_string().len() as f32;
        px(16. + digits * 8.)
    }

    fn logical_line_count(&self) -> usize {
        self.content.bytes().filter(|byte| *byte == b'\n').count() + 1
    }
}
