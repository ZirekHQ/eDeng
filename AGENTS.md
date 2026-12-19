# eDeng

Rust library that turns text into phonemes for speech engines. Language rules live in TOML data files with examples that double as tests. First users: `dengjen` and `dengjen-nvda`. Flagship language: Kurmanji. Human contributors: see [`.github/CONTRIBUTING.md`](.github/CONTRIBUTING.md), which lists the optional steps for working with AI tools.

# Rust Standards
- Return `Result`; no `.unwrap()`/`.expect()`/panics on reachable paths outside `#[cfg(test)]`. Clippy denies them in `Cargo.toml`.
- The library is `#![forbid(unsafe_code)]`.
- No `#[allow]` to clear a lint; fix the code.
- No comments by default; no commented-out code. Doc comments state the contract.

# Language data
- One TOML file per language. Each rule carries example words that run as tests.
- Errors name the file and the line.

# Layout
- `crates/edeng` (engine), `crates/edeng-normalize`, `crates/edeng-testkit`, `crates/edeng-kmr`, `crates/edeng-eng`, `crates/edeng-eng-words`, `crates/edeng-eng-tagger`; repository tasks in `xtask`.
- MSRV is Rust 1.85.

# Provenance
These rules apply to all engine code.
- Do not read `dengjen`'s `kurmanji-phonemizer/src/`. The one exception is its `#[cfg(test)]` blocks.
- Do not read any eSpeak source, including the ports `espeak-ng-rs` and `espeak-ng-oxide`.
- Issue text is the public description of the behaviour. The other allowed sources are the design note ([`docs/design.md`](docs/design.md)), public specifications, and test tables in this repository and `dengjen`'s `tests/*.tsv`.
- From `dengjen`, use only:
  - the `tests/*.tsv` files;
  - the `#[cfg(test)]` blocks, extracted with `git -C <dengjen> show origin/main:<file> | awk '/#\[cfg\(test\)\]/{t=1} t'`;
  - the built crate, run as a black box.
- Put eSpeak-derived material only in `crates/edeng-kmr/`. It is the one GPL-3.0-or-later crate; everything else is MPL-2.0.

# Verification gates
- `cargo xtask check`: format, lint, test (doctests included), `wasm32` build, fuzz target type-check and data audit.
- Never edit a test to make it pass.

# Docs
- Keep docs current in the same change as the code: `README.md`, `CHANGELOG.md`, `AGENTS.md`, `.github/CONTRIBUTING.md` and doc comments.
- `docs/antora.yml` and `docs/modules/ROOT/` are an Antora component. A new page goes into `docs/modules/ROOT/nav.adoc`.
- Put each design decision that outlasts the change in [`docs/design.md`](docs/design.md): the choice, the alternatives considered, and why. Specs and plans from an AI session stay out of the repository.

# Git
- Conventional Commit titles with the issue id: `fix: subject (#123)` or `NO_ISSUE`. Branches `<type>/<issue>_<snake_case>`.
- Update `CHANGELOG.md` under `[Unreleased]`.
