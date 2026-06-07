# Draft

A minimal macOS text editor built with Rust and `gpui`.

## Features

- Multi-tab editing with tab switching and close controls
- New, Open, Save, and Save As file operations with native dialogs via `rfd`
- Custom multiline editor with word wrap and Unicode grapheme-aware cursor movement/deletion
- Mouse selection with single-click placement, Shift+click extension, double-click word selection, and triple-click paragraph selection; dragging after a double- or triple-click expands the selection in word or paragraph granularity; dragging outside the editor viewport autoscrolls continuously
- Mouse wheel scrolling and a vertical scrollbar (click track to page-scroll, drag thumb to scroll freely)
- Dark/light theme toggle persisted at `$XDG_CONFIG_HOME/draft-app/theme` or `~/.config/draft-app/theme`
- Last opened/saved file persisted at `$XDG_CONFIG_HOME/draft-app/last-path` or `~/.config/draft-app/last-path`
- Open file-backed tabs and active tab persisted at `$XDG_CONFIG_HOME/draft-app/notes-session` or `~/.config/draft-app/notes-session`
- Dirty indicators for unsaved changes in the toolbar, tab titles, and status path
- Status bar with current file path and latest action/error message
- Native macOS menus for app, file, tab, and edit actions
- IME support through GPUI input handling and marked text ranges

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| Cmd+N | New file |
| Cmd+T | New tab |
| Cmd+W | Close tab |
| Cmd+Shift+] | Next tab |
| Cmd+Shift+[ | Previous tab |
| Cmd+O | Open file |
| Cmd+S | Save file |
| Cmd+Shift+S | Save as |
| Cmd+Z | Undo |
| Cmd+A | Select all |
| Cmd+C | Copy |
| Cmd+X | Cut |
| Cmd+V | Paste |
| Cmd+Q | Quit |
| Enter | Insert newline |
| Backspace | Delete previous grapheme or selection |
| Delete | Delete next grapheme or selection |
| Left / Right / Up / Down | Move cursor |
| Shift+Left / Shift+Right | Extend selection |
| Home / End | Move to line start/end |

## Run

```sh
cargo run
```

## Release Build

```sh
cargo build --release
```

## Persistence

Draft stores app state under `$XDG_CONFIG_HOME/draft-app/` when `XDG_CONFIG_HOME` is set and non-empty, otherwise under `~/.config/draft-app/`. Existing legacy files at `~/.better-notes-theme`, `~/.better-notes-last`, and `~/.better-notes-session` are copied into the new location on first read if the new file does not exist; legacy files are not deleted.

## Dependencies

- `gpui`
- `rfd`
- `unicode-segmentation`
