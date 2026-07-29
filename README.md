# Draft

A minimal macOS text editor built with Rust and `gpui`.

## Features

- Multi-tab editing with tab switching, close controls, and a responsive tab bar: tab widths shrink proportionally to the available space (clamped between 72 px and 180 px) and the strip scrolls horizontally when many tabs are open; each tab badge shows the Command key icon followed by the tab number (1–9)
- New, Open, Save, and Save As file operations for `.txt`, `.md`, and `.markdown` files with native dialogs via `rfd`; untitled saves default to `.txt`
- Files can also be opened from Finder using Open With or by double-clicking associated `.txt`, `.md`, and `.markdown` documents
- Custom titlebar with native traffic lights, draggable titlebar regions, macOS double-click titlebar behavior, the active file name centered, and common actions in a Settings dropdown
- Custom multiline editor with word wrap and Unicode grapheme-aware cursor movement/deletion
- Mouse selection with single-click placement, Shift+click extension, double-click word selection, and triple-click paragraph selection; dragging after a double- or triple-click expands the selection in word or paragraph granularity; dragging outside the editor viewport autoscrolls continuously
- Mouse wheel scrolling and a vertical scrollbar (click track to page-scroll, drag thumb to scroll freely)
- Optional line-number gutter, footer current-line display, and file-backed edit autosave, with view preferences persisted at `$XDG_CONFIG_HOME/draft-app/view-settings` or `~/.config/draft-app/view-settings`
- Dark/light theme toggle persisted at `$XDG_CONFIG_HOME/draft-app/theme` or `~/.config/draft-app/theme`
- Last opened/saved file persisted at `$XDG_CONFIG_HOME/draft-app/last-path` or `~/.config/draft-app/last-path`
- Open tabs, active tab, untitled draft contents, and dirty file-backed buffers persisted at `$XDG_CONFIG_HOME/draft-app/notes-session` plus draft files under `$XDG_CONFIG_HOME/draft-app/notes-session-drafts/`
- Dirty indicators for unsaved changes in tab titles, the footer path, and the native macOS edited dot in the close button
- Status bar with current file path, current line number, save state, and latest action/error message
- Native macOS menus for app, file, tab, view, edit, and window actions
- IME support through GPUI input handling and marked text ranges

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| Cmd+N | New file |
| Cmd+T | New tab |
| Cmd+W | Close tab |
| Cmd+Shift+W | Close window |
| Cmd+Shift+] | Next tab |
| Cmd+Shift+[ | Previous tab |
| Cmd+1 ... Cmd+9 | Switch to tab 1 ... 9 |
| Cmd+O | Open file |
| Cmd+S | Save file |
| Cmd+Shift+S | Save as |
| Cmd+Z | Undo |
| Cmd+Shift+Z / Cmd+Y | Redo |
| Cmd+A | Select all |
| Cmd+C | Copy |
| Cmd+X | Cut |
| Cmd+V | Paste |
| Cmd+M | Minimize window |
| Ctrl+Cmd+F | Toggle full screen |
| Cmd+Q | Quit |
| Enter | Insert newline |
| Backspace | Delete previous grapheme or selection |
| Delete | Delete next grapheme or selection |
| Left / Right / Up / Down | Move cursor |
| Page Up / Page Down | Move cursor by one page |
| Shift+Left / Shift+Right | Extend selection |
| Home / End | Move to line start/end |

## Requirements

Draft's supported and automated build target is macOS only.

- Xcode Command Line Tools: `xcode-select --install`
- Rust via rustup

`rust-toolchain.toml` pins Rust 1.96.0 with `rustfmt` and `clippy`. rustup automatically selects that toolchain in this repository. If it is not installed, run:

```sh
rustup toolchain install 1.96.0 --component rustfmt --component clippy
```

## Development

Run the app locally:

```sh
cargo run --locked
```

The debug executable is written to `target/debug/Draft`. To build without running:

```sh
cargo build --locked
```

## Checks

CI runs these checks:

```sh
cargo fmt --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
```

After Cargo manifest or dependency changes, also run:

```sh
cargo metadata --locked --no-deps
```

## Release Build

Build the release executable:

```sh
cargo build --release --locked
```

The release executable is written to `target/release/Draft`.

## macOS App Bundle

Install `cargo-bundle` once:

```sh
cargo install cargo-bundle --version 0.11.0 --locked
```

Build `Draft.app` with the configured macOS icon and document bindings for `.txt`, `.md`, and `.markdown` files:

```sh
cargo app --locked
```

`cargo app --locked` is an alias for `cargo bundle --release --locked`. The app bundle is written to `target/release/bundle/osx/Draft.app`.

Builds are host-native. There is no universal binary workflow.

## Update Metadata

Ordinary local builds disable update checks. Release/update builds can enable them by embedding metadata at compile time:

- `DRAFT_ENABLE_UPDATES`: set to `1` to enable update checks
- `DRAFT_UPDATE_REPO`: GitHub repository used for release update checks, in `owner/repository` form
- `DRAFT_BUILD_SHA`: commit SHA for the build

Build an app bundle with update metadata:

```sh
DRAFT_ENABLE_UPDATES=1 \
DRAFT_UPDATE_REPO=owner/repository \
DRAFT_BUILD_SHA="$(git rev-parse HEAD)" \
cargo app --locked
```

These variables are compile-time settings; changing them requires rebuilding.

## Persistence

Draft stores app state under `$XDG_CONFIG_HOME/draft-app/` when `XDG_CONFIG_HOME` is set and non-empty, otherwise under `~/.config/draft-app/`. Existing legacy files at `~/.better-notes-theme`, `~/.better-notes-last`, and `~/.better-notes-session` are copied into the new location on first read if the new file does not exist; legacy files are not deleted.

Session state uses `notes-session` as a manifest and stores recoverable draft contents in `notes-session-drafts/`. Untitled tabs and dirty file-backed edits restore after relaunch. The Autosave Edits setting writes dirty file-backed tabs to their existing paths automatically; untitled tabs remain recoverable drafts until saved manually.

## Dependencies

- `gpui` — UI framework
- `open` — opens URLs in the default browser
- `rfd` — native file dialogs
- `semver` — version parsing for update checks
- `serde` — serialization/deserialization for persisted settings
- `unicode-segmentation` — grapheme-aware cursor movement and deletion
- `ureq` — HTTP client used for the optional release update check

See [docs/dependencies.md](docs/dependencies.md) for the vendored `block` compatibility patch.

## Project Docs

- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)

## License

Draft is licensed under the [MIT License](LICENSE).
