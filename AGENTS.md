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
- Word lists are `words.tsv` and `volunteers.tsv`. Each needs a `[[data]]` entry. `words.tsv` is read first. The same word with the same condition in both is an error. `words.bin` covers every declared list.

# Layout
- `crates/edeng` (engine), `crates/edeng-normalize`, `crates/edeng-testkit`, `crates/edeng-kmr`, `crates/edeng-eng`, `crates/edeng-eng-words`, `crates/edeng-eng-tagger`, `crates/edeng-eng-gb`, `crates/edeng-arb`, `crates/edeng-template` (the pack that `cargo xtask new-pack` and `new-language` copy), `crates/edeng-wasm` (the engine in a browser); repository tasks in `xtask`; draft packs that no release ships in `drafts`.
- MSRV is Rust 1.85.
- Architecture: [`architecture.adoc`](docs/modules/ROOT/pages/architecture.adoc) for this repository, and the org-wide [architecture page](https://github.com/ZirekHQ/.github/blob/main/docs/architecture.md). Read both before you add a crate or move a feature. Update `architecture.adoc` in the same change, and the org page in a linked pull request in `ZirekHQ/.github`.

# Provenance
These rules apply to all engine code.
- Do not read `dengjen`'s `kurmanji-phonemizer/src/`. The one exception is its `#[cfg(test)]` blocks.
- Do not read any eSpeak source, including the ports `espeak-ng-rs` and `espeak-ng-oxide`.
- Issue text is the public description of the behaviour. The other allowed sources are the design note ([`docs/design.md`](docs/design.md)), public specifications, and test tables in this repository and `dengjen`'s `tests/*.tsv`.
- From `dengjen`, use only:
  - the `tests/*.tsv` files;
  - the `#[cfg(test)]` blocks, extracted with `git -C <dengjen> show origin/main:<file> | awk '/#\[cfg\(test\)\]/{t=1} t'`;
  - the built crate, run as a black box.
- Add no new eSpeak-derived material. The current Kurmanji data stays in `crates/edeng-kmr/` until the clean pack replaces it. It is the one GPL-3.0-or-later crate; everything else is MPL-2.0.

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

# Org rules
These hold in every ZirekHQ repository. The reasons are in the [decision records](https://github.com/ZirekHQ/.github/blob/main/docs/decisions/README.md); the full list is [`ZirekHQ/.github/AGENTS.md`](https://github.com/ZirekHQ/.github/blob/main/AGENTS.md). If a rule here and a rule above disagree, open an issue in `ZirekHQ/.github` instead of choosing one.
- Nothing derived from eSpeak NG outside espeak-ng-oxide and the current Kurmanji data in eDeng's `edeng-kmr`: no code, data files, rules or recorded output.
- espeak-ng-oxide is a bridge for languages eDeng lacks: only dengjen's `espeak` feature reaches it, App Store builds leave it out, and it retires one language at a time.
- Text-to-phoneme rules, lexicons and normalization belong in eDeng. dengjen picks a language's phonemizer only in `dengjen-phonemizer`.
- eDeng is MPL-2.0 (`edeng-kmr` GPL until the clean pack). App Store builds use only permissive or MPL-2.0 dependencies.
- Every language data file names its real source and licence.
- A language moves to eDeng only with voices trained on its sound set.
- Each feature has one owning repository; check the [ownership table](https://github.com/ZirekHQ/.github/blob/main/docs/architecture.md#who-owns-what) before adding one.
