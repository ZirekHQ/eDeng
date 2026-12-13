# eDeng

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](https://www.gnu.org/licenses/gpl-3.0.html)

eDeng turns text into phonemes for speech engines. Language rules live in plain TOML files that native speakers can read and edit. Each rule carries example words that run as tests.

## Status

Early development. The engine (`edeng`) and number reading (`edeng-normalize`) work, but there is no language pack yet. The Kurmanji pack comes next.

## Plan

- First users: `dengjen` and `dengjen-nvda`.
- Flagship language: Kurmanji. Then English, Spanish and Arabic.
- Pure Rust, no C library, data bundled with the crate.

## Licence

GPL-3.0-or-later. See [`COPYING`](COPYING) and [`NOTICE`](NOTICE) for the projects eDeng builds on.
