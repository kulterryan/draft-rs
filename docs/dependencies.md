# Dependencies

Draft uses a local Cargo patch for `block`:

```toml
[patch.crates-io]
block = { path = "vendor/block-0.1.6" }
```

## Vendored `block` Patch

The crate at `vendor/block-0.1.6` is a vendored copy of the upstream `block` 0.1.6 crate. It exists as a compatibility patch for the macOS Objective-C block support used through the app's GUI dependency stack.

The vendored crate is used only as a patched dependency pulled in by `[patch.crates-io]`; it is not listed directly in `[dependencies]`. Its upstream `Cargo.toml` declares a `[dev-dependencies]` path entry (`test_utils`) referencing a local `test_utils/` directory that does not exist in this repository. That path is a dev-only dependency of the vendored crate itself and is not part of the Draft application build; it is never compiled when building or testing Draft.

Keep this patch narrow. It should only carry compatibility changes needed for this project to build and run on supported macOS/Rust toolchains.

## License and Provenance

The upstream `block` crate metadata lists Steven Sheldon as author and MIT as the license. The vendored copy retains the upstream README and Cargo metadata so provenance stays visible.

Draft itself is MIT licensed. Keep third-party license notices intact when updating vendored code.

## Maintenance Guidance

- Prefer removing the patch when upstream dependencies no longer require it.
- When changing the vendored crate, document why the local change is still needed.
- Compare against the upstream `block` 0.1.6 source before refreshing the vendor copy.
- After dependency changes, run `cargo metadata --locked --no-deps`, `cargo build`, and `cargo test` as appropriate.
