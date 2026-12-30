# eDeng

[![License: MPL-2.0](https://img.shields.io/badge/license-MPL--2.0-blue.svg)](https://mozilla.org/MPL/2.0/)

eDeng turns text into phonemes for speech engines. Language rules live in plain TOML files that native speakers can read and edit. Each rule carries example words that run as tests.

## Why eDeng

eDeng replaces eSpeak NG's text-to-phoneme job. Its engine and packs hold nothing derived from eSpeak, and their MPL-2.0 licence lets apps ship in app stores, which eSpeak NG's GPL does not. The one exception is the current Kurmanji pack `edeng-kmr` (see [Licence](#licence)). Language behavior lives in data files that speakers can edit, not in C code. Every rule carries examples that run as tests, and each language is to publish an accuracy score. The [design note](https://github.com/ZirekHQ/eDeng/blob/main/docs/design.md#a-new-library-not-espeak-ng) gives the alternatives and why they were not taken.

## Status

Early development. The Kurmanji pack reads letters and sounds, places stress, has a small word list, and spells consonant words and short acronyms. It reads dates, times, ordinals, halves and quarters, money, units and titles. It reads plain numbers and decimals. Callers can put notes on spans of the text, such as exact phonemes or a respelling (a note that cannot be applied is listed in `ignored_notes`), and can add their own word list. A language pack can ship a large word list in compiled form. A language pack can ship a second word list for volunteer rows, beside the first or alone. The American and British English packs read numbers, dates, times, money and units. The word list format is in [`.github/CONTRIBUTING.md`](https://github.com/ZirekHQ/eDeng/blob/main/.github/CONTRIBUTING.md#word-lists).

## Crates

| Crate | Contents |
| --- | --- |
| `edeng` | The engine. |
| `edeng-normalize` | Number types and number reading. |
| `edeng-testkit` | Runs the examples and golden tests of language packs, and checks that work is linear. |
| `edeng-kmr` | The Kurmanji pack. |
| `edeng-eng` | The American English pack. It reads the golden words, but reads many other words wrong. It is not on crates.io. |
| `edeng-eng-words` | The American English pack with a word list from CMUdict, for about 124,000 words. It is not on crates.io. |
| `edeng-eng-tagger` | A model that picks the reading of an English homograph, such as `read`, from the words around it. It is not on crates.io. |
| `edeng-eng-gb` | The Standard Southern British English pack, with a word list that rules made from the American one, British spellings included. It drops an `r` that no vowel follows, and adds the intrusive `r` of `law and order`. The notation `modern` shows its sounds in newer symbols. It reads numbers, dates and money the British way. Its only suffix is `'s`. It is not on crates.io. |
| `edeng-arb` | The Modern Standard Arabic pack. It reads text written with all its vowel marks, and marks stress by syllable weight. It is not on crates.io. |
| `edeng-wasm` | Checks a draft language pack and reads text in a browser. Each GitHub release has its JavaScript and `.wasm` files. It is not on crates.io. |

Releases are pre-releases, and `cargo add` skips them unless you name the version. Once it is on crates.io, run for example `cargo add edeng@0.1.0-alpha.1 edeng-kmr@0.1.0-alpha.1`.

## Development

The workspace holds the library crates under `crates/`. `cargo xtask check` runs every gate. `cargo xtask new-pack <code>` starts a [new language pack](https://github.com/ZirekHQ/eDeng/blob/main/docs/modules/ROOT/pages/new-language.adoc). `cargo xtask new-language <code>` turns a draft pack into a crate. `cargo xtask trace kmr <word>` shows which pass rules read a word. `cargo xtask compare-espeak <corpus.txt>` lists the lines that an installed `espeak-ng` reads differently. `cargo xtask compare-file <corpus.txt> <expected.txt>` lists the lines that are not read as a file of expected output says. `cargo xtask kmr-sounds <sentences.txt> <commit>` picks the Kurmanji words and sentences that native speakers transcribe. Native speakers can help without code: see [Help with your language](https://github.com/ZirekHQ/eDeng/blob/main/docs/modules/ROOT/pages/volunteer.adoc). See [`.github/CONTRIBUTING.md`](https://github.com/ZirekHQ/eDeng/blob/main/.github/CONTRIBUTING.md), which also covers [working with AI tools](https://github.com/ZirekHQ/eDeng/blob/main/.github/CONTRIBUTING.md#working-with-ai-tools-optional).
## Plan

- First users: `dengjen` and `dengjen-nvda`.
- Flagship language: Kurmanji. Then English, Spanish and Arabic.
- Pure Rust, no C library, data bundled with the crate.

## Licence

MPL-2.0 ([`LICENSE`](https://github.com/ZirekHQ/eDeng/blob/main/LICENSE)), except the Kurmanji pack `edeng-kmr`, which stays GPL-3.0-or-later ([`crates/edeng-kmr/COPYING`](https://github.com/ZirekHQ/eDeng/blob/main/crates/edeng-kmr/COPYING)) because its data was written from the recorded output of a port of eSpeak NG's Kurmanji rules. An app that includes `edeng-kmr` is distributed under GPL-3.0-or-later. The MPL-2.0 files are not marked "Incompatible With Secondary Licenses", so they can be combined with GPL code. See [`NOTICE`](https://github.com/ZirekHQ/eDeng/blob/main/NOTICE) for the projects eDeng builds on.

Contributions need the [Contributor License Agreement](https://github.com/ZirekHQ/eDeng/blob/main/CLA.md).
