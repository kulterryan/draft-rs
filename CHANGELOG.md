# Changelog

All notable changes to Draft will be documented in this file.

## Unreleased

- Rewrite Draft in Blood 0.0.23. Build with `blood` and `scripts/bundle.sh` instead of Cargo; the app bundle is now written to `target/blood/Draft.app`. The Rust sources remain in `src/` for reference.
- Save As asks before replacing an existing file when `.txt` was added to the typed name.
- Autosave also saves edited tabs that you have switched away from.
- Closing the window keeps each tab's undo history until you quit.
- The Tab key inserts a tab.
- The tab strip scrolls by whole tabs.
- Shift with Home, End, Page Up and Page Down, and Cmd+Shift with the arrow keys, extends the selection.
- Add open source project documentation and package metadata.
- Gate update checks behind the `DRAFT_ENABLE_UPDATES` compile-time flag; builds without the flag set skip all update network requests.
- Add dirty-tab close protection: closing a tab with unsaved changes prompts the user to save, discard, or cancel before the tab is removed.

## 0.1.0

- Initial release of Draft, a minimal macOS text editor built with Rust and `gpui`.
