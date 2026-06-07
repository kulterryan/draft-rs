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
    Backspace, Copy, Cut, Delete, Down, DraftApp, End, Enter, Home, Left, Paste, Right,
    ScrollbarDragState, SelectAll, SelectLeft, SelectRight, Undo, UndoState, Up,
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
}
