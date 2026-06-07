mod editor;
mod storage;
mod theme;

use std::{ops::Range, path::PathBuf};

use editor::EditorElement;

use gpui::{
    actions, div, prelude::*, px, rgb, size, App, Application, Bounds, Context, CursorStyle,
    FocusHandle, Focusable, KeyBinding, Menu, MenuItem, MouseButton, MouseDownEvent, OsAction,
    Pixels, Render, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use storage::{read_last_path, write_last_path};
use theme::{read_theme_dark, write_theme, Theme};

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

struct NotesApp {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) content: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) dirty: bool,
    pub(crate) dark_mode: bool,
    pub(crate) status: String,
    pub(crate) selected_range: Range<usize>,
    pub(crate) selection_reversed: bool,
    pub(crate) marked_range: Option<Range<usize>>,
    pub(crate) last_bounds: Option<Bounds<Pixels>>,
    pub(crate) last_lines: Vec<editor::LineLayoutCache>,
    pub(crate) is_selecting: bool,
    pub(crate) preferred_x: Option<Pixels>,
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

    pub(crate) fn theme(&self) -> Theme {
        Theme::new(self.dark_mode)
    }

    fn status_path(&self) -> String {
        self.path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Untitled".to_owned())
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
                            .child(EditorElement::new(cx.entity())),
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
        cx.set_menus(vec![
            Menu {
                name: "Better Notes".into(),
                items: vec![MenuItem::action("Quit Better Notes", Quit)],
            },
            Menu {
                name: "File".into(),
                items: vec![
                    MenuItem::action("New", NewFile),
                    MenuItem::action("Open...", OpenFile),
                    MenuItem::action("Save", SaveFile),
                    MenuItem::action("Save As...", SaveFileAs),
                ],
            },
            Menu {
                name: "Edit".into(),
                items: vec![
                    MenuItem::os_action("Cut", Cut, OsAction::Cut),
                    MenuItem::os_action("Copy", Copy, OsAction::Copy),
                    MenuItem::os_action("Paste", Paste, OsAction::Paste),
                    MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
                ],
            },
        ]);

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
