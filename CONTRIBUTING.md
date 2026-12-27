# Contributing

Thanks for helping improve Draft. Keep changes focused and easy to review.

## Prerequisites

- macOS 15.0 or later with Xcode Command Line Tools installed: `xcode-select --install`
- Blood 0.0.23, the version pinned in `workspace.blood`. See the README for how to install it, then run `export PATH="$HOME/.blood/bin:$PATH"`.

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

`blood test` includes a test that opens an offscreen window. CI runs the same checks on GitHub's macOS runners.

For bundle-related changes, also run:

```sh
scripts/bundle.sh
```

## Pull Requests

- Describe the user-visible change and why it is needed.
- Keep PRs small; separate refactors from behavior changes when practical.
- Include screenshots or screen recordings for UI changes.
- Update README, CHANGELOG, or docs when behavior, setup, or release process changes. Releases are cut from tags as described in the README's Releasing section.
- Note the commands you ran and any checks you could not run.
