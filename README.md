# Better Notes

A minimal macOS notepad-like app built with Rust, `eframe`, and `egui`.

## Features

- Multiline text editor
- New, Open, Save, and Save As actions
- Native file dialogs via `rfd`
- Dirty indicator for unsaved changes
- Current file path and status bar
- macOS-friendly shortcuts: Cmd+N, Cmd+O, Cmd+S, Cmd+Shift+S

## Run

```sh
cargo run
```

## Progress

- Scaffold created and project files are present.
- Rust binaries found at `/Users/kulterryan/.cargo/bin/cargo` and `/Users/kulterryan/.cargo/bin/rustc`.
- `cargo check` was attempted with the absolute cargo path.
- `cargo check` is currently blocked by a crates.io SSL timeout downloading `config.json`.
- Offline check failed because `eframe` is not cached.
- Next steps: run `source ~/.cargo/env`, then `cargo check` and `cargo run` when network access is available.
