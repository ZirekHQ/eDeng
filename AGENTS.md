# eDeng

Rust library that turns text into phonemes for speech engines. Language rules live in TOML data files with examples that double as tests. First users: `dengjen` and `dengjen-nvda`. Flagship language: Kurmanji. Human contributors: see [`.github/CONTRIBUTING.md`](.github/CONTRIBUTING.md).

# Rust Standards
- Return `Result`; no `.unwrap()`/`.expect()`/panics on reachable paths outside `#[cfg(test)]`. Clippy denies them in `Cargo.toml`.
- The library is `#![forbid(unsafe_code)]`.
- No `#[allow]` to clear a lint; fix the code.
- No comments by default; no commented-out code. Doc comments state the contract.

# Language data
- One TOML file per language. Each rule carries example words that run as tests.
- Errors name the file and the line.

# Verification gates
- `cargo fmt --all -- --check`
- `cargo clippy --locked --all-targets -- -D warnings`
- `cargo test --locked --release --no-fail-fast`
- Never edit a test to make it pass.

# Docs
- Keep docs current in the same change as the code: `README.md`, `CHANGELOG.md`, `AGENTS.md`, `.github/CONTRIBUTING.md` and doc comments.

# Git
- Conventional Commit titles with the issue id: `fix: subject (#123)` or `NO_ISSUE`. Branches `<type>/<issue>_<snake_case>`.
- Update `CHANGELOG.md` under `[Unreleased]`.
