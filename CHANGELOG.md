# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- The `edeng-eng-tagger` crate: the English homograph tagger, one small linear classifier for each of 162 homographs. With it, 93.1% of held-out sentences have the marked word read as its marked type, against 57.3% without it. `cargo xtask eng-tagger <data dir>` trains the model. `edeng-eng-words` gains 168 rows that a word type selects, such as the present `read`, and listed readings for `pasty` and `rerelease`, which change how those two sound without a model. For 18 homographs the training data has one reading only, so the tagger never selects another. It is not published (#49).
- The design of the English homograph tagger in `docs/design.md`: the model, data, size limit and measure (#48).
- English numbers, dates, times, years, fractions, ranges, money, units, symbols and titles in `edeng-eng`, the American way: a date is month first and a bare number from 1000 to 2099 is a year. A pack turns this on with `[numbers.english]`, which cannot be used with `[numbers.words]`. `edeng-normalize` adds the `English` type, `NumberData::english` and `is_year` (#45).
- A title that stands for several words, such as `etc`, is read only when written with its full stop (#45).
- The `edeng-eng` crate with the American English sound set: 24 consonants and 17 vowels in IPA, and the IPA of each CMUdict symbol. It is not published (#39).
- English letter rules and stress in `edeng-eng`, which read every golden word. Most other English words are still read wrong (#42).
- The `first-full` stress strategy: primary stress on the first vowel that the pack does not list as `reduced` (#42).
- English golden and held-out word lists with sounds from CMUdict: 291 golden words, and 1,000 unreviewed words to measure accuracy (#41, #43).
- `[[suffix]]` and `[[repairs.<name>]]` sections in a pack. The engine cuts one suffix, repairs the stem, reads it, and adds the sound of the ending. `edeng-eng` uses them for `-s`, `-es`, `-ed` and `-ing`. Their examples pass only if the section reads the word. A pack cannot use them with `suffix-final` stress (#43).
- The `edeng-eng-words` crate: the American English pack with a compiled word list of about 124,000 words from CMUdict. A listed word says its first CMUdict pronunciation. `cargo xtask eng-words` writes the list and keeps the noted rows. It is not published (#44).
- A pack list is now looked up for the whole token before it is split, so a listed word written with inner capitals, such as `YouTube`, says its entry. A caller entry for a part still wins (#74).
- A word that no list has, but whose stem is listed once a suffix is removed and the stem repaired, now says the stem entry and the sound of the ending. A listed word still wins over a listed stem (#75).
- A held-out list may add a `source` column, which no row may leave empty (#41).
- The `Model` trait and `Phonemizer::with_model`. A model gives a word type to each written word of a clause, so a `type=` condition of a word list can hold. A lookup then tries up to eight conditions instead of four. Without a model, output does not change (#47).

### Changed

- The cost of looking up a word no longer grows with its readings. A lookup tries the four conditions that can hold, and `words.bin` stores its records of one key sorted by condition, each with its place in the file. A test with 100,000 readings of one word fails when a lookup takes 2,000 more steps than one with 10 (#73).
- `words.bin` has format version 2, which stores a condition and a rank with each record. An engine refuses a version 1 file with `format version 1 is not supported`. Compile the list again (#46).
- A compiled word list is refused when the question, exclamation, full stop, comma or colon marks of the language changed since it was compiled, because a stored condition depends on them. Compile the list again (#46).
- The `publish` job of the `Release` workflow uses trusted publishing instead of the `CARGO_REGISTRY_TOKEN` secret. Add a trusted publisher on crates.io for each crate (`ZirekHQ/eDeng`, `release.yaml`, environment `release`) and delete the secret.
- The contributor guide lists optional steps for working with AI tools.
- `parity_sentences.tsv` holds the text inputs of the old crate's inline tests, and `differences.md` lists where each old test runs. Every input gives the old output (#34).
- A loader test covers an unused symbol at the first and a middle index of the symbol table, beside the last index (#69).
- A release test loads 135,000 respellings with decomposed accents and fails when the load takes 2 steps per compiled byte or more. The measured count is 1.6 (#68).

### Fixed

- The loader accepts a compiled key whose capital composes to a titlecase letter, such as `ᾈ`. `compile_lexicon` wrote such a key and the loader refused it as being in the wrong table (#40).
- The engine refuses a `words.bin` whose symbol table is not in strictly rising order, or that holds a symbol no entry uses. `compile_lexicon` never writes such a file (#66).
- A large word list with capitalised respellings loads in under 50 ms, like one in lowercase. A respelling that is not composed (NFC) is still checked more slowly (#65).
- A large word list of capitalised, accented respellings loads in about 26 ms, where it took 46 ms or more. The loader reads a stable letter without copying the text. A respelling with a combining mark is still checked more slowly (#67).
- A currency sign that touches the number before it stays with that number: `5€ 10€` gives each amount its own sign, and `10€ 5` reads as ten euro, then five. A sign that touches a number on both sides, as in `5€6`, belongs to the second (#55).
- `cargo xtask check` also builds `edeng-testkit` for `wasm32`, so every package in `crates/` is built for that target (#17).

### Added

- A word list may give one word several readings. A header with a fourth column, `written`, `say`, `note`, `when`, lets a row carry a condition: `prev=<word>`, `next=<word>` or `type=<name>`, joined by commas. The engine uses the first reading whose condition holds, so a reading without a condition goes last. A condition may not repeat within a word, in `words.tsv` or in `words.bin`, and the parser checks it in linear time. A `when` column accepts spaces around `=`. `prev` and `next` name the folded written word next to the token in its clause. A `type` is checked for its form, but never holds until a tagger supplies word types. Unread input between two words keeps each from being the neighbor of the other (#46). A list folds the neighbors of a token with its own fold table, so a caller list parsed by one engine matches the same way in another. A `when` word no longer needs to be stable under folding (#46).
- An Antora documentation component in `docs/` (`antora.yml` and pages under `docs/modules/ROOT/`), and a `notify-docs` workflow that tells the docs site about changes under `docs/` (#51).
- A currency in `[numbers.currencies]` may have a `minor` word. A sign that touches a number on both sides, with exactly two digits after it, reads both amounts: `5€50` reads as five euro, fifty sent in the Kurmanji pack. Other digit counts keep the rule of #55, and a currency without `minor` is read as before (#62).
- Compiled word lists: `Phonemizer::compile_lexicon` makes the bytes of `words.bin`, and a pack may hold that file in place of `words.tsv`. The engine searches it in place instead of building a table of its entries (#40).
- Release workflow: a `v*` tag on a commit of `main` runs `cargo xtask check` and a publish dry run and, after approval of the `release` environment, publishes `edeng`, `edeng-normalize`, `edeng-testkit` and `edeng-kmr` to crates.io. Each package holds its sources, `COPYING`, `NOTICE` and the README, without the integration tests (#32).
- The Kurmanji pack reads plain numbers, decimals, dates, times, ordinals, money, units and titles (#33).
- File comparison: `cargo xtask compare-file <corpus.txt> <expected.txt>` prints the lines of a corpus that eDeng does not read as the expected file says, punctuation included (#34).
- The Kurmanji pack also reads the titles `dr` and `prof` with a small first letter (#34).
- Grouped sounds: `edeng_normalize::grouped_sounds` reads the integer and fraction of an `Amount` with the new `NumberData.sounds`, and a language pack loads `[numbers.sounds]` into it. `speak` uses it for plain numbers, decimals and the number of money and units. A number of more than 14 digits is read in groups of three, digit by digit, also when it starts with 0. A millions group of one after a higher group says "one", so `1001000000` and `1000000000` read differently (#33).
- Number words: `edeng_normalize::speak` turns ordinals, dates, times, halves, quarters, minus signs, currencies and units into `Piece`s, with the words of the new `NumberData.words`. `NumberData.currencies` now maps an ISO 4217 code to its word, and the new `signs` maps a written sign to its code. The engine reads ordinals, dates, times, halves, quarters and the minus sign with these words when the pack loads them. A mark after an ordinal suffix, such as a hyphen, an apostrophe or `?`, ends the ordinal, so `3em-baz` reads as `3em` and `baz`. A pack whose ordinal suffix holds such a mark does not load. Such a word has the span of its source token, skips the caller's word list and the acronym test, and `Phonemizer::trace` traces it. With number words the engine also speaks money, units, titles and fixed symbols. A currency word follows its amount wherever the sign stands, so its span can lie before the span of the word ahead of it. Currency, unit and title words read like typed words: the caller's list and the acronym test apply to them. A spoken title takes its full stop, which then ends no sentence. The number of a half or quarter with a unit is read as sounds before the unit. A unit whose amount a note replaces is read alone. A fixed symbol is read with its IPA and skips every pass (#33).
- A language pack loads its number words: `[numbers.words]` takes `minus`, `vowels` and `date_linking`, and fills `NumberData.words` together with `[numbers.calendar]`, `[numbers.clock]` and `[numbers.ordinal]`. A section with any of the three new keys needs all of these. A section with none of them loads no words (#33).
- eSpeak comparison: `cargo xtask compare-espeak <corpus.txt>` prints the lines of a corpus that eDeng and an installed `espeak-ng` read differently, leaving punctuation out. The CI job `compare-espeak` writes the report for `crates/edeng-kmr/tests/compare.txt` to the job summary and never fails the workflow (#31).
- Accuracy report: `cargo xtask accuracy` prints the word error rate on the reviewed rows of `crates/edeng-kmr/tests/held_out.tsv`, which holds no rows yet. The CI job `accuracy` fails a pull request that raises the rate above its base once the list has 1,000 reviewed words. `edeng_testkit` gains `accuracy`, `dropped` and `Accuracy`, and `LexiconError::new` is public (#30).
- A fuzz target in `fuzz/` reads arbitrary text, notes and caller word lists with the Kurmanji pack, and the `Fuzz` workflow runs it for 10 minutes every week (#29).
- Property tests show that any text is read without a panic, the same way twice and with inventory symbols only. Linear-time tests count the steps of reading with the hidden `Phonemizer::step_count` and time reading and tracing of long inputs. `cargo xtask check` type-checks the fuzz target (#29).
- Rule trace: `Phonemizer::trace` lists the pass rules that read the words of a text, word by word, each with its pass, pack file, line, matched text and replacement as a `TraceStep`, and `cargo xtask trace kmr <word>` prints them. It leaves out word lists, spelling and stress (#28).
- Text notes: `Input::with_note` puts exact phonemes, a respelling, letter-by-letter reading, emphasis or a phrase break on a byte span, and returns `NoteError` for a bad span. A note beats both word lists and acronym reading. A phoneme or respelling note that cuts a word, reads as no sound or has phonemes outside the inventory is ignored: its text is read normally and `ignored_notes` on `Sentence` and `Phonemization` lists the span. A note that applies drops the punctuation and sentence breaks inside its span, and `skipped` never overlaps it. `ReadAs::Number` and `ReadAs::Date` have no effect yet (#27).
- Acronyms: a pack with `[spelling]` may hold an `[acronym]` section. A short word of capitals in a clause of lowercase text is spelled with letter and vowel names. It wins over the pack word list, and a caller's entry wins over it. `[acronym]` without `[spelling]` is a load error. The Kurmanji pack reads acronyms of two or three letters (#25).
- Spelling: a pack may hold a `[spelling]` section with letter names. A word whose every letter has a name is spelled, long words are cut into groups, and a spellable prefix of two or more letters before an apostrophe is spelled. Word lists win over spelling. The Kurmanji pack spells consonant words (#25).
- Word lists: a pack may declare `words.tsv`, the only data file it may declare, and a caller adds a list with `Phonemizer::parse_lexicon` and `Phonemizer::with_lexicon`, which returns `ForeignSymbol` for a list that another engine parsed with a symbol or a letter this engine lacks. An entry gives IPA or a respelling. Faulty lines are reported by number, and `from_toml_named` loads no data files. The Kurmanji pack lists `anji` and `hwd`. A listed word may hold an apostrophe between two letters. Words with letters that folding drops, unterminated IPA, and respellings without letters, with a `/`, or with letters or digits that folding drops are faulty, and a duplicate names the first line (#26).
- Words carry stress: a pack may follow its `letters` pass with one `stress` pass (`strategy = "suffix-final"`), with word lists and `[[pass.example]]` entries that run as tests. The stress boundary never leaves a stem without a vowel, so a `stress` pass needs the class `V`. Stress counts vowel sounds: a sound belongs to a suffix when its rule starts to read in that suffix. The Kurmanji pack places stress; `crates/edeng-kmr/tests/differences.md` lists where it differs from the old crate (#24).
- `edeng_testkit::run_examples` runs the examples of each rule in its pass, and the new `[[example]]` entries (`text`, `out`) through the whole chain. A rule example passes only if its rule fired. `edeng_kmr::pack` returns the files of the Kurmanji pack (#21).
- Words have phonemes: the engine folds letters, cuts context suffixes and applies the `letters` pass. `edeng_kmr::phonemizer` loads the first Kurmanji pack, without stress, word list or spelling. A pack has one `letters` pass, a `map` key is one letter, and `min_vowels` above 0 needs the class `V` (#23).
- Project scaffold: workspace, lints, workflows and contribution rules.
- `edeng_normalize::Value` has a constructor function for each variant, such as `Value::money` (#31). Each variant is `#[non_exhaustive]`: build a value with its constructor, and end a pattern with `..`. `Year` and `Abbreviation` have the named fields `digits` and `written` (#31).
- `Phonemizer::sentences` and `Phonemizer::phonemize` take an `Input` and split it into words, clauses and sentences by the marks of the pack. Unread input is listed in `skipped` (#22).
- Language packs take rule, token, boundary, number and data sections, and the engine checks them on load. `cargo xtask schema` writes the JSON schema to `schema/language.schema.json`, and `cargo xtask data` audits pack files. The `edeng` feature `schema` exposes `pack_schema`. Lists of a fixed length need that exact length, classes hold single letters, context marks stay in their place, empty values are rejected (a `[tokens]` mark set may be empty, and whitespace is a valid number mark). Values that could never be read as written are rejected too: a number mark that is long or has a numeric or invisible character, a fixed symbol or currency sign that is longer than 128 characters, has nothing visible, has whitespace or an ASCII digit, or holds a word or a clause mark that the engine would read on its own, a sign that is listed twice (invisible characters are ignored), a unit or title name that is not a word or is listed twice, and an inventory symbol with a stress mark. A `[[data]]` path names another file of the pack once, and holds no `:`. A pack directory without `language.toml` fails the audit (#20). The audit also loads each pack with its data files and rejects symbolic links and file names that are not UTF-8, and the schema bounds every `u32` field (NO_ISSUE).
- `Phonemizer` loads a language pack manifest and inventory, reports load errors by file and line, and defines the output types. Version `0.1.0-alpha.1` (#19).
- Crates `edeng`, `edeng-normalize`, `edeng-testkit` and `edeng-kmr`, with `cargo xtask check` as the one command for all gates (#17).
- Number, date and unit types with CLDR plural rules for Arabic, English, Kurmanji and Spanish in `edeng-normalize`, and fixture tables for English, Spanish, Arabic and Kurmanji (#18).
- Parity tables in `crates/edeng-kmr/tests/` record what the old `kurmanji-phonemizer` crate says for words, sentences and numbers (#22).
- Tests show that the Kurmanji pack reads every recorded sentence as the old crate does, and every row of `crates/edeng-kmr/tests/divergence.tsv` like its spelling (#34).
- Provenance rule for engine code in `AGENTS.md` and `.github/CONTRIBUTING.md` (#14, #16).
- Design note in `docs/design.md` (NO_ISSUE).
- Contributor agreement in `CLA.md` and a `CLA` check on pull requests (#15).
- The engine recognises the money, units, titles and fixed symbols that a pack lists. A currency sign before a number belongs to that number. A pack that loads number words speaks them, and another pack reads them as written. The Kurmanji pack lists them and loads number words (#33).

### Changed

- A pack now fails to load when a unit or title name is not a word, or a currency sign has a letter or digit or is used twice (#33).

### Fixed

- A long run of full stops is read in linear time when the pack also lists the full stop as a bracket. The run gives one stop.
- A pack string in `[numbers]` longer than 128 characters is a load error, so a long one cannot slow reading down.
- A `[fold]` `map` key whose lowercase is not one letter, or that reads the same letter as another key, is a load error (#31).
- A unit, currency or title word with a space is a load error, instead of being read glued together (#31).
- A title followed by two full stops, as in `Dr.. Azad`, no longer ends a sentence. A full stop token now covers every full stop that touches it (#34).

- The invisible characters U+00AD, U+034F, U+061C, U+180E, U+200B to U+200F, U+202A to U+202E, U+2060 to U+2064, U+2066 to U+206F and U+FEFF no longer change where words, camel case parts, clauses and sentences break (#23).
- A pack with many rules that read a large class loads in linear time, because each class set is built once (#23).
- A pack is rejected, with file and line, when a rule has more than 8 context items on one side, more than 32 alternatives in one item, or a `match` or literal longer than 16 characters (#23).
- A pack is rejected, with file and line, when a rule has more than 16 phonemes in `sounds`, or a `[fold]` `map` value is longer than 16 characters (#23).
- A pack is rejected, with file and line, when the context cost of the rules for one first letter is over 4096. A rule without context costs 1. A rule that repeats the `match` and context of an earlier rule costs nothing (#23).
- A pack is rejected, with file and line, when `min_engine` has an empty or malformed version suffix, such as `0.1.0-`.
- A combining mark that Unicode also counts as a letter, such as U+0345, no longer starts a word. It is part of a word only when a letter precedes it. Word lists and listed names reject one in that place. A letter name may be for any combining mark.
- `initial` stress now marks the first vowel when the stem has no vowel sound, as `default` stress does.
- `NOTICE` no longer says that eDeng starts from the history of `espeak-ng-oxide`. It states that the App Store permission is not yet granted (#14, #16).
