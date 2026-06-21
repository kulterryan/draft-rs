# Contributing

Thanks for helping improve Draft. Keep changes focused and easy to review.

## Prerequisites

- macOS with Xcode Command Line Tools installed: `xcode-select --install`
- Stable Rust from rustup: <https://rustup.rs/>
- Optional for app bundles: `cargo install cargo-bundle`

## Setup

```sh
git clone https://github.com/kulterryan/draft-rs.git
cd draft-rs
cargo run
```

## Verification

Run the checks that match your change before opening a PR:

```sh
cargo fmt --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
```

For bundle-related changes, also run:

```sh
cargo bundle --release
```

## Pull Requests

- Describe the user-visible change and why it is needed.
- Keep PRs small; separate refactors from behavior changes when practical.
- Include screenshots or screen recordings for UI changes.
- Update README, CHANGELOG, or docs when behavior, setup, or release process changes.
- Note the commands you ran and any checks you could not run.
