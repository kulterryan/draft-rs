# Contributing

Thanks for helping improve Draft. Keep changes focused and easy to review.

## Prerequisites

- macOS 15.0 or later with Xcode Command Line Tools installed: `xcode-select --install`
- Blood 0.0.22, the version pinned in `workspace.blood`. See the README for how to install it, then run `export PATH="$HOME/.blood/bin:$PATH"`.

Blood is pre-alpha, so its tooling may change.

## Setup

```sh
git clone https://github.com/kulterryan/draft-rs.git
cd draft-rs
blood pkg fetch
blood run draft.main
```

## Verification

Run the checks that match your change before opening a PR:

```sh
blood check
blood lint
blood test
```

`blood test` includes a test that opens an offscreen window. CI runs the same checks, but this test has not been confirmed on GitHub's macOS runners.

For bundle-related changes, also run:

```sh
scripts/bundle.sh
```

## Rust sources

The Rust sources in `src/`, along with the Cargo files, remain for now as the reference for the rewrite. Draft is built from the Blood code in `app/` and `packages/`; do not change `src/` to change the app.

## Pull Requests

- Describe the user-visible change and why it is needed.
- Keep PRs small; separate refactors from behavior changes when practical.
- Include screenshots or screen recordings for UI changes.
- Update README, CHANGELOG, or docs when behavior, setup, or release process changes.
- Note the commands you ran and any checks you could not run.
