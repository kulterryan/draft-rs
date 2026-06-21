# Changelog

All notable changes to Draft will be documented in this file.

## Unreleased

- Add open source project documentation and package metadata.
- Gate update checks behind the `DRAFT_ENABLE_UPDATES` compile-time flag; builds without the flag set skip all update network requests.
- Add dirty-tab close protection: closing a tab with unsaved changes prompts the user to save, discard, or cancel before the tab is removed.

## 0.1.0

- Initial release of Draft, a minimal macOS text editor built with Rust and `gpui`.
