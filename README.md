# Draft

A minimal macOS text editor built with Rust and `gpui`.

## Features

- Multi-tab editing with tab switching and close controls
- New, Open, Save, and Save As file operations with native dialogs via `rfd`
- Custom multiline editor with word wrap and Unicode grapheme-aware cursor movement/deletion
- Mouse selection and scrolling
- Dark/light theme toggle persisted at `~/.better-notes-theme`
- Last opened/saved file persisted at `~/.better-notes-last`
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

## Dependencies

- `gpui`
- `rfd`
- `unicode-segmentation`
