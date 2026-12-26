# Dependencies

Draft is written in Blood 0.0.23, the toolchain version pinned in `workspace.blood`. Blood is pre-alpha.

## Blood packages

Draft's packages (`app`, `packages/core`, `packages/layout`, `packages/store`, `packages/native`) have these external dependencies, declared in each `package.blood`:

- `ui`, `ui.app` and `ui.desktop`: window, UI and desktop services, used by `app`
- `semver`: version parsing for update checks, used by `draft.store`

`package.lock` pins them to the Blood repository (`https://github.com/anomalyco/blood.git`) at tag `v0.0.23`, with a commit and content hash for each. Commit `package.lock` with any dependency change.

`ui`, `ui.app` and `ui.desktop` may call native code, so `app/package.blood` allows it for them explicitly. Keep such permissions narrow and review them when updating.

## Native code

`packages/native` compiles `mac/draft_mac.m` and links AppKit and Foundation. It provides the app menus, alerts, right-click menu, Finder opens and update-check requests that `ui` does not expose.

## Rust sources

The Rust sources in `src/`, `Cargo.toml` and `Cargo.lock` remain as the reference for the rewrite and are not built by CI or the release workflow. The `block` compatibility patch in `vendor/block-0.1.6` belongs to that Cargo build only, and Draft in Blood does not use it. Remove it with the Rust sources.

## License and Provenance

The vendored `block` crate is a copy of upstream `block` 0.1.6 (author Steven Sheldon, MIT). It retains the upstream README and Cargo metadata so provenance stays visible.

Draft itself is MIT licensed. Keep third-party license notices intact when updating vendored code.

## Maintenance Guidance

- When changing dependencies, run `blood check`, `blood lint` and `blood test`.
- Compare `package.lock` before and after an update, and review what changed.
