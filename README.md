# Draft

A minimal macOS text editor written in [Blood](https://github.com/anomalyco/blood). Blood is pre-alpha, so expect its tooling to change.

## Features

- Multi-tab editing with tab switching, close controls, and a responsive tab bar: tab widths shrink proportionally to the available space (clamped between 72 px and 180 px) and the strip scrolls horizontally when many tabs are open; each tab badge shows the Command key icon followed by the tab number (1–9)
- New, Open, Save, and Save As file operations for `.txt`, `.md`, and `.markdown` files with native dialogs; untitled saves default to `.txt`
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
- IME support through marked text composition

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
| Tab | Insert a tab |
| Backspace | Delete previous grapheme or selection |
| Delete | Delete next grapheme or selection |
| Left / Right / Up / Down | Move cursor |
| Page Up / Page Down | Move cursor by one page |
| Cmd+Left / Cmd+Right | Move to line start/end |
| Cmd+Up / Cmd+Down | Move to document start/end |
| Home / End | Move to line start/end |
| Shift with any movement key above | Extend selection |

## Requirements

Draft's supported and automated build target is macOS only. It needs macOS 15.0 or later.

- Xcode Command Line Tools: `xcode-select --install`
- The Blood toolchain, version 0.0.23 (the version pinned in `workspace.blood`)

Install Blood from a downloaded copy of the installer at its v0.0.23 tag, with its checksum verified:

```sh
curl -fsSLO https://github.com/anomalyco/blood/raw/v0.0.23/tools/install/install.sh
echo "efcfc001edd1fe2ca77705a0efbed7b780ce7efc7516ed6d64ec13699e1c6fc3  install.sh" | shasum -a 256 -c -
sh install.sh --version 0.0.23
export PATH="$HOME/.blood/bin:$PATH"
```

The installer verifies the toolchain archive against the release's `SHA256SUMS.txt`. Its prebuilt macOS toolchain is for Apple Silicon (arm64).

## Development

Fetch the packages pinned in `package.lock` once, and again whenever that file changes:

```sh
blood pkg fetch
```

Run the app locally:

```sh
blood run draft.main
```

To build a debug executable without running it:

```sh
blood build draft.main --dev -o target/blood/draft-dev
```

## Checks

CI runs these checks:

```sh
blood check
blood lint
blood test
```

`blood test` includes a test that opens an offscreen window. It runs on a developer Mac and in CI on GitHub's macOS runners.

## macOS App Bundle

Build an ad-hoc signed `Draft.app` with the app icon and document bindings for `.txt`, `.md`, and `.markdown` files:

```sh
scripts/bundle.sh
```

The release build is written to `target/blood/Draft.app`, or to `DRAFT_APP` when set (a relative path is relative to the directory you run the script from). The new app replaces the old one only after it is complete. Builds are host-native. There is no universal binary workflow. Tagged releases are built and published by the [release pipeline](#releasing).

## Update Metadata

Ordinary local builds disable update checks. `scripts/bundle.sh` can enable them by compiling metadata into the app:

- `DRAFT_ENABLE_UPDATES`: `1` or `true` to enable update checks, `0` or `false` to disable them
- `DRAFT_UPDATE_REPO`: GitHub repository used for release update checks, in `owner/repository` form
- `DRAFT_BUILD_SHA`: commit SHA for the build, in hexadecimal

Build an app bundle with update metadata:

```sh
DRAFT_ENABLE_UPDATES=1 \
DRAFT_UPDATE_REPO=owner/repository \
DRAFT_BUILD_SHA="$(git rev-parse HEAD)" \
scripts/bundle.sh
```

The script builds a copy of the sources in a temporary directory and writes these values into that copy's `packages/store/build_info.blood`, so your working tree is never modified and several runs can go at once. Changing them requires rebuilding. The release pipeline enables update checks with these values.

## Releasing

Releases are built and published by [`.github/workflows/release.yml`](.github/workflows/release.yml) when a tag matching `v*` is pushed.

1. Set the version to `X.Y.Z` in `assets/Info.plist` (`CFBundleShortVersionString` and `CFBundleVersion`), `packages/store/build_info.blood` and `SECURITY.md`.
2. Move the `Unreleased` entries in `CHANGELOG.md` under a `## X.Y.Z - YYYY-MM-DD` heading. The workflow uses that section as the GitHub release notes and fails if it is missing or empty.
3. Verify the metadata locally, commit the changes, then tag and push:

   ```sh
   scripts/verify-release.sh vX.Y.Z
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

The workflow verifies the tag against the app version and changelog, installs the pinned Blood toolchain, runs `blood check`, `blood lint` and `blood test`, and builds `Draft.app` with update checks enabled. It publishes `Draft-macos.zip` and `Draft-macos.zip.sha256` on the GitHub release, with the changelog section as the release notes. Tags containing a hyphen, such as `v0.2.0-rc.1`, are published as prereleases.

The app is ad-hoc signed, not notarized.

## Persistence

Draft stores app state under `$XDG_CONFIG_HOME/draft-app/` when `XDG_CONFIG_HOME` is set and non-empty, otherwise under `~/.config/draft-app/`. Existing legacy files at `~/.better-notes-theme`, `~/.better-notes-last`, and `~/.better-notes-session` are copied into the new location on first read if the new file does not exist; legacy files are not deleted.

Session state uses `notes-session` as a manifest and stores recoverable draft contents in `notes-session-drafts/`. Untitled tabs and dirty file-backed edits restore after relaunch. The Autosave Edits setting writes dirty file-backed tabs to their existing paths automatically; untitled tabs remain recoverable drafts until saved manually.

## Layout

- `app/` — the application (`draft.main`)
- `packages/core` — text buffer, selection, editing and undo
- `packages/layout` — word wrap, hit testing and window geometry
- `packages/store` — settings, session and document files, update-release parsing
- `packages/native` — AppKit bridge for menus, alerts and Finder opens

## Dependencies

Draft depends on the Blood packages `ui`, `ui.app`, `ui.desktop` and `semver`, fetched from the Blood repository and pinned in `package.lock`.

See [docs/dependencies.md](docs/dependencies.md) for details.

## Project Docs

- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)

## License

Draft is licensed under the [MIT License](LICENSE).
