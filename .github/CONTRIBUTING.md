# Contributing to eDeng

eDeng turns text into phonemes for speech engines. Language rules live in plain data files, so
native speakers can improve a language without writing Rust. The project is GPL-3.0-or-later;
contributions are accepted under the same licence.

## Set up

    git clone https://github.com/ZirekHQ/eDeng
    cd eDeng
    cargo build --release

## Before you open a PR

Run the gates CI runs:

    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked --release --no-fail-fast
    GH_TOKEN="$(gh auth token)" zizmor .    # after workflow changes; no token skips the online audits

## Tests

Add a test with every fix, named for the behaviour. Never edit a test to make it pass; fix the code.

## Keep docs up to date

Update docs in the same PR as the code: `README.md`, `CHANGELOG.md`, `AGENTS.md`, the pages under
`docs/` and doc comments. A renamed crate, feature, flag, command or workflow changes everywhere it
appears.

## Commits and PRs

We squash-merge, so the PR title becomes the commit on `main`. Use a Conventional Commit title with
the issue id: `fix: read the Kurmanji ê after a consonant (#123)`, or `NO_ISSUE` when none exists.

Branch names: `<type>/<issue>_<snake_case_description>`, for example `fix/123_kurmanji_e`.

Record user-visible changes under `## [Unreleased]` in `CHANGELOG.md`.

## Commit signing (recommended)

Signed commits are marked Verified on GitHub. See
[GitHub's guide](https://docs.github.com/en/authentication/managing-commit-signature-verification).

## Licence and attribution

Keep the copyright notices in `NOTICE` and in source headers when you copy or convert code or data.
