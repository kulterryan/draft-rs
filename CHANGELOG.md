# Changelog

All notable changes to Draft will be documented in this file.

## Unreleased

## 0.2.0 - 2026-12-28

Draft is now a Blood app. The Rust and gpui implementation has been removed.

### Added

- Blood 0.0.23 rewrite: the app lives in `app/`, with text, layout, storage and AppKit packages in `packages/`. Build with `blood` and `scripts/bundle.sh`, which produces `target/blood/Draft.app`.
- Native macOS menus for app, file, tabs, view, edit and window actions.
- Dirty-tab close protection: closing a tab with unsaved changes asks to save, discard or cancel.
- Save As asks before replacing an existing file when `.txt` was added to the typed name.
- Autosave also saves edited tabs that have been switched away from.
- Closing the window keeps each tab's undo history until quit.
- Tab inserts a tab; Shift with Home, End, Page Up and Page Down, and Cmd+Shift with the arrow keys, extends the selection.
- Tab strip scrolls by whole tabs.
- Open source project documentation, issue and pull-request templates, and package metadata.
- Tag-driven release pipeline that runs the checks and tests, builds a bundle with update checks enabled, publishes `Draft-macos.zip` with a SHA-256 checksum, and writes the release notes from this changelog.

### Changed

- Requires macOS 15.0 or later. The Blood toolchain is for Apple Silicon only.
- Edit shortcuts are handled by the editor, including Cmd+Z, Cmd+Shift+Z, Cmd+Y, Cmd+X, Cmd+C, Cmd+V and Cmd+A.
- Update checks are gated behind the `DRAFT_ENABLE_UPDATES` build flag; builds without it make no update network requests.
- Removed the Rust and gpui sources, Cargo files, vendored `block` crate, Rust toolchain files and Rust-only assets.

### Known limits

- A key typed within about 0.1 seconds of a system-initiated quit, such as logging out, can be lost.
- Files around 5 MB with wrapped tabbed or CJK lines can take 1–2 seconds per resize, and a single long CJK line can take about 2 seconds per keystroke.
- Blood is pre-alpha, so future toolchain updates may require code changes.

## 0.1.0

- Initial release of Draft, a minimal macOS text editor built with Rust and `gpui`.
