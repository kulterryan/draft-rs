mod app_paths;
mod assets;
mod editor;
mod footer;
mod search_input;
mod storage;
mod theme;
mod ui;
mod updater;
mod view_settings;

use std::{
    cell::RefCell,
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
};

use editor::{DragSelectionMode, EditorElement};
use footer::footer;
use search_input::SearchInput;

use assets::EmbeddedAssets;
use gpui::{
    actions, div, prelude::*, px, rgb, size, App, AppContext, Application, AsyncApp, Bounds,
    Context, CursorStyle, Entity, FocusHandle, Focusable, KeyBinding, Menu, MenuItem, MouseButton,
    MouseDownEvent, OsAction, Pixels, Point, Render, TitlebarOptions, Window, WindowBounds,
    WindowHandle, WindowOptions,
};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use storage::{
    read_last_path, read_session_manifest, write_last_path, write_session_manifest,
    SessionManifest, SessionTabState,
};
use theme::{read_theme_dark, write_theme, Theme};
use ui::{context_menu, settings_dropdown, tab_button, titlebar, toolbar_button, update_banner};
use view_settings::{read_view_settings, write_view_settings, ViewSettings};

const UPDATE_DISMISSED_FILE: &str = "update-dismissed";
const LEGACY_UPDATE_DISMISSED_FILE: &str = ".draft-update-dismissed";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DirtyCloseDecision {
    Save,
    Discard,
    Cancel,
}

fn dirty_close_decision(result: &MessageDialogResult) -> DirtyCloseDecision {
    match result {
        MessageDialogResult::Yes => DirtyCloseDecision::Save,
        MessageDialogResult::No => DirtyCloseDecision::Discard,
        MessageDialogResult::Custom(value) if value == "Save" => DirtyCloseDecision::Save,
        MessageDialogResult::Custom(value) if value == "Discard" => DirtyCloseDecision::Discard,
        _ => DirtyCloseDecision::Cancel,
    }
}

actions!(
    draft,
    [
        NewFile,
        OpenFile,
        SaveFile,
        SaveFileAs,
        NewTab,
        CloseTab,
        CloseWindow,
        MinimizeWindow,
        ZoomWindow,
        ToggleFullscreen,
        NextTab,
        PreviousTab,
        SwitchToTab1,
        SwitchToTab2,
        SwitchToTab3,
        SwitchToTab4,
        SwitchToTab5,
        SwitchToTab6,
        SwitchToTab7,
        SwitchToTab8,
        SwitchToTab9,
        ToggleLineNumbers,
        ToggleFooterLineNumber,
        ToggleAutosaveEdits,
        ToggleTheme,
        OpenFind,
        OpenReplace,
        CloseFind,
        FindNext,
        FindPrevious,
        ReplaceCurrent,
        ReplaceAll,
        CheckForUpdates,
        OpenUpdateDownload,
        DismissUpdateBanner,
        Enter,
        Backspace,
        Delete,
        Left,
        Right,
        Up,
        Down,
        Home,
        End,
        DocumentStart,
        DocumentEnd,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectDocumentStart,
        SelectDocumentEnd,
        SelectAll,
        Undo,
        Redo,
        PageUp,
        PageDown,
        Paste,
        Copy,
        Cut,
        Quit,
    ]
);

struct DocumentState {
    content: String,
    path: Option<PathBuf>,
    dirty: bool,
    undo_stack: Vec<UndoState>,
    redo_stack: Vec<UndoState>,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    preferred_x: Option<Pixels>,
    scroll_y: Pixels,
    max_scroll_y: Pixels,
}

#[derive(Clone)]
pub(crate) struct UndoState {
    pub(crate) content: String,
    pub(crate) dirty: bool,
    pub(crate) selected_range: Range<usize>,
    pub(crate) selection_reversed: bool,
    pub(crate) marked_range: Option<Range<usize>>,
    pub(crate) preferred_x: Option<Pixels>,
}

pub(crate) struct ScrollbarDragState {
    pub(crate) thumb_offset_y: Pixels,
}

struct DraftApp {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) content: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) dirty: bool,
    pub(crate) undo_stack: Vec<UndoState>,
    pub(crate) redo_stack: Vec<UndoState>,
    tabs: Vec<DocumentState>,
    active_tab: usize,
    pub(crate) dark_mode: bool,
    pub(crate) status: String,
    pub(crate) status_detail: Option<String>,
    pub(crate) selected_range: Range<usize>,
    pub(crate) selection_reversed: bool,
    pub(crate) marked_range: Option<Range<usize>>,
    pub(crate) last_bounds: Option<Bounds<Pixels>>,
    pub(crate) last_lines: Vec<editor::LineLayoutCache>,
    pub(crate) is_selecting: bool,
    pub(crate) mouse_drag_position: Option<Point<Pixels>>,
    pub(crate) mouse_autoscroll_active: bool,
    pub(crate) mouse_autoscroll_generation: u64,
    pub(crate) drag_selection_mode: DragSelectionMode,
    pub(crate) drag_anchor_range: Option<Range<usize>>,
    pub(crate) preferred_x: Option<Pixels>,
    pub(crate) scroll_y: Pixels,
    pub(crate) max_scroll_y: Pixels,
    pub(crate) scrollbar_drag: Option<ScrollbarDragState>,
    pub(crate) show_line_numbers: bool,
    pub(crate) show_footer_line_number: bool,
    pub(crate) autosave_edits: bool,
    update_available: Option<updater::UpdateInfo>,
    update_checking: bool,
    update_dismissed_version: Option<String>,
    settings_menu_open: bool,
    context_menu_position: Option<Point<Pixels>>,
    find_bar_open: bool,
    replace_bar_open: bool,
    find_input: Entity<SearchInput>,
    replace_input: Entity<SearchInput>,
}

impl DraftApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let view_settings = read_view_settings();
        let mut app = Self {
            focus_handle: cx.focus_handle(),
            content: String::new(),
            path: None,
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            tabs: Vec::new(),
            active_tab: 0,
            dark_mode: read_theme_dark(),
            status: String::new(),
            status_detail: None,
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_bounds: None,
            last_lines: Vec::new(),
            is_selecting: false,
            mouse_drag_position: None,
            mouse_autoscroll_active: false,
            mouse_autoscroll_generation: 0,
            drag_selection_mode: DragSelectionMode::Character,
            drag_anchor_range: None,
            preferred_x: None,
            scroll_y: px(0.),
            max_scroll_y: px(0.),
            scrollbar_drag: None,
            show_line_numbers: view_settings.show_line_numbers,
            show_footer_line_number: view_settings.show_footer_line_number,
            autosave_edits: view_settings.autosave_edits,
            update_available: None,
            update_checking: false,
            update_dismissed_version: app_paths::read_config_string(
                UPDATE_DISMISSED_FILE,
                LEGACY_UPDATE_DISMISSED_FILE,
            )
            .map(|version| version.trim().to_owned())
            .filter(|version| !version.is_empty()),
            settings_menu_open: false,
            context_menu_position: None,
            find_bar_open: false,
            replace_bar_open: false,
            find_input: cx.new(|cx| SearchInput::new("Find", cx)),
            replace_input: cx.new(|cx| SearchInput::new("Replace", cx)),
        };

        let mut session_error = None;
        if let Some(session) = read_session_manifest() {
            let mut failures = Vec::new();
            let loaded_tabs: Vec<_> = session
                .tabs
                .into_iter()
                .enumerate()
                .filter_map(
                    |(index, tab)| match Self::document_state_for_session_tab(tab) {
                        Ok(tab) => Some((index, tab)),
                        Err((path, err)) => {
                            failures.push((path, err));
                            None
                        }
                    },
                )
                .collect();

            if !failures.is_empty() {
                session_error = Some(Self::session_error_status(&failures));
            }

            if !loaded_tabs.is_empty() {
                let active_tab = loaded_tabs
                    .iter()
                    .position(|(index, _)| *index == session.active_tab)
                    .or_else(|| {
                        loaded_tabs
                            .iter()
                            .position(|(index, _)| *index > session.active_tab)
                    })
                    .or_else(|| {
                        loaded_tabs
                            .iter()
                            .rposition(|(index, _)| *index < session.active_tab)
                    })
                    .unwrap_or(0);
                app.tabs = loaded_tabs.into_iter().map(|(_, tab)| tab).collect();
                app.load_tab_into_active(active_tab);
            }
        }

        if app.tabs.is_empty() {
            if let Some(path) = read_last_path().filter(|path| path.exists()) {
                app.load_path(path);
            }
        }

        if app.tabs.is_empty() {
            app.tabs = vec![app.snapshot_active()];
            app.active_tab = 0;
        }

        if let Some(status) = session_error {
            app.status = status;
            app.status_detail = None;
        }

        if updater::updates_enabled() {
            app.start_update_check(cx);
        }

        app
    }

    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        self.start_update_check_internal(false, cx);
    }

    fn start_update_check_internal(&mut self, manual: bool, cx: &mut Context<Self>) {
        if !updater::updates_enabled() {
            if manual {
                self.status = "Updates are not enabled for this build".to_owned();
                self.status_detail =
                    Some("Build with DRAFT_ENABLE_UPDATES=1 to enable update checks".to_owned());
                Self::show_updates_disabled_dialog();
                cx.notify();
            }
            return;
        }

        if self.update_checking {
            if manual {
                self.status = "Already checking for updates".to_owned();
                self.status_detail = None;
                cx.notify();
            }
            return;
        }

        self.update_checking = true;
        if manual {
            self.status = "Checking for updates...".to_owned();
            self.status_detail = None;
            cx.notify();
        }

        cx.spawn(async move |app, cx| {
            let result = cx
                .background_spawn(async { updater::check_for_update() })
                .await;
            app.update(cx, move |app, cx| {
                app.update_checking = false;
                match result {
                    Ok(Some(update)) => {
                        if app.update_dismissed_version.as_deref() == Some(update.version.as_str())
                        {
                            if manual {
                                app.status = format!("Draft {} is available", update.version);
                                app.status_detail =
                                    Some("Use Download Update to open the release".to_owned());
                                app.update_dismissed_version = None;
                                app.update_available = Some(update);
                            }
                        } else {
                            app.status = format!("Draft {} is available", update.version);
                            app.status_detail =
                                Some("Use Download Update to open the release".to_owned());
                            app.update_available = Some(update);
                        }
                        if manual {
                            app.show_update_available_dialog(cx);
                        }
                    }
                    Ok(None) => {
                        if manual {
                            app.status = "Draft is up to date".to_owned();
                            app.status_detail =
                                Some(format!("Current version {}", env!("CARGO_PKG_VERSION")));
                            app.show_up_to_date_dialog();
                        }
                    }
                    Err(err) => {
                        if manual {
                            app.status = "Could not check for updates".to_owned();
                            app.status_detail = Some(err);
                            if let Some(err) = app.status_detail.as_deref() {
                                Self::show_update_check_failed_dialog(err);
                            }
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn new_file(&mut self, cx: &mut Context<Self>) {
        self.new_tab(cx);
    }

    fn empty_document_state() -> DocumentState {
        DocumentState {
            content: String::new(),
            path: None,
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            preferred_x: None,
            scroll_y: px(0.),
            max_scroll_y: px(0.),
        }
    }

    fn document_state_for_session_tab(
        tab: SessionTabState,
    ) -> Result<DocumentState, (PathBuf, String)> {
        let SessionTabState {
            path,
            content,
            dirty,
        } = tab;

        if let Some(content) = content {
            return Ok(Self::document_state(path, content, dirty));
        }

        match path {
            Some(path) => std::fs::read_to_string(&path)
                .map(|content| Self::document_state(Some(path.clone()), content, dirty))
                .map_err(|err| (path, err.to_string())),
            None => Ok(Self::document_state(None, String::new(), dirty)),
        }
    }

    fn document_state(path: Option<PathBuf>, content: String, dirty: bool) -> DocumentState {
        DocumentState {
            content,
            path,
            dirty,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            preferred_x: None,
            scroll_y: px(0.),
            max_scroll_y: px(0.),
        }
    }

    fn session_error_status(failures: &[(PathBuf, String)]) -> String {
        let (path, err) = &failures[0];
        if failures.len() == 1 {
            format!("Failed to reopen {}: {err}", Self::path_file_name(path))
        } else {
            format!(
                "Could not reopen {} saved tabs; first: {}: {err}",
                failures.len(),
                Self::path_file_name(path)
            )
        }
    }

    fn path_file_name(path: &Path) -> String {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string())
    }

    fn snapshot_active(&self) -> DocumentState {
        DocumentState {
            content: self.content.clone(),
            path: self.path.clone(),
            dirty: self.dirty,
            undo_stack: self.undo_stack.clone(),
            redo_stack: self.redo_stack.clone(),
            selected_range: self.selected_range.clone(),
            selection_reversed: self.selection_reversed,
            marked_range: self.marked_range.clone(),
            preferred_x: self.preferred_x,
            scroll_y: self.scroll_y,
            max_scroll_y: self.max_scroll_y,
        }
    }

    fn store_active(&mut self) {
        if self.active_tab < self.tabs.len() {
            self.tabs[self.active_tab] = self.snapshot_active();
        }
    }

    fn persist_session(&mut self) {
        self.store_active();

        let tabs = self
            .tabs
            .iter()
            .map(|tab| SessionTabState {
                path: tab.path.clone(),
                content: (tab.path.is_none() || tab.dirty).then(|| tab.content.clone()),
                dirty: tab.dirty,
            })
            .collect();

        let _ = write_session_manifest(&SessionManifest {
            active_tab: self.active_tab.min(self.tabs.len().saturating_sub(1)),
            tabs,
        });
    }

    fn load_tab_into_active(&mut self, idx: usize) {
        let tab = &self.tabs[idx];
        self.content = tab.content.clone();
        self.path = tab.path.clone();
        self.dirty = tab.dirty;
        self.undo_stack = tab.undo_stack.clone();
        self.redo_stack = tab.redo_stack.clone();
        self.selected_range = tab.selected_range.clone();
        self.selection_reversed = tab.selection_reversed;
        self.marked_range = tab.marked_range.clone();
        self.preferred_x = tab.preferred_x;
        self.scroll_y = tab.scroll_y;
        self.max_scroll_y = tab.max_scroll_y;
        self.active_tab = idx;
        self.last_bounds = None;
        self.last_lines = Vec::new();
        self.is_selecting = false;
        self.mouse_drag_position = None;
        self.mouse_autoscroll_active = false;
        self.mouse_autoscroll_generation = self.mouse_autoscroll_generation.wrapping_add(1);
        self.drag_selection_mode = DragSelectionMode::Character;
        self.drag_anchor_range = None;
        self.scrollbar_drag = None;
    }

    fn reset_active_document_state(&mut self) {
        self.content.clear();
        self.path = None;
        self.dirty = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.preferred_x = None;
        self.scroll_y = px(0.);
        self.max_scroll_y = px(0.);
        self.active_tab = 0;
        self.last_bounds = None;
        self.last_lines = Vec::new();
        self.is_selecting = false;
        self.mouse_drag_position = None;
        self.mouse_autoscroll_active = false;
        self.mouse_autoscroll_generation = self.mouse_autoscroll_generation.wrapping_add(1);
        self.drag_selection_mode = DragSelectionMode::Character;
        self.drag_anchor_range = None;
        self.scrollbar_drag = None;
    }

    fn switch_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx == self.active_tab || idx >= self.tabs.len() {
            return;
        }

        self.store_active();
        self.load_tab_into_active(idx);
        self.persist_session();
        cx.notify();
    }

    fn new_tab(&mut self, cx: &mut Context<Self>) {
        self.store_active();
        self.tabs.push(Self::empty_document_state());
        let idx = self.tabs.len() - 1;
        self.load_tab_into_active(idx);
        self.path = None;
        self.status = "New untitled note".to_owned();
        self.status_detail = None;
        self.persist_session();
        cx.notify();
    }

    fn close_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }

        self.store_active();
        if self.tabs.len() == 1 {
            self.tabs.remove(0);
            self.reset_active_document_state();
        } else {
            let old_active = self.active_tab;
            self.tabs.remove(idx);
            let new_active = if idx == old_active {
                idx.saturating_sub(1).min(self.tabs.len() - 1)
            } else if idx < old_active {
                old_active - 1
            } else {
                old_active
            };
            self.load_tab_into_active(new_active);
        }

        self.status = "Closed tab".to_owned();
        self.status_detail = None;
        self.persist_session();
        cx.notify();
    }

    fn close_tab_with_dirty_guard(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }

        self.store_active();
        if !self.tabs[idx].dirty {
            self.close_tab(idx, cx);
            return;
        }

        match Self::confirm_dirty_tab_close(&self.tabs[idx]) {
            DirtyCloseDecision::Save => self.save_dirty_tab_before_close(idx, cx),
            DirtyCloseDecision::Discard => self.close_tab(idx, cx),
            DirtyCloseDecision::Cancel => {
                self.status = "Close tab cancelled".to_owned();
                self.status_detail = None;
                cx.notify();
            }
        }
    }

    fn confirm_dirty_tab_close(tab: &DocumentState) -> DirtyCloseDecision {
        let name = tab
            .path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned());

        let result = MessageDialog::new()
            .set_level(MessageLevel::Warning)
            .set_title("Unsaved Changes")
            .set_description(format!("Save changes to {name} before closing this tab?"))
            .set_buttons(MessageButtons::YesNoCancelCustom(
                "Save".to_owned(),
                "Discard".to_owned(),
                "Cancel".to_owned(),
            ))
            .show();

        dirty_close_decision(&result)
    }

    fn save_dirty_tab_before_close(&mut self, idx: usize, cx: &mut Context<Self>) {
        let original_active = self.active_tab;
        if idx != original_active {
            self.switch_tab(idx, cx);
        }

        let saved = self.save_file(cx);
        if saved && !self.dirty {
            if idx != original_active {
                self.switch_tab(original_active, cx);
            }
            self.close_tab(idx, cx);
        } else {
            if idx != original_active && original_active < self.tabs.len() {
                self.switch_tab(original_active, cx);
            }
            self.status = "Tab left open".to_owned();
            self.status_detail = Some("Save did not complete".to_owned());
            cx.notify();
        }
    }

    fn next_tab(&mut self, cx: &mut Context<Self>) {
        if self.tabs.len() > 1 {
            self.switch_tab((self.active_tab + 1) % self.tabs.len(), cx);
        }
    }

    fn previous_tab(&mut self, cx: &mut Context<Self>) {
        if self.tabs.len() > 1 {
            let idx = if self.active_tab == 0 {
                self.tabs.len() - 1
            } else {
                self.active_tab - 1
            };
            self.switch_tab(idx, cx);
        }
    }

    fn open_file(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Text and Markdown", &["txt", "md", "markdown"])
            .add_filter("All files", &["*"])
            .pick_file()
        {
            self.load_path(path);
            cx.notify();
        }
    }

    fn load_path(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let can_reuse_active =
                    self.content.is_empty() && self.path.is_none() && !self.dirty;
                if !self.tabs.is_empty() && !can_reuse_active {
                    self.store_active();
                    self.tabs.push(Self::empty_document_state());
                    let idx = self.tabs.len() - 1;
                    self.load_tab_into_active(idx);
                }

                self.content = text;
                self.path = Some(path.clone());
                self.dirty = false;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.scroll_y = px(0.);
                self.max_scroll_y = px(0.);
                self.status = format!("Opened {}", Self::path_file_name(&path));
                self.status_detail = Some(path.display().to_string());
                self.reset_selection();
                write_last_path(&path);
                if self.tabs.is_empty() {
                    self.tabs = vec![self.snapshot_active()];
                    self.active_tab = 0;
                }
                self.persist_session();
            }
            Err(err) => {
                self.status = format!("Failed to open {}: {err}", Self::path_file_name(&path));
                self.status_detail = Some(path.display().to_string());
            }
        }
    }

    fn save_file(&mut self, cx: &mut Context<Self>) -> bool {
        let saved = match self.path.clone() {
            Some(path) => self.write_to_path(path),
            None => self.save_file_as(cx),
        };
        cx.notify();
        saved
    }

    fn save_file_as(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(self.default_save_file_name())
            .save_file()
            .map(Self::with_default_text_extension)
        {
            let saved = self.write_to_path(path);
            cx.notify();
            saved
        } else {
            self.status = "Save cancelled".to_owned();
            self.status_detail = None;
            cx.notify();
            false
        }
    }

    fn default_save_file_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled.txt".to_owned())
    }

    fn with_default_text_extension(mut path: PathBuf) -> PathBuf {
        if path.extension().is_none() {
            path.set_extension("txt");
        }
        path
    }

    fn write_to_path(&mut self, path: PathBuf) -> bool {
        match std::fs::write(&path, &self.content) {
            Ok(()) => {
                self.path = Some(path.clone());
                self.mark_current_history_saved();
                self.dirty = false;
                self.status = format!("Saved {}", Self::path_file_name(&path));
                self.status_detail = Some(path.display().to_string());
                write_last_path(&path);
                self.persist_session();
                true
            }
            Err(err) => {
                self.status = format!("Failed to save {}: {err}", Self::path_file_name(&path));
                self.status_detail = Some(path.display().to_string());
                false
            }
        }
    }

    fn mark_current_history_saved(&mut self) {
        for state in &mut self.undo_stack {
            state.dirty = state.content != self.content;
        }
        for state in &mut self.redo_stack {
            state.dirty = state.content != self.content;
        }
    }

    pub(crate) fn document_did_change(&mut self) {
        self.persist_session();
        if self.autosave_edits {
            self.autosave_active_tab();
        }
    }

    fn autosave_active_tab(&mut self) {
        let Some(path) = self.path.clone() else {
            return;
        };
        if !self.dirty {
            return;
        }

        match std::fs::write(&path, &self.content) {
            Ok(()) => {
                self.mark_current_history_saved();
                self.dirty = false;
                self.status = format!("Autosaved {}", Self::path_file_name(&path));
                self.status_detail = Some(path.display().to_string());
                write_last_path(&path);
                self.persist_session();
            }
            Err(err) => {
                self.status = format!("Failed to autosave {}: {err}", Self::path_file_name(&path));
                self.status_detail = Some(path.display().to_string());
            }
        }
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        write_theme(self.dark_mode);
        cx.notify();
    }

    fn toggle_line_numbers(&mut self, cx: &mut Context<Self>) {
        self.show_line_numbers = !self.show_line_numbers;
        self.persist_view_settings();
        self.last_bounds = None;
        self.last_lines = Vec::new();
        cx.notify();
    }

    fn toggle_footer_line_number(&mut self, cx: &mut Context<Self>) {
        self.show_footer_line_number = !self.show_footer_line_number;
        self.persist_view_settings();
        cx.notify();
    }

    fn toggle_autosave_edits(&mut self, cx: &mut Context<Self>) {
        self.autosave_edits = !self.autosave_edits;
        self.persist_view_settings();
        self.status = if self.autosave_edits {
            "Autosave edits enabled".to_owned()
        } else {
            "Autosave edits disabled".to_owned()
        };
        self.status_detail = None;
        if self.autosave_edits {
            self.autosave_active_tab();
        }
        cx.notify();
    }

    fn persist_view_settings(&self) {
        write_view_settings(ViewSettings {
            show_line_numbers: self.show_line_numbers,
            show_footer_line_number: self.show_footer_line_number,
            autosave_edits: self.autosave_edits,
        });
    }

    pub(crate) fn theme(&self) -> Theme {
        Theme::new(self.dark_mode)
    }

    fn status_path(&self) -> String {
        self.path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    fn display_file_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    fn dirty_suffix(&self) -> &'static str {
        if self.dirty {
            "*"
        } else {
            ""
        }
    }

    fn title_label(&self) -> String {
        format!("{}{}", self.display_file_name(), self.dirty_suffix())
    }

    fn window_title(&self) -> String {
        format!("{} - Draft", self.title_label())
    }

    pub(crate) fn current_line_number(&self) -> usize {
        self.content[..self.cursor_offset()]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count()
            + 1
    }

    fn tab_title_and_dirty(&self, idx: usize) -> (String, bool) {
        let (path, dirty) = if idx == self.active_tab {
            (&self.path, self.dirty)
        } else {
            (&self.tabs[idx].path, self.tabs[idx].dirty)
        };

        let title = path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned());

        (title, dirty)
    }

    fn tab_layout_widths(&self, viewport_width: Pixels) -> (Pixels, Pixels) {
        if self.tabs.is_empty() {
            return (px(0.), px(0.));
        }

        let tab_count = self.tabs.len().max(1) as f32;
        let tab_bar_padding = 16.;
        let tab_gap = 4.;
        let new_tab_button_width = 32.;
        let fixed_width = tab_bar_padding + new_tab_button_width + tab_gap;
        let available_tab_strip_width = (f32::from(viewport_width) - fixed_width).max(0.);
        let inner_gaps_width = tab_gap * (tab_count - 1.).max(0.);
        let tab_width_budget = (available_tab_strip_width - inner_gaps_width).max(0.);
        let tab_width = (tab_width_budget / tab_count).clamp(72., 180.);
        let tab_content_width = tab_width * tab_count + inner_gaps_width;
        let tab_strip_width = tab_content_width.min(available_tab_strip_width);

        (px(tab_width), px(tab_strip_width))
    }
}

impl Render for DraftApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme();
        window.set_window_title(&self.window_title());
        window.set_window_edited(self.dirty);
        let dirty_label = if self.dirty {
            "Unsaved changes"
        } else {
            "Saved"
        };
        let title_label = self.title_label();
        let full_status_path = self.path.as_ref().map(|_| self.status_path());
        let status_name = format!("{}{}", self.display_file_name(), self.dirty_suffix());
        let status_detail = self.status_detail.clone();
        let footer_line = format!("Line {}", self.current_line_number());
        let (tab_button_width, tabs_strip_width) =
            self.tab_layout_widths(window.viewport_size().width);

        div()
            .flex()
            .flex_col()
            .relative()
            .size_full()
            .bg(rgb(theme.root_bg))
            .text_color(rgb(theme.text))
            .font_family("Menlo")
            .text_size(px(13.))
            .on_action(cx.listener(Self::close_window_action))
            .on_action(cx.listener(Self::minimize_window_action))
            .on_action(cx.listener(Self::zoom_window_action))
            .on_action(cx.listener(Self::toggle_fullscreen_action))
            .on_action(cx.listener(Self::check_for_updates_action))
            .on_action(cx.listener(Self::open_update_download_action))
            .on_action(cx.listener(Self::dismiss_update_banner_action))
            .on_action(cx.listener(Self::open_find_action))
            .on_action(cx.listener(Self::open_replace_action))
            .on_action(cx.listener(Self::close_find_action))
            .on_action(cx.listener(Self::find_next_action))
            .on_action(cx.listener(Self::find_previous_action))
            .on_action(cx.listener(Self::replace_current_action))
            .on_action(cx.listener(Self::replace_all_action))
            .child(titlebar(
                title_label,
                theme,
                self.settings_menu_open.then(|| {
                    settings_dropdown(
                        theme,
                        self.dark_mode,
                        self.show_line_numbers,
                        self.show_footer_line_number,
                        self.autosave_edits,
                        cx.listener(Self::new_file_click),
                        cx.listener(Self::open_file_click),
                        cx.listener(Self::save_file_click),
                        cx.listener(Self::save_file_as_click),
                        cx.listener(Self::new_tab_click),
                        cx.listener(Self::close_active_tab_click),
                        cx.listener(Self::next_tab_click),
                        cx.listener(Self::previous_tab_click),
                        cx.listener(Self::toggle_line_numbers_click),
                        cx.listener(Self::toggle_footer_line_number_click),
                        cx.listener(Self::toggle_autosave_edits_click),
                        cx.listener(Self::theme_click),
                    )
                    .into_any_element()
                }),
                cx.listener(Self::settings_click),
            ))
            .child(
                div()
                    .id("tab-bar")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.toolbar_bg))
                    .text_size(px(12.))
                    .child(
                        div()
                            .id("tabs-strip")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .flex_nowrap()
                            .flex_none()
                            .w(tabs_strip_width)
                            .min_w(px(0.))
                            .overflow_x_scroll()
                            .overflow_y_hidden()
                            .children((0..self.tabs.len()).map(|i| {
                                let (title, dirty) = self.tab_title_and_dirty(i);
                                let shortcut = (i < 9).then(|| format!("{}", i + 1));
                                tab_button(
                                    i,
                                    title,
                                    dirty,
                                    i == self.active_tab,
                                    shortcut,
                                    tab_button_width,
                                    theme,
                                    cx.listener(move |app, _: &MouseDownEvent, _, cx| {
                                        app.switch_tab(i, cx);
                                    }),
                                    cx.listener(move |app, _: &MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        app.close_tab_with_dirty_guard(i, cx);
                                    }),
                                )
                            })),
                    )
                    .child(toolbar_button(
                        "new-tab",
                        "",
                        Some("icons/plus.svg"),
                        theme,
                        cx.listener(Self::new_tab_click),
                    )),
            )
            .children(self.update_available.as_ref().map(|update| {
                update_banner(
                    theme,
                    env!("CARGO_PKG_VERSION").to_owned(),
                    update.version.clone(),
                    cx.listener(Self::open_update_download_click),
                    cx.listener(Self::dismiss_update_banner_click),
                )
                .into_any_element()
            }))
            .children(self.find_bar_open.then(|| {
                let query = self.find_input.read(cx).text();
                let match_label = self.search_match_label(&query);
                div()
                    .id("find-replace-bar")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(theme.border))
                    .bg(rgb(theme.toolbar_bg))
                    .font_family("Menlo")
                    .text_size(px(12.))
                    .child(div().text_color(rgb(theme.muted_text)).child("Find"))
                    .child(search_field("find-field", self.find_input.clone(), theme))
                    .child(
                        div()
                            .w(px(72.))
                            .text_color(rgb(theme.muted_text))
                            .child(match_label),
                    )
                    .child(search_bar_button(
                        "find-previous",
                        "Previous",
                        theme,
                        cx.listener(Self::find_previous_click),
                    ))
                    .child(search_bar_button(
                        "find-next",
                        "Next",
                        theme,
                        cx.listener(Self::find_next_click),
                    ))
                    .children(self.replace_bar_open.then(|| {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(div().text_color(rgb(theme.muted_text)).child("Replace"))
                            .child(search_field(
                                "replace-field",
                                self.replace_input.clone(),
                                theme,
                            ))
                            .child(search_bar_button(
                                "replace-current",
                                "Replace",
                                theme,
                                cx.listener(Self::replace_current_click),
                            ))
                            .child(search_bar_button(
                                "replace-all",
                                "All",
                                theme,
                                cx.listener(Self::replace_all_click),
                            ))
                    }))
                    .child(div().flex_1())
                    .child(search_bar_button(
                        "close-find",
                        "Close",
                        theme,
                        cx.listener(Self::close_find_click),
                    ))
                    .into_any_element()
            }))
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
                            .overflow_hidden()
                            .text_color(rgb(theme.text))
                            .track_focus(&self.focus_handle(cx))
                            .key_context("NotesEditor")
                            .on_action(cx.listener(Self::new_file_action))
                            .on_action(cx.listener(Self::open_file_action))
                            .on_action(cx.listener(Self::save_file_action))
                            .on_action(cx.listener(Self::save_file_as_action))
                            .on_action(cx.listener(Self::new_tab_action))
                            .on_action(cx.listener(Self::close_tab_action))
                            .on_action(cx.listener(Self::next_tab_action))
                            .on_action(cx.listener(Self::previous_tab_action))
                            .on_action(cx.listener(Self::switch_to_tab_1_action))
                            .on_action(cx.listener(Self::switch_to_tab_2_action))
                            .on_action(cx.listener(Self::switch_to_tab_3_action))
                            .on_action(cx.listener(Self::switch_to_tab_4_action))
                            .on_action(cx.listener(Self::switch_to_tab_5_action))
                            .on_action(cx.listener(Self::switch_to_tab_6_action))
                            .on_action(cx.listener(Self::switch_to_tab_7_action))
                            .on_action(cx.listener(Self::switch_to_tab_8_action))
                            .on_action(cx.listener(Self::switch_to_tab_9_action))
                            .on_action(cx.listener(Self::toggle_line_numbers_action))
                            .on_action(cx.listener(Self::toggle_footer_line_number_action))
                            .on_action(cx.listener(Self::toggle_autosave_edits_action))
                            .on_action(cx.listener(Self::toggle_theme_action))
                            .on_action(cx.listener(Self::undo))
                            .on_action(cx.listener(Self::redo))
                            .on_action(cx.listener(Self::insert_newline))
                            .on_action(cx.listener(Self::backspace))
                            .on_action(cx.listener(Self::delete))
                            .on_action(cx.listener(Self::left))
                            .on_action(cx.listener(Self::right))
                            .on_action(cx.listener(Self::up))
                            .on_action(cx.listener(Self::down))
                            .on_action(cx.listener(Self::page_up))
                            .on_action(cx.listener(Self::page_down))
                            .on_action(cx.listener(Self::home))
                            .on_action(cx.listener(Self::end))
                            .on_action(cx.listener(Self::document_start))
                            .on_action(cx.listener(Self::document_end))
                            .on_action(cx.listener(Self::select_left))
                            .on_action(cx.listener(Self::select_right))
                            .on_action(cx.listener(Self::select_up))
                            .on_action(cx.listener(Self::select_down))
                            .on_action(cx.listener(Self::select_document_start))
                            .on_action(cx.listener(Self::select_document_end))
                            .on_action(cx.listener(Self::select_all))
                            .on_action(cx.listener(Self::paste))
                            .on_action(cx.listener(Self::copy))
                            .on_action(cx.listener(Self::cut))
                            .font_family("Menlo")
                            .text_size(px(15.))
                            .line_height(self.line_height())
                            .child(if self.tabs.is_empty() {
                                div()
                                    .size_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(rgb(theme.muted_text))
                                    .child("No open notes. Create a new tab or open a file.")
                                    .into_any_element()
                            } else {
                                div()
                                    .size_full()
                                    .cursor(CursorStyle::IBeam)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(Self::on_mouse_down),
                                    )
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(Self::editor_context_menu),
                                    )
                                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                                    .on_mouse_up_out(
                                        MouseButton::Left,
                                        cx.listener(Self::on_mouse_up),
                                    )
                                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                                    .on_scroll_wheel(cx.listener(Self::on_scroll_wheel))
                                    .child(EditorElement::new(cx.entity()))
                                    .into_any_element()
                            }),
                    ),
            )
            .child(footer(
                theme,
                status_name,
                full_status_path,
                self.show_footer_line_number,
                footer_line,
                self.status.clone(),
                status_detail,
                dirty_label,
            ))
            .children(self.context_menu_position.map(|position| {
                context_menu(
                    theme,
                    position,
                    cx.listener(Self::undo_click),
                    cx.listener(Self::redo_click),
                    cx.listener(Self::cut_click),
                    cx.listener(Self::copy_click),
                    cx.listener(Self::paste_click),
                    cx.listener(Self::select_all_click),
                    cx.listener(Self::close_context_menu_click),
                )
                .into_any_element()
            }))
    }
}

impl DraftApp {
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

    fn new_tab_action(&mut self, _: &NewTab, _: &mut Window, cx: &mut Context<Self>) {
        self.new_tab(cx);
    }

    fn close_tab_action(&mut self, _: &CloseTab, _: &mut Window, cx: &mut Context<Self>) {
        self.close_tab_with_dirty_guard(self.active_tab, cx);
    }

    fn close_window_action(&mut self, _: &CloseWindow, window: &mut Window, _: &mut Context<Self>) {
        window.remove_window();
    }

    fn minimize_window_action(
        &mut self,
        _: &MinimizeWindow,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.minimize_window();
    }

    fn zoom_window_action(&mut self, _: &ZoomWindow, window: &mut Window, _: &mut Context<Self>) {
        window.zoom_window();
    }

    fn toggle_fullscreen_action(
        &mut self,
        _: &ToggleFullscreen,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.toggle_fullscreen();
    }

    fn next_tab_action(&mut self, _: &NextTab, _: &mut Window, cx: &mut Context<Self>) {
        self.next_tab(cx);
    }

    fn previous_tab_action(&mut self, _: &PreviousTab, _: &mut Window, cx: &mut Context<Self>) {
        self.previous_tab(cx);
    }

    fn switch_to_tab_1_action(&mut self, _: &SwitchToTab1, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(0, cx);
    }

    fn switch_to_tab_2_action(&mut self, _: &SwitchToTab2, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(1, cx);
    }

    fn switch_to_tab_3_action(&mut self, _: &SwitchToTab3, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(2, cx);
    }

    fn switch_to_tab_4_action(&mut self, _: &SwitchToTab4, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(3, cx);
    }

    fn switch_to_tab_5_action(&mut self, _: &SwitchToTab5, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(4, cx);
    }

    fn switch_to_tab_6_action(&mut self, _: &SwitchToTab6, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(5, cx);
    }

    fn switch_to_tab_7_action(&mut self, _: &SwitchToTab7, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(6, cx);
    }

    fn switch_to_tab_8_action(&mut self, _: &SwitchToTab8, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(7, cx);
    }

    fn switch_to_tab_9_action(&mut self, _: &SwitchToTab9, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(8, cx);
    }

    fn toggle_line_numbers_action(
        &mut self,
        _: &ToggleLineNumbers,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_line_numbers(cx);
    }

    fn toggle_footer_line_number_action(
        &mut self,
        _: &ToggleFooterLineNumber,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_footer_line_number(cx);
    }

    fn toggle_autosave_edits_action(
        &mut self,
        _: &ToggleAutosaveEdits,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_autosave_edits(cx);
    }

    fn toggle_theme_action(&mut self, _: &ToggleTheme, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_theme(cx);
    }

    fn open_find_action(&mut self, _: &OpenFind, window: &mut Window, cx: &mut Context<Self>) {
        self.open_find_bar(false, window, cx);
    }

    fn open_replace_action(
        &mut self,
        _: &OpenReplace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_find_bar(true, window, cx);
    }

    fn close_find_action(&mut self, _: &CloseFind, window: &mut Window, cx: &mut Context<Self>) {
        self.close_find_bar(window, cx);
    }

    fn find_next_action(&mut self, _: &FindNext, window: &mut Window, cx: &mut Context<Self>) {
        if self.find_bar_open {
            self.find_next(cx);
        } else {
            self.open_find_bar(false, window, cx);
        }
    }

    fn find_previous_action(
        &mut self,
        _: &FindPrevious,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.find_bar_open {
            self.find_previous(cx);
        } else {
            self.open_find_bar(false, window, cx);
        }
    }

    fn replace_current_action(
        &mut self,
        _: &ReplaceCurrent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.find_bar_open {
            self.replace_current(cx);
        } else {
            self.open_find_bar(true, window, cx);
        }
    }

    fn replace_all_action(&mut self, _: &ReplaceAll, window: &mut Window, cx: &mut Context<Self>) {
        if self.find_bar_open {
            self.replace_all(cx);
        } else {
            self.open_find_bar(true, window, cx);
        }
    }

    fn check_for_updates_action(
        &mut self,
        _: &CheckForUpdates,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_update_check_internal(true, cx);
    }

    fn open_update_download_action(
        &mut self,
        _: &OpenUpdateDownload,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_update_download(cx);
    }

    fn dismiss_update_banner_action(
        &mut self,
        _: &DismissUpdateBanner,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_update_banner(cx);
    }

    fn new_file_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = false;
        self.new_file(cx);
    }

    fn open_file_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = false;
        self.open_file(cx);
    }

    fn save_file_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = false;
        self.save_file(cx);
    }

    fn save_file_as_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = false;
        self.save_file_as(cx);
    }

    fn new_tab_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = false;
        self.new_tab(cx);
    }

    fn close_active_tab_click(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_menu_open = false;
        self.close_tab_with_dirty_guard(self.active_tab, cx);
    }

    fn next_tab_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = false;
        self.next_tab(cx);
    }

    fn previous_tab_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = false;
        self.previous_tab(cx);
    }

    fn toggle_line_numbers_click(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_line_numbers(cx);
    }

    fn toggle_footer_line_number_click(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_footer_line_number(cx);
    }

    fn toggle_autosave_edits_click(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_autosave_edits(cx);
    }

    fn theme_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = false;
        self.toggle_theme(cx);
    }

    fn find_next_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.find_next(cx);
    }

    fn find_previous_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.find_previous(cx);
    }

    fn replace_current_click(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_current(cx);
    }

    fn replace_all_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.replace_all(cx);
    }

    fn close_find_click(
        &mut self,
        _: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_find_bar(window, cx);
    }

    fn open_find_bar(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.find_bar_open = true;
        self.replace_bar_open |= replace;
        self.settings_menu_open = false;
        self.context_menu_position = None;

        if !self.selected_range.is_empty() {
            let selected = self.content[self.selected_range.clone()].to_string();
            self.find_input
                .update(cx, |input, cx| input.set_text(selected, cx));
        } else {
            self.find_input.update(cx, |input, cx| input.select_all(cx));
        }

        let focus = self.find_input.read(cx).focus_handle(cx);
        window.focus(&focus);
        cx.notify();
    }

    fn close_find_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find_bar_open {
            return;
        }

        self.find_bar_open = false;
        self.replace_bar_open = false;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    fn find_query(&self, cx: &App) -> String {
        self.find_input.read(cx).text()
    }

    fn replacement_text(&self, cx: &App) -> String {
        self.replace_input.read(cx).text()
    }

    fn current_selection_matches(&self, query: &str) -> bool {
        !query.is_empty() && self.content.get(self.selected_range.clone()) == Some(query)
    }

    fn next_match_from(&self, query: &str, start: usize) -> Option<Range<usize>> {
        if query.is_empty() {
            return None;
        }

        self.content[start..]
            .find(query)
            .map(|idx| start + idx..start + idx + query.len())
            .or_else(|| {
                self.content[..start]
                    .find(query)
                    .map(|idx| idx..idx + query.len())
            })
    }

    fn previous_match_from(&self, query: &str, start: usize) -> Option<Range<usize>> {
        if query.is_empty() {
            return None;
        }

        self.content[..start]
            .rfind(query)
            .map(|idx| idx..idx + query.len())
            .or_else(|| {
                self.content[start..]
                    .rfind(query)
                    .map(|idx| start + idx..start + idx + query.len())
            })
    }

    fn select_search_match(&mut self, query: &str, range: Range<usize>, cx: &mut Context<Self>) {
        self.select_range(range, cx);
        self.status = self.search_match_label(query);
        self.status_detail = Some(format!("Find: {query}"));
        cx.notify();
    }

    fn find_next_from(&mut self, query: &str, start: usize, cx: &mut Context<Self>) -> bool {
        let Some(range) = self.next_match_from(query, start) else {
            self.status = if query.is_empty() {
                "Enter text to find".to_owned()
            } else {
                format!("No matches for {query}")
            };
            self.status_detail = None;
            cx.notify();
            return false;
        };

        self.select_search_match(query, range, cx);
        true
    }

    fn find_next(&mut self, cx: &mut Context<Self>) -> bool {
        let query = self.find_query(cx);
        let start = if self.current_selection_matches(&query) {
            self.selected_range.end
        } else {
            self.cursor_offset()
        };
        self.find_next_from(&query, start, cx)
    }

    fn find_previous(&mut self, cx: &mut Context<Self>) -> bool {
        let query = self.find_query(cx);
        let start = if self.current_selection_matches(&query) {
            self.selected_range.start
        } else {
            self.cursor_offset()
        };
        let Some(range) = self.previous_match_from(&query, start) else {
            self.status = if query.is_empty() {
                "Enter text to find".to_owned()
            } else {
                format!("No matches for {query}")
            };
            self.status_detail = None;
            cx.notify();
            return false;
        };

        self.select_search_match(&query, range, cx);
        true
    }

    fn replace_current(&mut self, cx: &mut Context<Self>) {
        let query = self.find_query(cx);
        if query.is_empty() {
            self.status = "Enter text to replace".to_owned();
            self.status_detail = None;
            cx.notify();
            return;
        }

        if !self.current_selection_matches(&query) {
            self.find_next_from(&query, self.cursor_offset(), cx);
            return;
        }

        let replacement = self.replacement_text(cx);
        let range = self.selected_range.clone();
        let search_start = range.start + replacement.len();
        if self.content.get(range.clone()) != Some(replacement.as_str()) {
            self.push_undo_for_replacement(&range, &replacement);
            self.content =
                self.content[..range.start].to_owned() + &replacement + &self.content[range.end..];
            self.selected_range = search_start..search_start;
            self.selection_reversed = false;
            self.marked_range = None;
            self.dirty = true;
            self.preferred_x = None;
            self.document_did_change();
        }

        if !self.find_next_from(&query, search_start.min(self.content.len()), cx) {
            self.status = "Replaced 1 match".to_owned();
            self.status_detail = None;
            cx.notify();
        }
    }

    fn replace_all(&mut self, cx: &mut Context<Self>) {
        let query = self.find_query(cx);
        if query.is_empty() {
            self.status = "Enter text to replace".to_owned();
            self.status_detail = None;
            cx.notify();
            return;
        }

        let replacement = self.replacement_text(cx);
        let count = self.content.matches(&query).count();
        if count == 0 {
            self.status = format!("No matches for {query}");
            self.status_detail = None;
            cx.notify();
            return;
        }

        let new_content = self.content.replace(&query, &replacement);
        if new_content == self.content {
            self.status = "No replacement changes needed".to_owned();
            self.status_detail = None;
            cx.notify();
            return;
        }

        let full_range = 0..self.content.len();
        self.push_undo_for_replacement(&full_range, &new_content);
        self.content = new_content;
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.dirty = true;
        self.preferred_x = None;
        self.ensure_cursor_visible();
        self.document_did_change();
        self.status = format!(
            "Replaced {count} match{}",
            if count == 1 { "" } else { "es" }
        );
        self.status_detail = None;
        cx.notify();
    }

    fn search_match_label(&self, query: &str) -> String {
        if query.is_empty() {
            return "No query".to_owned();
        }

        let count = self.content.matches(query).count();
        if count == 0 {
            return "No matches".to_owned();
        }

        if self.current_selection_matches(query) {
            let current = self.content[..self.selected_range.start]
                .matches(query)
                .count()
                + 1;
            format!("{current}/{count}")
        } else {
            format!("{count} match{}", if count == 1 { "" } else { "es" })
        }
    }

    fn open_update_download_click(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_update_download(cx);
    }

    fn dismiss_update_banner_click(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_update_banner(cx);
    }

    fn open_update_download(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.update_available.as_ref() else {
            return;
        };

        match updater::open_update_url(&update.url) {
            Ok(()) => {
                self.status = format!("Opened Draft {} release", update.version);
                self.status_detail = Some(update.url.clone());
            }
            Err(err) => {
                self.status = "Could not open update URL".to_owned();
                self.status_detail = Some(err);
            }
        }
        cx.notify();
    }

    fn show_update_available_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.update_available.as_ref() else {
            return;
        };

        let result = MessageDialog::new()
            .set_level(MessageLevel::Info)
            .set_title("Update Available")
            .set_description(format!(
                "Current version: {}\nLatest version: {}\n\nDownload and open the release page now?",
                env!("CARGO_PKG_VERSION"),
                update.version
            ))
            .set_buttons(MessageButtons::YesNo)
            .show();

        if result == MessageDialogResult::Yes {
            self.open_update_download(cx);
        }
    }

    fn show_up_to_date_dialog(&self) {
        MessageDialog::new()
            .set_level(MessageLevel::Info)
            .set_title("Draft Is Up to Date")
            .set_description(format!(
                "Draft {} is already the latest version.",
                env!("CARGO_PKG_VERSION")
            ))
            .show();
    }

    fn show_update_check_failed_dialog(err: &str) {
        MessageDialog::new()
            .set_level(MessageLevel::Error)
            .set_title("Update Check Failed")
            .set_description(err)
            .show();
    }

    fn show_updates_disabled_dialog() {
        MessageDialog::new()
            .set_level(MessageLevel::Info)
            .set_title("Updates Not Enabled")
            .set_description(
                "This build was not configured to check for updates. Build with DRAFT_ENABLE_UPDATES=1 to enable update checks.",
            )
            .show();
    }

    fn dismiss_update_banner(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.update_available.take() else {
            return;
        };

        self.update_dismissed_version = Some(update.version.clone());
        if let Err(err) =
            app_paths::write_config_string(UPDATE_DISMISSED_FILE, update.version.as_bytes())
        {
            self.status = "Could not save update preference".to_owned();
            self.status_detail = Some(err.to_string());
        } else {
            self.status = format!("Dismissed Draft {} update", update.version);
            self.status_detail = None;
        }
        cx.notify();
    }

    fn editor_context_menu(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.settings_menu_open = false;
        let viewport = window.viewport_size();
        let menu_size = size(px(160.), px(176.));
        let padding = px(8.);
        let max_x = (viewport.width - menu_size.width - padding).max(padding);
        let max_y = (viewport.height - menu_size.height - padding).max(padding);
        self.context_menu_position = Some(Point {
            x: event.position.x.max(padding).min(max_x),
            y: event.position.y.max(padding).min(max_y),
        });
        cx.stop_propagation();
        cx.notify();
    }

    fn close_context_menu_click(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu_position = None;
        cx.notify();
    }

    fn undo_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu_position = None;
        self.undo(&Undo, window, cx);
        cx.notify();
    }

    fn redo_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu_position = None;
        self.redo(&Redo, window, cx);
        cx.notify();
    }

    fn cut_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu_position = None;
        self.cut(&Cut, window, cx);
        cx.notify();
    }

    fn copy_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu_position = None;
        self.copy(&Copy, window, cx);
        cx.notify();
    }

    fn paste_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu_position = None;
        self.paste(&Paste, window, cx);
        cx.notify();
    }

    fn select_all_click(
        &mut self,
        _: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu_position = None;
        self.select_all(&SelectAll, window, cx);
        cx.notify();
    }

    fn settings_click(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.settings_menu_open = !self.settings_menu_open;
        cx.notify();
    }
}

impl Focusable for DraftApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn search_field(id: &'static str, input: Entity<SearchInput>, theme: Theme) -> impl IntoElement {
    div()
        .id(id)
        .w(px(180.))
        .h(px(26.))
        .px_2()
        .py(px(3.))
        .border_1()
        .border_color(rgb(theme.control_border))
        .rounded_sm()
        .bg(rgb(theme.editor_bg))
        .text_color(rgb(theme.text))
        .child(input)
}

fn search_bar_button(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .px_2()
        .py(px(3.))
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

fn open_draft_window(cx: &mut App) -> WindowHandle<DraftApp> {
    let bounds = Bounds::centered(None, size(px(900.0), px(650.0)), cx);
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Draft".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(Point {
                        x: px(12.),
                        y: px(12.),
                    }),
                }),
                ..Default::default()
            },
            |_, cx| cx.new(DraftApp::new),
        )
        .unwrap();

    window
        .update(cx, |app, window, cx| {
            window.focus(&app.focus_handle(cx));
            cx.activate(true);
        })
        .unwrap();

    window
}

fn open_paths_in_window(window: WindowHandle<DraftApp>, paths: Vec<PathBuf>, cx: &mut App) {
    if paths.is_empty() {
        return;
    }

    let _ = window.update(cx, |app, window, cx| {
        for path in paths {
            app.load_path(path);
        }
        window.focus(&app.focus_handle(cx));
        window.activate_window();
        cx.activate(true);
        cx.notify();
    });
}

fn open_paths(paths: Vec<PathBuf>, cx: &mut App) {
    if paths.is_empty() {
        return;
    }

    let window = cx
        .window_stack()
        .and_then(|windows| {
            windows
                .into_iter()
                .find_map(|window| window.downcast::<DraftApp>())
        })
        .or_else(|| {
            cx.windows()
                .into_iter()
                .find_map(|window| window.downcast::<DraftApp>())
        })
        .unwrap_or_else(|| open_draft_window(cx));

    open_paths_in_window(window, paths, cx);
}

fn reopen_draft(cx: &mut App) {
    if cx.windows().is_empty() {
        open_draft_window(cx);
        return;
    }

    cx.activate(true);
    if let Some(window) = cx
        .window_stack()
        .and_then(|windows| windows.into_iter().next())
        .or_else(|| cx.windows().into_iter().next())
    {
        let _ = window.update(cx, |_, window, _| window.activate_window());
    }
}

fn main() {
    let app = Application::new().with_assets(EmbeddedAssets);
    let open_url_paths = Rc::new(RefCell::new(Vec::new()));
    let async_app = Rc::new(RefCell::new(None::<AsyncApp>));

    app.on_open_urls({
        let open_url_paths = open_url_paths.clone();
        let async_app = async_app.clone();
        move |urls| {
            let paths: Vec<_> = urls
                .into_iter()
                .filter_map(|url| file_url_to_path(&url))
                .collect();
            if paths.is_empty() {
                return;
            }

            if let Some(async_app) = async_app.borrow().clone() {
                let executor = async_app.foreground_executor().clone();
                executor
                    .spawn(async move {
                        let _ = async_app.update(|cx| open_paths(paths, cx));
                    })
                    .detach();
            } else {
                open_url_paths.borrow_mut().extend(paths);
            }
        }
    });
    app.on_reopen(reopen_draft);
    app.run(move |cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("cmd-n", NewFile, None),
            KeyBinding::new("cmd-t", NewTab, None),
            KeyBinding::new("cmd-w", CloseTab, None),
            KeyBinding::new("cmd-shift-w", CloseWindow, None),
            KeyBinding::new("cmd-m", MinimizeWindow, None),
            KeyBinding::new("ctrl-cmd-f", ToggleFullscreen, None),
            KeyBinding::new("cmd-shift-]", NextTab, None),
            KeyBinding::new("cmd-shift-[", PreviousTab, None),
            KeyBinding::new("cmd-1", SwitchToTab1, None),
            KeyBinding::new("cmd-2", SwitchToTab2, None),
            KeyBinding::new("cmd-3", SwitchToTab3, None),
            KeyBinding::new("cmd-4", SwitchToTab4, None),
            KeyBinding::new("cmd-5", SwitchToTab5, None),
            KeyBinding::new("cmd-6", SwitchToTab6, None),
            KeyBinding::new("cmd-7", SwitchToTab7, None),
            KeyBinding::new("cmd-8", SwitchToTab8, None),
            KeyBinding::new("cmd-9", SwitchToTab9, None),
            KeyBinding::new("cmd-o", OpenFile, None),
            KeyBinding::new("cmd-s", SaveFile, None),
            KeyBinding::new("cmd-shift-s", SaveFileAs, None),
            KeyBinding::new("cmd-f", OpenFind, None),
            KeyBinding::new("cmd-option-f", OpenReplace, None),
            KeyBinding::new("cmd-g", FindNext, None),
            KeyBinding::new("cmd-shift-g", FindPrevious, None),
            KeyBinding::new("enter", FindNext, Some("SearchInput")),
            KeyBinding::new("cmd-enter", ReplaceCurrent, Some("SearchInput")),
            KeyBinding::new("escape", CloseFind, None),
            KeyBinding::new("enter", Enter, None),
            KeyBinding::new("backspace", Backspace, None),
            KeyBinding::new("delete", Delete, None),
            KeyBinding::new("left", Left, None),
            KeyBinding::new("right", Right, None),
            KeyBinding::new("up", Up, None),
            KeyBinding::new("down", Down, None),
            KeyBinding::new("pageup", PageUp, None),
            KeyBinding::new("pagedown", PageDown, None),
            KeyBinding::new("home", Home, None),
            KeyBinding::new("end", End, None),
            KeyBinding::new("cmd-left", Home, None),
            KeyBinding::new("cmd-right", End, None),
            KeyBinding::new("cmd-up", DocumentStart, None),
            KeyBinding::new("cmd-down", DocumentEnd, None),
            KeyBinding::new("shift-left", SelectLeft, None),
            KeyBinding::new("shift-right", SelectRight, None),
            KeyBinding::new("shift-up", SelectUp, None),
            KeyBinding::new("shift-down", SelectDown, None),
            KeyBinding::new("cmd-shift-up", SelectDocumentStart, None),
            KeyBinding::new("cmd-shift-down", SelectDocumentEnd, None),
            KeyBinding::new("cmd-a", SelectAll, None),
            KeyBinding::new("cmd-v", Paste, None),
            KeyBinding::new("cmd-c", Copy, None),
            KeyBinding::new("cmd-x", Cut, None),
            KeyBinding::new("cmd-z", Undo, None),
            KeyBinding::new("cmd-shift-z", Redo, None),
            KeyBinding::new("cmd-y", Redo, None),
            KeyBinding::new("cmd-q", Quit, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &NewFile, cx| {
            if cx.windows().is_empty() {
                open_draft_window(cx);
            }
        });
        cx.set_menus(vec![
            Menu {
                name: "Draft".into(),
                items: vec![
                    MenuItem::action("Check for Updates", CheckForUpdates),
                    MenuItem::separator(),
                    MenuItem::action("Quit Draft", Quit),
                ],
            },
            Menu {
                name: "File".into(),
                items: vec![
                    MenuItem::action("New", NewFile),
                    MenuItem::action("New Tab", NewTab),
                    MenuItem::action("Close Tab", CloseTab),
                    MenuItem::action("Close Window", CloseWindow),
                    MenuItem::action("Open...", OpenFile),
                    MenuItem::action("Save", SaveFile),
                    MenuItem::action("Save As...", SaveFileAs),
                ],
            },
            Menu {
                name: "Window".into(),
                items: vec![
                    MenuItem::action("Minimize", MinimizeWindow),
                    MenuItem::action("Zoom", ZoomWindow),
                    MenuItem::separator(),
                    MenuItem::action("Toggle Full Screen", ToggleFullscreen),
                ],
            },
            Menu {
                name: "Tabs".into(),
                items: vec![
                    MenuItem::action("Next Tab", NextTab),
                    MenuItem::action("Previous Tab", PreviousTab),
                ],
            },
            Menu {
                name: "View".into(),
                items: vec![
                    MenuItem::action("Toggle Line Numbers", ToggleLineNumbers),
                    MenuItem::action("Toggle Footer Line Number", ToggleFooterLineNumber),
                    MenuItem::action("Toggle Autosave Edits", ToggleAutosaveEdits),
                    MenuItem::action("Toggle Light/Dark Theme", ToggleTheme),
                ],
            },
            Menu {
                name: "Edit".into(),
                items: vec![
                    MenuItem::os_action("Undo", Undo, OsAction::Undo),
                    MenuItem::os_action("Redo", Redo, OsAction::Redo),
                    MenuItem::os_action("Cut", Cut, OsAction::Cut),
                    MenuItem::os_action("Copy", Copy, OsAction::Copy),
                    MenuItem::os_action("Paste", Paste, OsAction::Paste),
                    MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
                    MenuItem::separator(),
                    MenuItem::action("Find", OpenFind),
                    MenuItem::action("Find Next", FindNext),
                    MenuItem::action("Find Previous", FindPrevious),
                    MenuItem::action("Find and Replace", OpenReplace),
                    MenuItem::action("Replace", ReplaceCurrent),
                    MenuItem::action("Replace All", ReplaceAll),
                ],
            },
        ]);

        let window = open_draft_window(cx);
        *async_app.borrow_mut() = Some(cx.to_async());
        let paths = open_url_paths.borrow_mut().drain(..).collect();
        open_paths_in_window(window, paths, cx);
    });
}

fn file_url_to_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let path_start = rest.find('/').map(|idx| {
        let host = &rest[..idx];
        if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
            Some(&rest[idx..])
        } else {
            None
        }
    })??;
    let path = path_start
        .split_once(['?', '#'])
        .map_or(path_start, |(path, _)| path);

    Some(PathBuf::from(percent_decode(path)?))
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut idx = 0;

    while idx < bytes.len() {
        match bytes[idx] {
            b'%' => {
                let high = hex_value(*bytes.get(idx + 1)?)?;
                let low = hex_value(*bytes.get(idx + 2)?)?;
                decoded.push((high << 4) | low);
                idx += 3;
            }
            byte => {
                decoded.push(byte);
                idx += 1;
            }
        }
    }

    String::from_utf8(decoded).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{dirty_close_decision, file_url_to_path, DirtyCloseDecision};
    use rfd::MessageDialogResult;
    use std::path::PathBuf;

    #[test]
    fn decodes_file_urls_to_paths() {
        assert_eq!(
            file_url_to_path("file:///Users/me/My%20Note.md"),
            Some(PathBuf::from("/Users/me/My Note.md"))
        );
        assert_eq!(
            file_url_to_path("file://localhost/Users/me/caf%C3%A9.md"),
            Some(PathBuf::from("/Users/me/café.md"))
        );
    }

    #[test]
    fn ignores_non_file_or_remote_urls() {
        assert_eq!(file_url_to_path("https://example.com/note.md"), None);
        assert_eq!(
            file_url_to_path("file://example.com/Users/me/note.md"),
            None
        );
    }

    #[test]
    fn rejects_invalid_percent_encoding() {
        assert_eq!(file_url_to_path("file:///Users/me/bad%ZZ.md"), None);
        assert_eq!(file_url_to_path("file:///Users/me/bad%.md"), None);
    }

    #[test]
    fn maps_dirty_close_dialog_results_to_decisions() {
        assert_eq!(
            dirty_close_decision(&MessageDialogResult::Custom("Save".to_owned())),
            DirtyCloseDecision::Save
        );
        assert_eq!(
            dirty_close_decision(&MessageDialogResult::Custom("Discard".to_owned())),
            DirtyCloseDecision::Discard
        );
        assert_eq!(
            dirty_close_decision(&MessageDialogResult::Cancel),
            DirtyCloseDecision::Cancel
        );
    }

    #[test]
    fn maps_fallback_dirty_close_dialog_results_to_decisions() {
        assert_eq!(
            dirty_close_decision(&MessageDialogResult::Yes),
            DirtyCloseDecision::Save
        );
        assert_eq!(
            dirty_close_decision(&MessageDialogResult::No),
            DirtyCloseDecision::Discard
        );
    }
}
