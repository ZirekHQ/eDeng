# eDeng

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](https://www.gnu.org/licenses/gpl-3.0.html)

eDeng turns text into phonemes for speech engines. Language rules live in plain TOML files that native speakers can read and edit. Each rule carries example words that run as tests.

## Status

Early development. The Kurmanji pack reads letters and sounds, places stress, has a small word list, and spells consonant words and short acronyms. It reads dates, times, ordinals, halves and quarters, money, units and titles. It reads plain numbers and decimals. Callers can put notes on spans of the text, such as exact phonemes or a respelling (a note that cannot be applied is listed in `ignored_notes`), and can add their own word list. A language pack can ship a large word list in compiled form. The American English pack reads numbers, dates, times, money and units. The word list format is in [`.github/CONTRIBUTING.md`](https://github.com/ZirekHQ/eDeng/blob/main/.github/CONTRIBUTING.md#word-lists).

## Crates

| Crate | Contents |
| --- | --- |
| `edeng` | The engine. |
| `edeng-normalize` | Number types and number reading. |
| `edeng-testkit` | Runs the examples and golden tests of language packs. |
| `edeng-kmr` | The Kurmanji pack. |
| `edeng-eng` | The American English pack. It reads the golden words, but reads many other words wrong. It is not on crates.io. |
| `edeng-eng-words` | The American English pack with a word list from CMUdict, for about 124,000 words. It is not on crates.io. |
| `edeng-eng-tagger` | A model that picks the reading of an English homograph, such as `read`, from the words around it. It is not on crates.io. |

Releases are pre-releases, and `cargo add` skips them unless you name the version. Once it is on crates.io, run for example `cargo add edeng@0.1.0-alpha.1 edeng-kmr@0.1.0-alpha.1`.

## Development

The workspace holds the library crates under `crates/`. `cargo xtask check` runs every gate. `cargo xtask trace kmr <word>` shows which pass rules and suffixes read a word. `cargo xtask compare-espeak <corpus.txt>` lists the lines that an installed `espeak-ng` reads differently. `cargo xtask compare-file <corpus.txt> <expected.txt>` lists the lines that are not read as a file of expected output says. See [`.github/CONTRIBUTING.md`](https://github.com/ZirekHQ/eDeng/blob/main/.github/CONTRIBUTING.md), which also covers [working with AI tools](https://github.com/ZirekHQ/eDeng/blob/main/.github/CONTRIBUTING.md#working-with-ai-tools-optional).
## Plan

- First users: `dengjen` and `dengjen-nvda`.
- Flagship language: Kurmanji. Then English, Spanish and Arabic.
- Pure Rust, no C library, data bundled with the crate.

## Licence

GPL-3.0-or-later. See [`COPYING`](https://github.com/ZirekHQ/eDeng/blob/main/COPYING) and [`NOTICE`](https://github.com/ZirekHQ/eDeng/blob/main/NOTICE) for the projects eDeng builds on.

Contributions need the [Contributor License Agreement](https://github.com/ZirekHQ/eDeng/blob/main/CLA.md).
