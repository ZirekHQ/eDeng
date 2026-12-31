# eDeng design note

Status: approved 2026-12-12. It describes the target design. Much of it is not built yet.

## 1. Intent

eDeng is a pure-Rust text-to-phonemes library for speech engines. The first users are `dengjen` and `dengjen-nvda`. Kurmanji is the flagship language.

Priorities, in order:

1. Replace eSpeak NG: do its text-to-phoneme job with nothing derived from eSpeak, free to ship in App Store apps, so that `dengjen` holds no phoneme code.
2. Be better than eSpeak and close its shortcomings.
3. Be easy to contribute to and easy to maintain.
4. Stay open to new features, with a strong testing pyramid.

Large work is acceptable when it lowers later maintenance.

### Non-goals

- Audio synthesis, including a formant synthesizer (#91). Alternative, a formant synthesizer after 0.1: not taken, because eSpeak's cannot be reused, so it would start from zero, and the clean packs and retrained neural voices are what end the use of eSpeak.
- Byte-exact compatibility with C eSpeak NG, or a `speak_lib.h` interface.
- eSpeak's sound sets for English, Spanish and Arabic.
- An importer for eSpeak data.

### eSpeak shortcomings and the answer to each

| Shortcoming | Answer |
|---|---|
| Homographs | Context rules, caller hints, tagger |
| Weak text normalization | Own part with its own tests |
| Unpredictable rule scores | Longest match, then file order, plus a rule trace |
| Stress cannot be switched off | Each language lists its own passes |
| No full data validation | Published schema and load errors with line numbers |
| Thin language tests | Testing pyramid (section 11) |
| Language behavior in C code | Data files; a new strategy still needs Rust |
| Global state | Read-only engine, `Send + Sync` |
| Memory errors | No `unsafe`, no panics, fuzzing |
| Output words do not match input | Source offsets on every word |
| Arabic text without vowel marks | Vowel model (section 7) |
| Partial SSML | Text notes and an SSML package |
| Uneven language quality | Published accuracy score per language |
| Audio quality | Outside eDeng: neural voices |

### A new library, not eSpeak NG

eDeng is a new library, written without eSpeak code or data (#157). The one exception is the current Kurmanji pack `edeng-kmr`, whose data comes from the recorded output of a port of eSpeak NG's Kurmanji rules, until the clean pack replaces it.

- Alternative, improve eSpeak NG upstream: not taken, because it stays GPL-3.0, which App Store terms do not allow, and its language behavior lives in C code, so most shortcomings above need a rewrite anyway.
- Alternative, build on a Rust port such as `espeak-ng-oxide` or `espeak-ng-rs`: not taken, because a port is derived from eSpeak, keeps its licence and design, and the provenance rules forbid reading it.
- Alternative, keep eSpeak NG with an App Store permission: not taken, for the reasons in section 12.

## 2. Constraints

- MPL-2.0, except the Kurmanji pack `edeng-kmr`, which stays GPL-3.0-or-later (section 12).
- `#![forbid(unsafe_code)]`. No panics on reachable paths. Errors name the file and line.
- Run time grows linearly with input length.
- The engine builds for `wasm32`.
- crates.io accepts at most 10 MB compressed per package by default.

## 3. Packages

One repository, one package per part.

| Package | Content |
|---|---|
| `edeng` | Engine: output tree, passes, word list, text notes, model interface. No language data |
| `edeng-normalize` | Number, date, money and unit types, filled from language data |
| `edeng-ssml` | Translates SSML into text notes |
| `edeng-testkit` | Test runners for language files, and a check that work is linear |
| Model packages | Homograph tagger, Arabic vowel marks |
| `edeng-kmr`, `edeng-eng`, `edeng-spa`, `edeng-ara` | One language each |
| Word list packages | Large compiled lists |

- `edeng` depends on `edeng-normalize`. `edeng-normalize` depends on no eDeng package.
- `edeng-testkit` is a development-only dependency of `edeng` and of language packages.
- A language ships as a **language pack**: TOML data and compiled lists. A pack holds no program code, so an app can download it.
- A language package such as `edeng-kmr` is a thin Rust crate. It depends on `edeng`, wraps one pack and exports a constructor.
- A pack states `schema` and `min_engine`. An older engine rejects a newer pack with a clear error.
- An engine compares only the three release numbers of `min_engine`. A release whose pack format has new keys therefore takes a new release number, and each pack that uses such a key names it.
  - Alternative: compare the pre-release parts too. Rejected: the published `0.1.0-alpha.1` engine cannot change, so it would still report an unknown field.
- `cargo xtask new-pack <code>` starts a pack by copying `edeng-template`, a real crate that every check builds and tests, so it cannot go stale. The code is three lowercase letters (ISO 639-3).
  - Alternative: template files under `xtask/templates/`. Rejected: nothing compiles them without a slow test that builds a generated pack.
  - Alternative: write the files from Rust strings. Rejected: they are harder to read and edit.

## 4. Processing

1. Split text into tokens. Apply the caller's text notes.
2. Normalize text: numbers, dates, clock times, money, units and symbols become words or sound fragments.
3. Look up the whole token in the caller's word list. Then test for an acronym. Date, time, ordinal, fraction and minus words from step 2 skip this step and the acronym letter count. Unit, currency and title words do not.
4. Split a hyphenated word into pieces. Look up each whole piece in the caller's list, then in the pack's list, unless the caller's list names one of its camel-case parts. Split the camel case of a piece that no list has.
5. Fold letters in each part: lowercase, NFC, per-language folding. Accents are stripped only outside the alphabet.
6. Look up each part in the caller's list, then in the pack's list.
7. Choose readings for homographs over the whole clause.
8. Choose how to read each word: letter names, spelled prefix, or passes.
9. Run the language's passes.
10. Build sentences, clauses and words.

Steps 3, 4 and 6 match today's `dengjen` order for the caller's list before the acronym test and the pack's list per part. Two parts are new: the caller's list also applies to parts, and the pack's list applies to a whole hyphen piece. Without the second, a listed word written with inner capitals, such as `YouTube`, is split and misses its entry (#74). A caller entry for a part still wins. The engine owns the steps. The language pack owns their content.

A word is split at hyphens first, and at camel case only in a piece that no list has, so `YouTube-like` says the entry of `YouTube` (#176). A caller entry for a camel-case part sets aside the pack entry of its own hyphen piece only. Alternative, split camel case first: rejected, because it cuts `YouTube-like` into `You` and `Tube-like` and misses the entry.

A respelling is split in the same order, so a `say` of `YouTube-like` reads as the text does (#178). It uses pack entries in phonemes only. A camel-case word whose own entry is a respelling reads as its listed stem with the ending, if it has one, and is split into its parts otherwise. Alternative, follow the word's own respelling: rejected, because entries could then lead to each other without end.

### Passes

A pack lists its passes in order. There are three types: `letters`, `stress`, `sounds`. `sounds` may appear more than once.

- A `sounds` pass without `scope` runs on each part of one reading, after stress, with `^` and `$` at the part ends (#165). Its symbols are inventory symbols, and its own `[sound_classes]` name sets of them, apart from the letter `[classes]`, because one name would otherwise mean letters in one pass and sounds in the next. Contexts that reach into the next word need `scope = "clause"`.
- A `sounds` pass with `scope = "clause"` reads the words of a clause as one row of sounds, with a boundary between two parts that `#` reads (#166). The scope belongs to the pass, not to a rule, because every rule of a pass reads the same input. Word passes come first, so a pack without a clause pass reads as before.
  - No rule matches a boundary, so each word gets its own sounds back and its span stays true.
  - Caller phonemes and fixed symbols are context but never rewritten, the same promise that word passes make.
  - Unread input and a phrase break end the context. The engine cannot know what sound stands in the gap, and a speaker who pauses does not link. A joiner between spaces ends it too, because it stands for a dash (#177).
  - Alternative, let `$` hold at each word end and add a mark that looks past it: rejected, because `$` would then mean two things in one context.
  - Alternative, a `linking` key for the final `r` alone: rejected, because it fits one language.
  - A clause pass can delete every sound of a respelling note. The engine then ignores the note and reads the line again with its text, because the text can hold breaks and can change the words beside it (#190). That can empty another note, so the engine repeats this up to 8 times. The last time drops every respelling of the line that a rule can rewrite, which keeps the time linear.
  - Notes that are empty in the same read are all ignored, also when the text of one would give another its sound back. Alternative, try an ignored note again: rejected, because two notes can then switch each other on and off without end.
  - Alternative, promise a sound only up to the clause passes: rejected, because the caller would lose text without a report.
- A `sounds` rule writes no stress mark. The k-th vowel it writes takes the stress of the k-th vowel it matched. The rejected alternative lets a rule write marks, which would let a sounds pass undo the stress pass and give two places that decide stress.
- Phonemes that the caller wrote are exact: a caller lexicon entry or a phoneme note skips the `sounds` passes. A caller respelling, or a caller stem with a suffix, is read by the rules and goes through them, because its sounds come from the pack. The pack word list goes through them too, so that its entries can keep the plain form that the source dictionary gives. The sounds of `[numbers.sounds]` go through them for the same reason: the pack wrote them. Fixed symbols skip them, as they skip every pass, so a symbol keeps the exact sounds that its table gives. The rejected alternative rewrites them too, which makes a fixed symbol the one pack table that a pass can change. The rejected alternative rewrites caller phonemes too, which takes away the one way to give a word exact sounds.
- A rule example of a `sounds` pass reads the pack's reading of the word after the earlier `sounds` passes, and passes only if its rule fired, as in the `letters` pass. It reads the word as the chain does: each hyphen piece from its whole word list entry first, else by its camel-case parts, and it keeps the parts of a reading apart. Each hyphen piece, also one of a respelling, is rewritten on its own and then joined, so a respelling reads as the same text does (#171). The rejected alternative joins the parts, which lets a rule match across a part end that the chain never crosses.
- The `sounds` passes together may make a reading at most 16 times longer, the same bound as the 16 sounds of one rule. The loader multiplies, over the passes, the largest ratio of written to matched sounds. Without the bound, four passes that each write 16 sounds for one turn one sound into 65,536, and a short word can exhaust memory.
- In a `letters` pass, the longest `match` among rules whose context holds wins. Equal length: the first rule in the file wins.
- Each pass runs once, in one direction. It never re-reads its own output.
- Context length is bounded. A respelling in the word list never triggers a second lookup.
- Suffix sets mark boundaries. A rule's `scope` says whether it stops at a boundary. The word itself is never cut for the rules to the left.
- English suffix handling also repairs the stem (restore `e`, undo doubling, `y`/`i`), requires a minimum stem length, and checks the word list again (#75). A listed word wins over a listed stem, because the entry is the pronunciation someone wrote for that word. Only one stem is looked up, the one the pack's repairs give, so that the repairs are the one place that says what a stem is. The rejected alternative also tries the unrepaired stem, which adds a second guess for each word.

### Built-in strategies

Stress, letter-name spelling, acronym spelling and number reading are named Rust strategies. A pack picks one and sets its lists and limits. A new pattern needs a Rust change.

Engine strategies are generic. They are written from a behaviour description, without eSpeak code. Limits and group sizes that copy eSpeak behaviour, such as the acronym thresholds and spelling groups, are pack data.

## 5. Homographs and the word list

- A word entry holds one or more readings. A reading may carry a condition: word type, or neighboring words.
- A condition is an optional fourth TSV column, `when`: comma-joined terms `prev=<word>`, `next=<word>` and `type=<name>`, all of which must hold. A word repeats once per reading. The first reading that holds wins, and a reading with no condition goes last.
  - Why neighbors and a type slot: neighbors work today with no tagger, and `type` keeps the format stable when the tagger (#49) arrives. `type` is checked for form only and holds only when a model gives the token that type (§7).
  - Alternative, neighbors only: rejected, because adding `type` later would change the format and the compiled bytes again.
  - Alternative, a separate conditions file: rejected, because a homograph's readings then live in two places.
  - No limit on the readings of one word. Alternative, a cap such as 32: not taken, because it turns away valid lists. The cost of a lookup does not grow with the readings of its word (#73). A word lists each condition once, and only eight conditions can hold at a token: each set of the previous word, the next word and the type. The lookup finds each of them by key and takes the one that comes first in the file. For a token with no type, with or without a model, only four can hold.
  - Alternative, index the readings by their first term: rejected, because a hostile list can give 100,000 readings the same first term.
  - A respelling uses only unconditioned readings. `words.bin` stores the condition and the place among the readings of its key (the rank, counted across both lists of a pack) of each record, format version 2. The records of one key sort by condition, so the lookup searches them in place. The ranks of a key number its readings from 0, and the reading without a condition has the last rank.
- A reading is IPA, or a respelling in the language's own letters.
- Sources, highest priority first: text note on the span, caller word list, pack word list.
- A pack word list may be two files, `words.tsv` and `volunteers.tsv` (#232). The second holds rows from volunteers under their own source and licence, and `dengjen-werger` writes it. The engine reads them as one list, `words.tsv` first, and a contradiction between them is an error that names both files and lines.
  - Why a second file: each `[[data]]` entry has one licence and one source, and a tool can write its own file without a change to the maintainer's rows.
  - Alternative, volunteer rows in `words.tsv`: not taken, because the file then mixes licences and sources.
  - Alternative, one list wins without a message: not taken, because a row that is never used looks like a row that works.
  - Alternative, any number of lists: not taken, because no third source exists, and a new one needs a decision on its order.
- A build script compiles a pack folder with `Phonemizer::build_folder`, behind the feature `pack-folder` of `edeng` (#232). It also watches the folder, writes `words.bin` to `OUT_DIR` and prints the faults, so a script is one call.
  - Why a feature: a build dependency or the crate's own tests turn it on, so the engine that ships, also in a browser, has no code that reads files.
  - Alternative, the function in every build: not taken, because the engine takes its pack from memory.
  - Alternative, each build script reads the files or writes the result itself: not taken, because the scripts then repeat each other and the list of file names.
- An entry with a capital letter matches only that spelling.
- IPA may hold spaces.
- The loader reports every bad entry with its line.
- The tagger supplies word types. Without it, rules and hints still work. English gets the first tagger.

## 6. Text normalization

- `edeng-normalize` defines the types: cardinal, ordinal, date, clock, year, fraction, range, abbreviation, money, unit, symbol.
- Each language fills them with words and grammar in data.
- A type may produce words or sound fragments with join rules. Kurmanji version 1 cardinals are sound fragments, as today. Letter rules cannot produce them. Dates and ordinals are words.
- Types are designed against all four languages before Kurmanji code starts. The design includes fixture tables for each language.
- A currency sign between two amounts that touch it, as in `5€50`, reads as the whole amount, the currency word, the two-digit amount and the currency's `minor` word, but only when the pack gives the currency a `minor` word. Any other digit count keeps the rule that the sign belongs to the second number (`5€6` reads five, then six euro). Rejected: any digit count, because `5€6` would then change meaning (#55) and `5€500` has no hundredths; a built-in minor word, because the engine would then guess the language's names instead of reading them from the pack. The count of two digits is fixed in the engine. A currency with another count needs a new key when a pack needs it.
- English reads each value as words, which the letter rules or the word list then read. A pack turns it on with `[numbers.english]`: the words are data, the grammar (pairs for a year, "and" between dollars and cents, month before day) is in `edeng-normalize`. Alternative, a grammar written in the pack: not taken, because no second language shares it yet. Alternative, `[numbers.words]` with extra keys: not taken, because its grammar is Kurmanji's, so most keys would be unused by one of the two (#45).
- British English shares `[numbers.english]` and its grammar with American English. The table `british`, with the words "the" and "of", turns on what differs: a slashed date is day first, a date reads as "the third of April", also when written `3rd April`, a day after its month reads as "April the third" (#187), "and" comes before the last two digits of a number, and a sum ends in its bare hundredths from ten on, as in "three pounds fifty". `£3.05` keeps "and five pence", because a bare "five" does not say that it counts pence. The rules hold for every currency. Alternative, a key for each difference: not taken, because no pack needs only some of them. Alternative, a second section `[numbers.british]`: not taken, because all other words and rules are the same (#154). Alternative for `May 5`, "May fifth" as in American English, because the month-first order is American: not taken, because the word order stays as written but British speakers say "the" before the day (#187). After a "the" directly before the month, as in `the May 5 election`, the day has no second "the", because the date describes the noun after it (#193). A range of days, as in `5-6 May` and `May 5th-6th`, says "to" for the hyphen and "the" before each day. The first day before a month is its own token, so the date after it reads as any other date. After a month, `5th-6` becomes the same range of numbers as `5-6`, so one check decides whether the range counts something, as in `May 5th-6 km`. A last day with an ordinal suffix is a day, not a count, so `May 5th-6th pm` stays a range of days (#202). Before `of` and a month, as in `the 5th-6th of May`, the range is one token with both days, because "of" and the month are read as written. There at least one day needs an ordinal suffix, because `5 of May` is no date either (#199). A chain of three days, as in `the 5th-6th-7th of May`, has no "to", because `5-6-7` has none and the text does not say which two days are a range (#202). Alternative, a value type in `edeng-normalize` for a range of dates: not taken, because every language would then have to speak it (#195). A determiner such as `a` or `every` directly before a date takes the place of "the", as in "every first of May". The pack lists these words in `determiners`, because words are data. The list leaves out `this`, `that`, `her` and `no`, which are often no determiner, as in `Is this 5 May?`. A determiner before a month changes nothing: `every May 5` stays "every May the fifth", because the month and its day read as a name (#197). A month with `'s` is no part of a date, with or without an ordinal suffix on the day, so `5 May's` keeps the `'s` on `May`. A range before `of` may have one, as in `the 5th-6th of May's events`, because the month is not part of its token. Alternative, "the fifth of May's": not taken, because a date value has no possessive form (#198).
- A written English number is ambiguous, so the engine guesses. A date written with slashes is month first, or day first in a pack with `british`. A bare four-digit number from 1000 to 2099 is a year, unless a unit, currency, percent or minus sign belongs to it, or `-`, `–`, `/`, `:` or `.` joins it to another number. U+2010 and U+2011 count as `-` here, in ranges and in dates such as `2026-05-04`, because they differ from it only in how a line breaks (#201). The lower bound keeps `1066` a year, as the fixtures read it. The ends of a range before a magnitude are counts, as in `1200-1500 million`. Without a currency sign, a plural magnitude makes them counts only at the end of a sentence, because inside one it is often the subject after a range of years, as in `From 1939-1945 millions died`. So `1200-1500 millions of dollars` still reads as years. Alternative, counts before `millions of` and a currency word: not taken, because it misreads the years in `In 1939-1945 millions of dollars were lost` (#219). A line end ends the sentence here too, because each line of plain text is a paragraph, so years before `millions` at a hard line wrap read as counts. A comma, colon or ellipsis after the magnitude changes nothing when no word or number follows it on the line. Years before a magnitude that ends the sentence, as in `Deaths in 1939-1945 millions.`, read as counts too. Alternative, the word before the range, where `from` or `in` keeps years: not taken, because `It rose from 1200-1500 millions` has counts after `from`. Alternative, counts before every plural magnitude: not taken, because it misreads those years (#208). One number follows the same rule and has the same limits: `1200 millions.` is a count, and `In 1945 millions were displaced` keeps its year. So the number in `In May 5 millions.` is no day. Alternative, a rule of its own for one number: not taken, because `1200 millions` and `1200-1500 millions` would then differ (#217). A range whose second end is a short year, as in `1980-90` and `1999-00`, stays years before every magnitude, because its ends fall when they are read as counts. With a currency sign, as in `$1980-90 million`, the ends are counts, because a sum is never a year. Alternative, `$1980-90 million` as years too: not taken, because "nineteen eighty to ninety million dollars" does not say an amount (#218). The same holds before a unit, as in `1980-90 km`. Alternative, counts there and before `%` too: not taken, because the ends fall before a unit as they do before a magnitude (#221). A magnitude counts in any letter case, because headlines write `$5 Million`. So the year in `In 2010 Thousand Oaks` reads as a count. Alternative, no magnitude when a word with a capital follows: not taken, because in a headline every word has one (#216). A group mark in either end of a range makes both ends counts, as in `1,200-1,500 people`, because nobody writes a year with one. So `1,980-90` is two numbers, not a range. The range value records this, because its amounts hold only digits. Alternative, a group mark on each amount: not taken, because two amounts of the same size would then differ (#214). A slash is a fraction only over 2 to 10, 16, 32 or 100, so `9/11` is two numbers. Three digits, `-` or `–` and four digits are a telephone number, not a range, as in `555-1234`. They are a range when a number has a group mark, when the first starts with 0 or 1, because no telephone number does in the United States, when both end in 0 and the second does not start with 0, as in `500-1500 people`, when a currency, a percent sign, a unit or a magnitude belongs to them, as in `500-1500 km`, or when `AD`, `BC`, `CE` or `BCE` follows them, as in `476-1453 AD`. So `Call 555-1234 Thousand Oaks` and `Call 555-1234 BC` have a "to", `255-1024 people`, `AD 476-1453` and the years in `476-1453` alone are read as a telephone number, `Call 250-1000` is read as a range, and `Suite 300 555-1234` takes `300` as an area code. A telephone number is one value and is read digit by digit, with "zero" for 0, as in every other number that is read by its digits. Alternative, "oh": not taken, because "zero" cannot be heard as a letter. An area code joins the number in `212-555-1234`, `(212) 555-1234` and `212 555-1234`, and a `1-` before it is read as "one". With a hyphen, parentheses or a `1-` no word after the number changes that, but a currency sign, a percent sign or a unit symbol does: `212-555-1234 km` is three numbers. Other forms, such as `212.555.1234` and those of the United Kingdom, stay plain numbers, because their groups have no fixed length. Alternative, a list of telephone formats in each pack: not taken, because no pack needs a second one yet (#222). A currency sign that belongs to another number, as in `5€ 555-1234` and `555-1234 $5`, changes nothing. Alternative, a range before every word: not taken, because `Call 555-1234 now` has the same form (#220). A caller corrects a wrong guess with a note (#45). After these guesses, an `'s` that touches a number ends its last word, so `2026's` is still a year. A plural such as "two thirds" stays as it is, because the ending adds no sound. After an amount of money, a percentage or a unit, the `'s` ends the last word said, also when that word belongs to a sign written before the number. The bytes of the `'s` stay with the token they touch, so a note on `5's` in `$5's` replaces both. A unit or magnitude word loses its `'s` before the engine looks it up, and gets it back after. Alternative, a list entry for each word with its `'s`: not taken, because every pack would repeat its units (#205). Alternative, a rule for dates only: not taken, because the engine read the `s` as a letter after every number (#200). An `s` directly after a year that ends in 0 makes a decade, and so does one after a range from a year, as in `1980-90s`. The plural comes from the pack's `plurals`, because words are data. Alternative, a rule in the engine that turns a final `y` into `ies`: not taken, because the pack already lists each plural that is not the word and `s`. A number that is not read as a year, such as `90s`, keeps the letter, because `5s` and `10s` may be seconds (#204).
- A title whose spoken form has several words needs its full stop. Without it the word list of `edeng-eng-words` may already hold the written word, as it holds `etc` (#45).
- A reading that depends on the tokens around a number is applied after lexing, in one pass: a day or a range of days after a month name, a sum with a magnitude such as `$5 million`, the unit of a mixed number and `pm` after a range. The alternative was a value type for each, which `edeng-normalize` would have to speak for every language (#45). A plural magnitude after a sum is read as the singular, so `$5 millions` is "five million dollars" too. This holds inside a sentence as well, because a number with a currency sign is never a year. Alternative, "five millions dollars": not taken, because no English speaker says it (#215).
- Roman numerals, URLs, code identifiers and mixed scripts are token classes. Their rules are not designed yet.

## 7. Trained models

- The engine defines the interface. Each model is its own package.
- Planned models: homograph tagger (English first), Arabic vowel marks.
- Each model records its training data and licence.
- A tagger implements `Model::word_types`: it gets written words in text order and answers with one type or none for each. The engine calls it once per clause. The contract does not promise a whole clause, so the engine can widen the stretch to a sentence without a new signature.
  - Alternative, one call per sentence now: not taken, because the engine reads one clause at a time and no tagger exists to show that it needs more (#48).
  - Alternative, one call per homograph: rejected, because a sequence tagger would repeat its work and a long clause would cost quadratic time.

### English homograph tagger

- **Model:** one small linear classifier (logistic regression) for each homograph, in Rust with no new dependency. It reads the two words on each side of the homograph, their endings, and capital letters. A word with no classifier gets no type.
  - Alternative, a part-of-speech tagger for all words: not taken, because it needs a second data set and cannot split two noun readings such as `bass`.
  - Alternative, a small neural net: not taken, because it needs an inference runtime, and about 90 sentences for each word are too few.
- **Data:** Google's Wikipedia homograph data (§12), at a pinned commit: 162 homographs, 14,487 training sentences and 1,615 held-out sentences. A task in `xtask` trains from the training sentences only. It splits them into words with the engine, so training sees the words that the model gets. The same data and code give the same model file.
- **Readings:** the model names a type. The conditioned rows are in the word list of `edeng-eng-words`, with type names of our own such as `past`. The rows do nothing without a model. The readings come from CMUdict. At most 126 of the 162 homographs have two or more pronunciations there, so we write the missing readings ourselves in the same sounds. We do not copy the pronunciation column of Google's data, because it is Apache-2.0.
  - Alternative, rows inside the tagger package: not taken, because apps would have to load two lists and keep them in step.
  - The conditioned rows are in `list/homographs.tsv`, and the build joins it with `words.tsv`. `words.tsv` stays the converted CMUdict list with one reading for each word.
- **Result:** at the first training, the tagger reads 93.1% of the held-out sentences correctly, against 57.3% without a model. The model file is about 110 KB. "Correctly" means as the engine says the word for its marked type, so the measure checks the choice of type, not the sound of the reading.
- **Limits:** the training data has one reading only for 18 of the 162 homographs, so the tagger never selects another reading of them.
- **Package:** `edeng-eng-tagger`, MPL-2.0 code with Apache-2.0 data. It records its data and licence.
- **Size limit:** the model file is at most 1 MB.
- **Measure:** the share of the held-out sentences in which the engine reads the marked word correctly. The tagger passes when its share is higher than both the share without a model and 84.0%, the share of the most common training reading of each word. Training and tuning never read the held-out sentences.
  - Alternative, beat only the share without a model: not taken, because counting the training labels would pass it.
## 8. API

```rust
impl Phonemizer {
    pub fn from_toml_named(name: &str, source: &str) -> Result<Self, LoadError>;
    pub fn from_pack(pack: &Pack<'_>) -> Result<Self, LoadError>;
    pub fn with_model(self, model: Box<dyn Model>) -> Self;
    pub fn sentences<'a>(&'a self, input: &'a Input) -> impl Iterator<Item = Sentence> + 'a;
    pub fn parse_lexicon(&self, source: &str) -> Result<Lexicon, Vec<LexiconError>>;
    pub fn compile_lexicon(&self, source: &str) -> Result<Vec<u8>, Vec<LexiconError>>;
    pub fn with_lexicon(self, lexicon: Lexicon) -> Result<Self, ForeignSymbol>;
    pub fn inventory(&self) -> Inventory<'_>;
    pub fn notation(&self, name: &str) -> Option<Notation<'_>>;
    pub fn phonemize(&self, input: &Input) -> Phonemization;
}
```

This is a sketch. All public data types are `#[non_exhaustive]`. A `Pack` holds bytes, so the engine reads no files and builds for `wasm32`. `Input` has a builder for text and notes. The manifest check compares a voice's `inventory_version` with `inventory()`.

- **Input:** text plus notes on byte spans: exact phonemes, chosen reading, language, or "read as" (date, number, letters).
- **Output tree:** sentences, clauses, words, parts, phonemes.
- **Each word:** source byte range, stress on vowels, phrase break and emphasis fields.
- **Sentence boundaries** are explicit. They do not follow from punctuation alone.
- **`skipped`:** byte ranges of characters the engine could not read. Punctuation that the engine drops on purpose is not listed.
- **Streaming:** the caller can take one sentence at a time.
- **Text form:** one string per sentence, as `dengjen` consumes today.
- **Notations:** a pack may name other symbols to show its sounds in, one form for each symbol of the inventory (#169). `Phonemizer::notation(name)` finds a notation, and `Notation::text` writes a sentence with it. The output tree always holds inventory symbols, so a voice receives a notation only when the caller passes it the text of `Notation::text`.
  - Alternative, a setting on `Phonemizer` or `Input` that changes the output tree: not taken, because a voice would then receive symbols it was not trained on.
  - Alternative, a second pack: not taken, because its rules and word list would repeat the first pack's.
  - Alternative, list only the symbols that differ: not taken, because a symbol added to the inventory later would show in the wrong notation without an error.
- **IPA segmentation:** longest symbol first. The loader rejects stress before a consonant. Golden tests compare text.
- **Threads:** `Phonemizer` is `Send + Sync`. A test checks this.

### `dengjen` behavior to keep for Kurmanji

The `kurmanji-phonemizer` tests define it. Port the golden files and the inline tests for sentences, tokens, numbers and dates. Run a comparison over a local corpus.

Points that are easy to lose are listed below. No issue describes them. Each point names what shows it in `crates/edeng-kmr/tests/`. The `kurmanji-phonemizer` tests show the paragraph, colon and ellipsis behavior. They do not show the other three points, which rest on the output of that crate run as a black box.

- Each input line is a paragraph (`each_line_is_its_own_paragraph` in `sentences.rs`).
- An empty clause adds no text, but its break can still end the sentence (rows `Erê.! Na` and `Erê?.. Na` of `parity_sentences.tsv`).
- Clause-final stress applies only to a word with a single part (`a_hyphen_or_camel_word_is_never_clause_final` in `stress.rs`).
- A colon prints `.` without ending the sentence (`colon_continues_the_sentence_with_a_full_stop_suffix` in `sentences.rs`).
- An ellipsis joins without a space (`an_ellipsis_joins_the_clauses_without_a_suffix` in `sentences.rs`).
- A skipped Arabic-script word still counts as the last word of a clause (`unread_text_ends_a_clause_only_behind_a_break` in `stress.rs`).

## 9. Sound sets and voices

- Each language has one sound set with an `inventory_version`. A symbol change bumps it.
- A pronunciation fix that keeps the symbols changes only the package version.
- Kurmanji version 1 equals today's `ku` symbols, so current `ku` voices keep working.
- English, Spanish and Arabic get new sound sets. Each needs a newly trained voice.
- A voice with no version number is an eSpeak-set voice. For `ku`, that is Kurmanji version 1. For other languages, `dengjen` uses `espeak-ng-oxide`.
- `dengjen` routes voices with `espeak.voice == "ku"`, and the catalogue code `ku_TR`, to `edeng-kmr`.
- App Store builds omit `dengjen`'s `espeak` feature. Until voices are retrained, they offer Kurmanji only, from a downloaded GPL-only pack.
- `espeak-ng-oxide` retires after all its served voices are retrained.
- Answer the Kurmanji sound questions before voice training:
  - Do aspirated and unaspirated `p`, `t`, `k`, `ç` need separate symbols?
  - Is `ɨ` better than `ɪ` for written `i`?
  - Is a word-initial `r` always a trill?
  - Do `ö` and `ü` stay?

### American English sound set

Version 1 has 24 consonants and 17 vowels, written in IPA. They are the sounds of CMUdict, with its stress digits deciding two pairs:

- Unstressed `AH` is `ə`, and stressed `AH` is `ʌ`.
- Unstressed `ER` is `ɚ`, and stressed `ER` is `ɝ`.

`crates/edeng-eng/arpabet.tsv` holds the IPA of each CMUdict symbol, so converting the word list needs no rules.

- Alternative, one sound for each of the 39 CMUdict phonemes: not taken, because it has no `ə`, the most common English vowel.
- Alternative, finer sounds such as the flap: not taken, because CMUdict does not mark them and rules would have to guess them.

### American English letters and stress

The letter rules are written by hand from common spelling patterns. They reduce unstressed vowels to `ə` or `ɚ` where the spelling shows it, such as a final `er` or `le`. The `first-full` strategy then puts primary stress on the first vowel that is not reduced.

- Alternative, the NRL letter-to-sound rules: not taken here. They are a larger public rule set, but they write other sounds and no stress.
- Alternative, stress from suffixes and syllable weight: not taken, because the golden words do not need it and no accuracy number can guide it yet.
- Limit: a word with an unstressed first vowel that its spelling does not show, such as `hotel`, gets the wrong stress. Irregular words need an exception list, which the pack does not have yet.

### English suffixes

A pack lists `[[suffix]]` sections and named `[[repairs.<name>]]` lists. The first suffix that holds is cut from the word. The first repair of its list that holds changes the stem. The letters pass reads the stem as a word of its own, and the suffix then adds the sound that the last sound of the stem selects. The stress pass reads the joined result.

- One suffix is cut, once. The stem is not cut again.
- English `'s` is a suffix, so the `letters` pass reads the stem alone. A stem with another ending, as in `making's`, gets no second cut. Alternative, letter rules for `'s`: not taken, because the rules then saw the `e` of `Kate` before an `s` and read it as a sounded vowel.
- A suffix needs a minimum stem length and can need a letter of a class in the stem, so `sing` and `bed` stay whole.
- Alternative, more letter rules with right contexts: not taken, because a rule cannot restore an `e` or remove a doubled letter for the rules to its left.
- Alternative, repairs fixed in the engine: not taken, because another language needs other repairs, and a pack can test each repair with its own examples.
- A suffix or repair example passes only if its section reads the word. A passing output alone would not prove that the section works.
- A pack holds at most 64 suffixes and 64 repairs in a list, because every word tries each of them and the loader takes untrusted packs.
- Suffixes cannot be used with `suffix-final` stress. That stress pass and its word lists read the word as written, and a repaired stem spells another word. Alternative, define stress over a repaired stem: not taken until a language needs both.
- Limit: a repair is a spelling guess, so it can restore an `e` that was never there. An English word list (#44) has to override these words.

### British English sound set

The `edeng-eng-gb` pack, language `eng-GB`, writes Standard Southern British (SSB) English. Version 1 has the 24 consonants of the American set and 21 vowels in traditional symbols: `iː ɪ ɛ æ ɑː ɒ ɔː ʊ uː ʌ ɜː ə i eɪ aɪ ɔɪ əʊ aʊ ɪə eə ʊə` (#167). Voices always receive these symbols: its rules and word list may write only symbols of its own set, and a notation changes only the text shown to readers.

- happY `i` stays apart from FLEECE `iː`, and CURE `ʊə` from FORCE `ɔː`. A voice trained on this set can then learn each one, and a list that merges them can still be written with the set.
- Alternative, the newer symbols of the 2020s dictionaries, such as `e` for DRESS and `ɛː` for SQUARE: not taken, because #167 asks for the traditional symbols.
- The hyphen is a joiner of the pack, so a compound such as `far-away` is one word and its `r` links as in `far away` (#175). Each hyphen piece keeps its own entry and primary stress.
  - Alternative, a hyphen that the engine reads as a word boundary: not taken, because joiners already give the linking and the Kurmanji pack reads compounds the same way.
- A joiner between spaces separates the words around it, in every pack, because writers use a spaced hyphen as a dash (#177). So `far - away` drops its `r`, and a `prev` or `next` condition does not see past the hyphen. A run such as `--` counts too. A joiner that is also a bracket, such as `'`, does not, because it is then a quotation mark. A hyphen that touches a word, as in `pre- and`, separates nothing.
  - Alternative, a comma break as for the marks in `dashes`: not taken, because it would add a pause and change the Kurmanji output of `a - b`, which the parity tables fix.
- The notation `modern` shows the vowels in the symbols of Geoff Lindsey's article "The British English vowel system" (2012) (#169). The article gives no symbol for happY and no fixed one for STRUT, so `i` and `ʌ` stay. It writes GOOSE `ɵw` or `ʉw`, and the notation uses `ʉw`. CURE is `ɵː`, apart from FORCE `oː`, although many speakers merge them. Consonants stay as they are.
- Alternative, the American vowels with British rules: not taken, because they have no `ɒ` and no centring diphthongs.
- The letters pass writes every `r` as `ɹ`. A `sounds` pass over the clause then drops each `ɹ` that no vowel follows, in the word or at the start of the next one. So `far away` keeps its `ɹ` and `far gone` does not (#166). One rule over sounds then covers every spelling of `r`, as in `car`, `care` and `carry`, and every reading from a word list too. Letter rules would need a context for each spelling.
- Limit: in the letter rules `th` is always `θ`, so they alone read `the` and `this` wrong. Letters cannot tell them apart. The word list does, so only unlisted words are affected.
- The same pass writes an intrusive `r` between two words, as in `law and order`: after a final `ə`, `ɑː` or `ɔː` when the next word of the phrase starts with a vowel (#152). Most SSB speakers say it there, by the same habit as the linking `r`.
  - Alternative, no intrusive `r`: not taken, although some speakers avoid it and the spelling has none, because a gap between the two vowels sounds careful rather than natural.
  - Alternative, only after `ə`: not taken, because it splits one habit in two.
  - The other non-high vowels have no rule. No word of the pack ends in `ɪə`, `eə`, `ʊə` or `ɜː` without a written `r`, except the name `Apia`, and the few that end in `ɛ`, `æ`, `ʌ` or `ɒ` are mostly names and interjections.
  - `the` and `a` never take it. A final `ðə` takes no `r` in any word, so that `state-of-the art` has none either. The cost is a few names, such as `Editha`, that take no `r`.
- Limit: no intrusive `r` inside a word, as in `drawing`, or at a hyphen, as in `law-abiding`. The pass sees no boundary there.
- `the` reads `ði` before a vowel sound in the same phrase, as in `the apple` and `the hour`, and `ðə` elsewhere (#179). A rule of the same pass changes `ðə` only when it is a whole word, so `Editha` keeps its `ə`.
  - Alternative, a second row for `the` in the word list with a condition: not taken, because a condition names one written word or a word type, not the first sound of the next word.
  - Limit: `the` keeps `ə` when a hyphen joins it to another word, as in `state-of-the art`. The pass sees no word boundary at that hyphen.
- The only suffix is `'s`, so a word with no row for its possessive says the word and the ending: `metre's` is the reading of `metre` with `z` (#206). After a sibilant the ending is `ɪz`, as in the word list, not the American `əz`. Alternative, a row for every possessive: not taken, because a caller word and a new word would still have none.
- Limit: the pack has no other suffix. It keeps the American reading of a word that no rule can derive: the BATH set (`æ`) and single words such as `clerk`, `tomato`, `schedule` and `z`. Their British readings come from the reviewer lists of #90.

### Modern Standard Arabic sound set

Version 1 has 28 consonants and 6 vowels, written in IPA: `a`, `i`, `u` and long `aː`, `iː`, `uː`. Emphatic consonants carry `ˤ`, as in `sˤ`. A consonant with shadda is written twice, as in `kk` (#87).

- Alternative, a length mark for a doubled consonant, as in `kː`: not taken, because a doubled consonant closes one syllable and opens the next, and two symbols show that split to a stress pass.
- Alternative, the phone symbols of the QCRI lexicon: not taken, because they are ASCII codes of one lexicon, and IPA is what other packs and voice training use.

### Modern Standard Arabic letters

The pack reads text written with all its vowel marks, letter by letter. It reads the article before sun letters, hamzat al-wasl, long vowels, tanwin, ta marbuta and the forms of hamza. A few frequent words that are often spelled without their dagger alif, such as `هَذَا` and `الله`, have rules for that spelling, at the start of a word and after a one-letter clitic such as `وَ`. After `وَ`, `فَ` or `كَ`, a plain alif before a letter with sukun is hamzat al-wasl: the alif is silent and the fatha stays short, so `وَاسْمُهُ` is `wasmuhu`. A plain alif before a letter with a vowel stays long, so `وَالِد` is `waːlid`.

- Limit: a word is read alone. A hamzat al-wasl at the start of a word is always read with `ʔ`, as at the start of a sentence, also after a word that ends in a vowel.
- Limit: no pausal forms. A final vowel or tanwin is read as written.
- Limit: a word without its vowel marks is read wrong. Adding the marks needs a model or a word list.
- Alternative, rules from the paper of El-Imam on Arabic letter-to-sound rules: not used, because its page could not be read.

### Modern Standard Arabic stress

The `syllable-weight` strategy reads the sounds of a word and splits them into syllables. One consonant between two vowels opens the second syllable, and the others close the first. A syllable is heavy when its vowel is in the pass's `long` list or a consonant closes it. A final syllable is superheavy when it has a long vowel and a closing consonant, or two closing consonants. Primary stress goes on a final superheavy syllable, else on the first of two syllables, else on a heavy penult, else on the antepenult (#164).

- Source: the rules of Halpern (2009) in the Wikipedia article "Arabic phonology", section "Word stress". The article leaves the case without a heavy penult open, and the antepenult follows issue #164.
- A final heavy syllable that is not superheavy takes no stress, as in `ʔˈilaː`, because the source counts only a superheavy final.
- Alternative, a `long` test on the `ː` mark: not taken, because a pack names its long vowels explicitly and another sound set may write length another way.
- Alternative, put stress on the last heavy syllable before the end and on the first syllable when there is none: not taken, because the issue and the source stop at the antepenult.
- Limit: the source skips prefixed prepositions such as `بِـ` before it counts. The pack has no prefix list yet, so `بِالْكِتَاب` counts the prefix.
- Limit: the QCRI lexicon writes no stress, so the golden and held-out lists compare sounds without stress marks. Only the pack's stress examples check stress.

### Modern Standard Arabic lists

Both lists are in `crates/edeng-arb/tests/`. The QCRI lexicon writes words without vowel marks and gives each reading as phones. A script outside the repository rebuilt the marked spelling of each reading from its phones and the letters of the word: a vowel mark for each short vowel, sukun between consonants, tanwin for a final vowel and `n`, and no mark after the article before a sun letter. It turned the phones into IPA, and dropped readings whose letters and phones did not line up.

- `held_out.tsv` holds the first 1,000 words by the SHA-256 of the marked spelling. Its `reviewer` column is empty, so the accuracy score counts none of them. A test checks that the rules read 999 of them as the lexicon does. The one other word, `وَالْمْنْفْلْت`, is a lexicon reading with no vowels.
- Limit: the held-out list mostly checks that the rules agree with how the script rebuilt the marks. The lexicon marks no shadda, so the list tests no doubled consonant.
- `golden_words.tsv` holds 31 words chosen by hand. Most are QCRI words. The words with shadda, a dagger alif or `ٱ` cite the article or paper that shows their reading. No golden word is a held-out word.
- Alternative, held-out words from a vowelled corpus such as the Tashkeela corpus: not taken, because its sounds would come from our own rules and test nothing.

## 10. Data format

One TOML file per language, plus compiled lists for large word data.

- The published JSON Schema is generated from the loader's types. CI validates every language file against it.
- The loader rejects unknown keys and checks every symbol and class reference.
- Every rule carries at least one example. An example tests the output of its own pass, and passes only if the rule fired. Word examples test the whole chain.
- The exact TOML sections and the rule trace are designed in step 2 of the order of work. The design must express two suffix sets, and a right context that stops at the stem while the left context reads the whole word.

A compiled word list, `words.bin`, holds in this order: magic bytes and a format version, a fingerprint of the fold table, the inventory and the marks that the spoken form of a word drops (question, exclamation, full stop, comma and colon), a table of IPA symbols (strictly rising, each used by at least one entry), and two tables of records sorted by key (exact spelling and folded spelling).

- The engine checks every record when the pack loads, and then finds a word by binary search.
- The engine copies the bytes once, so that `Phonemizer` needs no lifetime. A list embedded with `include_bytes!` is then in memory twice, also on `wasm32`. An English list would cost about 7 MB this way.
- A large list meets these limits for 135,000 entries: under 10 MB compiled and as TSV, and a load of under 2 steps per compiled byte (`MAX_STEPS_PER_BYTE` in `compiled_limits.rs`). The step count is the same on every machine, so the test does not depend on the speed of a runner.
- The respelling check reads a non-ASCII `say` letter by letter when every letter is stable: it has combining class 0, passes the NFC quick check, and lowercases to one letter that is stable too. The loader caches that answer per letter, so composed text is never copied into a buffer. A `say` with an unstable letter (a combining mark, a Hangul jamo, a letter that lowercases to two) or a letter that folding drops goes to the buffered check, which lowercases and composes the text. A large list of such rows takes more steps to load than one of stable rows. A list of 135,000 rows whose `say` ends in a decomposed accent (`E` and U+0302) takes about 1.6 steps per compiled byte, and a test fails when a load takes 2 or more.
  - Alternative: check NFC once per `say` with the quick check and skip the buffer on `Yes`. Rejected: the lowercase of a composed text can be not composed, so a second check and a second pass remain. That path is the one measured at 46 ms or more.
  - Alternative: require NFC in the source file and reject other rows. Rejected: it changes what a word list may hold, and the fold stage already normalises.
  - Result: the capitalised accented list of 135,000 rows loads in about 26 ms.

Alternatives considered for the compiled list:

- **Format:** a sorted binary file, not binary loaded into hash maps (74 MB in memory) and not compressed TSV. The sorted file is 3.5 MB and loads in about 6 ms.
- **Search code:** our own sorted table, not the `fst` crate. `fst` gives a file about 1.6 MB smaller, but a downloaded file must not be able to crash the engine, and our own reader checks every offset and length.
- **Who makes the file:** a build script, not a committed binary or a release workflow. The file always matches the TSV, and git holds only text.

### Problems of a pack

`Phonemizer::check_pack` lists every fault that keeps a pack from loading. Loading still returns one error.

- One fault for each rule, class, sound class, boundary, chain example, `[[data]]` entry, suffix and repair, one for each section of notations, fold, tokens, spelling, acronym and numbers, and one for each stress pass. Alternative, every fault of a part: not taken, because a later fault of the same part often follows from the first.
- At most 100 problems, so a pack with more faults does not list them all. A fault costs a count of the lines before it, and the limit bounds that work. Alternative, no limit: not taken, because a large faulty draft would then stop a page.
- The first problem is the error that loading gives, and the rest come by line. Alternative, all by line: not taken, because a caller that shows one problem would then get another one than before.
- A check that reads a faulty part is left out, such as the spelling after a fault in `fold`, or the conditions under a faulty header of a word list. A fault that hides other parts of the pack, such as text that is not TOML, comes alone.
- The faults of the data files show only when the manifest has none, one for each faulty row, `words.tsv` first. A data file is read with the rules of the manifest, so a faulty manifest would give faults that are not in the data. Alternative, both at once: not taken for that reason.

## 11. Testing

All levels exist before release 0.2.

| Level | Checks | Blocks a merge |
|---|---|---|
| Unit | Engine functions | Yes |
| Rule examples | Each rule in its pass | Yes |
| Property and fuzz | No crash, linear time, same output for same input, only known sounds | Yes |
| Word and sentence goldens | Whole chain per language | Yes |
| Accuracy benchmark | Word error rate on held-out reviewed lists | After 1,000 reviewed words in that language, a drop blocks |
| `dengjen` consumer test | Builds and speaks | Before release |
| eSpeak comparison | Differences for a person to review | No |

Also in CI: `wasm32` build, `Send + Sync`, licence and source check for data.

- **Linear time:** tests count engine steps at two input sizes and fail when the count grows faster than the input. Other tests time long inputs with `edeng_testkit::check_linear`. It compares one run on an input with 16 runs on an input 16 times smaller, and fails when the one run takes more than 4 times as long. Each side counts the fastest of at least 3 rounds. The test of every input shape runs in release builds only.
  - Alternative: a fixed clock-time limit. Rejected: linear code fails it on a busy machine, and quadratic code passes it on a fast one.
  - Alternative: one run at each size, compared by ratio. Rejected: the short run can finish between two interruptions, so load slows only the long one.
  - Alternative: engine steps only. Rejected: they miss work that the engine does not count.
- **Held-out list:** TSV with word, sounds, reviewer and date, and optionally source. A word is reviewed when it has a reviewer.
- **A drop:** a higher word error rate than the main branch on the same list.
- **Consumer test in step 3:** `dengjen` returns today's sentence strings for the word and stress golden inputs.
- **eSpeak-derived goldens** belong to the GPL-only Kurmanji pack.
- One command runs every check.
- A trace command shows which rules produced a word.
- Volunteers review word lists.
- Never edit a test to make it pass.

### English lists

Both lists are in `crates/edeng-eng/tests/`. Their sounds and stress come from CMUdict at commit `7479086`. Each row names that source. A word with more than one CMUdict pronunciation is in neither list.

- `golden_words.tsv` holds 291 words of regular spelling, chosen by hand. The letter rules and suffixes must read every one.
- `held_out.tsv` holds 1,000 words that are not golden words. They are the first 1,000 by the SHA-256 of the word, among CMUdict words of `a` to `z` with at most one inner apostrophe. Its `reviewer` column is empty.
- Alternative, frequent words with irregular ones as golden words: not taken, because the rules alone cannot pass them.
- Alternative, held-out words written by volunteers: not taken, because accuracy would have no number until rows arrive.

### English word list

`edeng-eng-words` is the English pack with a word list. Its build script joins the manifest of `edeng-eng` with `list/data.toml` and compiles `list/words.tsv`, with `list/volunteers.tsv` when the file is there (#232). The build fails when a list it compiles has no `[[data]]` entry in `list/data.toml`. The list holds the first CMUdict pronunciation of each word. It leaves out words that a word list cannot hold, such as words with a hyphen, a full stop, or an apostrophe at the start or the end. `cargo xtask eng-words` writes it and keeps every row with a note, which is a correction by hand.
- Alternative, commit the CMUdict file and convert it in the build script: not taken, because a correction would need a second file and every build would run the conversion.
- Alternative, the list inside `edeng-eng`: not taken, because every app would carry a large list.

`cargo xtask eng-align` links each sound of a row to the letters that wrote it, because some British rules depend on the letters: CMUdict gives `hot` and `father` the same vowel. A table lists the sounds that a group of letters can write, each with an example word that runs as a test. The aligner takes the cheapest way to cover the word with the table: a link with sounds costs 2, a silent letter 3, and a rare reading 3 more. A row that the table cannot cover is reported as not aligned. The table and the aligner are in `xtask`, so no pack ships them.
- Alternative, a statistical aligner trained on the list: not taken, because it links every row, also one whose sounds do not match its letters, and nobody can correct one link by hand.
- Alternative, the letter rules of `edeng-eng` run backwards: not taken, because they choose one sound for each spelling in its context, and the list holds many words that they read wrong.

### British word list

`cargo xtask eng-gb-words` converts the American lists once into `pack/words.tsv` of `edeng-eng-gb`, and the build script compiles that file (#162). The rules are a data table over the links of the aligner. Each rule names a sound, its context and its letters, and carries example words that run as tests. A test compares the committed list with a new conversion, so the two lists cannot drift apart.
- The rows keep every `ɹ`, and the `sounds` pass drops the silent ones at read time. The linking `r` in `far away` (#166) needs that sound.
- `hurry` and `furry` have the same American vowel. A rule asks whether the word without its ending is listed and ends in that vowel, as `occur` in `occurring`. `fur` is listed, but so are `cur` and `slur`, and `curry` and `slurry` keep the vowel of `hurry`. So the rule covers verb endings, and names the few adjectives such as `furry`.
- A row that is not aligned converts by the rules that need no letters.
- Alternative, convert in the build script: not taken, because a reviewer could not see or correct a row, and each build would run the aligner.
- Alternative, convert at read time with `sounds` passes: not taken, because a pass sees no letters, and `hot` and `father` need them.
- Alternative, a second crate for the list, as `edeng-eng-words`: not taken, because the letter rules alone read too many words wrong to be used without it.
- CMUdict writes the unstressed vowel of an ending as `ɪ` in one word and `ə` in the next, such as `visited` and `needed`. The rules write one vowel for each ending: `ə` in `-ity`, and `ɪ` in `-itary`, `-itor`, `-age`, `-ege`, `-edge`, `-ed`, `-es`, `-est`, `-it`, `-id` and `-ice` (#173). A further ending keeps the vowel, as in `officer` and `limitless`. A few words, such as `hundred` and `interest`, keep `ə`. The letters keep `roses` with `ɪ` apart from `Lisa's` with `ə`.
  - Alternative, `ɪ` in `-ity` too: not taken, because younger speakers say `ə` there, and most rows already have it.
- CMUdict writes some final `-a` and `-ah` with `ʌ`, such as `papa`, and some with `ɑ`, such as `Ottawa` and `Africa`. The rules write `ɑː` when that vowel has the main stress, as in `schwa`, and `ə` otherwise, as in `papa`, `Ottawa` and `Africa` (#180, #182). Possessives and plurals follow the singular. A named list of words where British speakers keep a full vowel gets `ɑː` in every case, such as `hoopla`, `Omaha` and `Utah`. So all of them take the intrusive `r`. The list follows the answers of one speaker born and raised in London (#183), who says `ə` in `grandma`, `Panama` and `brouhaha`; `kumbaya` was not asked.
  - `Hezbullah` has a row with a note, because CMUdict puts the main stress on its last vowel, and `ə` cannot carry it. The row takes the stress of `Hezbullah's`.
  - Alternative, `ɑː` in every such word: not taken, because `Ottawa` would differ from `Ottawa's` and `Okinawa`, which have `ə`.
  - Alternative, `ɑː` wherever CMUdict marks a secondary stress: not taken, because it marks `chihuahua` and `feta`, where speakers say `ə`.
  - Limit: a rare name that is not on the named list gets `ə`, also where its own speakers keep a full vowel.
- CMUdict lacks most British spellings, such as `analyse` and `manoeuvre`. The same command adds them (#153). A second data table pairs American letters with British ones, and may limit what stands before and after them. The British spelling copies the rows of the American word, so an accent rule changes both. It also replaces a CMUdict row for the British spelling, because some of those are wrong: `mitre` had the vowel of `mitt`.
  - A pair with open stems, such as `iz` and `is`, names the words that keep their letters, such as `prize`. `analyzes` is one, because `analyses` is also a noun with its own reading.
  - A British spelling with a sense of its own has a row with a note, which the command keeps: `micrometre` is only the unit, while `micrometer` is read as the device.
  - Alternative, a public list of spelling pairs: not taken, because the pairs must be CC0 or our own.
  - Alternative, respelling at read time: not taken, because a row in the list can be seen and corrected, and the engine needs no new feature.
  - Limit: a word with another sound in British English, such as `aluminium` or `aeroplane`, is not a spelling and has no pair.
- Limit: the rules leave the other unstressed vowels as CMUdict has them, such as those of `market`, `cabin` and `possible`, where British speakers differ or the letters do not decide. Names get the rules of common words.

### Kurmanji sound coverage lists

`cargo xtask kmr-sounds <sentences.txt> <commit>` picks the words and sentences that native speakers transcribe for the clean Kurmanji tables (#81). The lists show the letters at the start, in the middle and at the end of a word, alone as a word, next to each other in a word, and across the gap between two words. No candidate word of two or more letters starts with `u` or `û`, so the lists lack those two starts. The command prints each target that the lists lack.

- **Source:** the Kurmanji sentences of [Common Voice](https://github.com/common-voice/common-voice), `server/data/kmr/sentence-collector.txt`, under CC0 1.0. `source.toml` beside the lists names the commit. The corpus is not in the repository.
- **Place:** `xtask/data/kmr-sounds/`. The lists have no sounds yet and belong to no pack. `crates/edeng-kmr` holds the eSpeak-derived data under GPL-3.0-or-later, so a list there would mix the two origins. The clean pack takes the rows when it exists.
  - Alternative, `crates/edeng-kmr/tests/`: not taken, because #81 asks that no row of the new tables comes from that folder, and the audit of that folder could not tell the two origins apart.
  - Alternative, a new pack crate now: not taken, because a pack needs rules and a sound set, and neither exists.
- **Candidates:** a word is a candidate when the corpus writes it at least 3 times in lower case with only the 31 letters of the alphabet. A name is always written with a capital, so it is never counted. A typing error is rare, so it stays under the limit.
  - Alternative, every word of the corpus: not taken, because names, foreign words and typing errors bring letter pairs that Kurmanji does not have, and speakers do not know the words.
- **Selection:** a greedy set cover. Each step takes the word with the most targets that the list lacks, then the most frequent word, then the first in Unicode code point order, which puts `ç` after `z`. It runs three times, for words of frequency 50, 10 and 3, so that a frequent word is taken before a rare one. The same corpus gives the same list.
  - Alternative, one run over all candidates: not taken, because it prefers long rare words, which speakers know less well.
  - Alternative, the smallest possible list: not taken, because the exact problem is NP-hard and the greedy list is small enough to review.
- **Sentences:** a sentence is a candidate when it has 2 to 8 words and each is a candidate word. Two letters meet across words only when no punctuation stands between the words. Of two sentences with the same gain, the shorter is taken.
- **No sounds:** the command writes no sounds. Only a native speaker fills the `sounds`, `reviewer` and `date` columns.
- **Second run:** the command keeps each filled row as it is. When a new list lacks the text of a filled row, it names the row, fails and changes no file. A header or a row that it can not read is an error too, because a list saved with another separator would otherwise look empty and lose its sounds.
  - Alternative, add the lost row to the new list: not taken, because the list would then no longer follow from the corpus alone, and nobody would decide whether the row still belongs there.
  - Alternative, refuse to run when any row is filled: not taken, because nobody could then take a newer corpus.
- **Audit:** the `data` step of `cargo xtask check` rejects a row that names eSpeak, `dengjen` or eDeng, a row that is filled only in part, and a `source.toml` that names another corpus or licence. A source name counts only at the start of a word or after a mark in it, so the reviewer `James Peake` is valid.
  - Alternative, reject a row whose sounds equal those of `crates/edeng-kmr`: not taken, because a speaker who transcribes a word correctly can give the same sounds. The audit can not see that sounds were copied, so a reviewer still asks the speaker.

## 12. Licence and distribution

- eDeng is MPL-2.0, except `edeng-kmr`, which is GPL-3.0-or-later. A program that includes `edeng-kmr` is distributed under GPL-3.0-or-later.
- No file is marked "Incompatible With Secondary Licenses" (MPL-2.0 Exhibit B), so MPL-2.0 code can be combined with GPL code, such as `dengjen` and eSpeak NG.
- Contributors accept the same contributor agreement as `dengjen`. It lets the project change the licence without asking every contributor again.
- The engine and all code that goes into an app contain nothing derived from eSpeak.
- Language packs can be downloaded by the user. The app states the size and asks first. We publish each pack's editable source.
- eSpeak-derived data stays in a GPL-3.0-or-later pack. Today's Kurmanji data is eSpeak-derived, so `edeng-kmr` keeps that licence until the clean Kurmanji pack (#78) replaces its data and tests.
- Data in MPL-2.0 packs is CC0, public domain, MIT, BSD or Apache-2.0. Other GPL-compatible data goes only into GPL-only packs.
- Every word list and model records its source.
- The root `NOTICE`, which the MPL-2.0 crates ship, says where eSpeak-derived material is. The credits for eSpeak NG, `espeak-ng-rs` and `dengjen` are in `crates/edeng-kmr/NOTICE`.
  - Alternative, the credits in the root `NOTICE`: not taken, because every MPL-2.0 crate would credit projects it holds nothing from.
- Alternative, GPL-3.0-or-later with an additional permission (GPL section 7) for App Store distribution: not taken, because other developers' apps would need the same permission, its wording needs a lawyer (#53), and it cannot cover eSpeak-derived material.
- Alternative, dual MPL-2.0 and GPL-3.0-or-later: not taken, because MPL-2.0 without Exhibit B already allows combining with GPL code, so a second licence adds terms without adding a use.
- Alternative, MIT or Apache-2.0: not taken, because changes to eDeng's own files would not have to be shared.
- Alternative, relicense `edeng-kmr` too: not taken, because its data was written from the recorded output of a port of eSpeak's Kurmanji rules, and its tests come from `dengjen`'s `kurmanji-phonemizer`. A lawyer reviews this (ZirekHQ/.github#44).

### English data

Licences were read from each source on 2026-12-16; #38 lists every source checked.

| Use | Source | Stated licence | Goes into |
|---|---|---|---|
| Word sounds, American English | [CMUdict](https://github.com/cmusphinx/cmudict) | BSD-2-Clause | The permissive pack |
| Word sounds, British English | CMUdict, converted by our own rules | BSD-2-Clause | `edeng-eng-gb` |
| Tagger training and test data | [Wikipedia homograph data](https://github.com/google-research-datasets/WikipediaHomographData) | Apache-2.0; its sentences come from Wikipedia | `edeng-eng-tagger` |

- The permissive pack has no tagger. Apps that use it, such as App Store builds, read homographs with rules and hints.
- British English word sounds are derived from CMUdict, so the list stays under BSD-2-Clause. The conversion rules, the spelling pairs and the letter rules of `edeng-eng-gb` were written for eDeng and are under CC0 1.0, as #90 sets for new rules.
- Alternative, our own CC0 sentences: not taken, because thousands of labelled sentences need volunteers and the tagger would wait for them.
- Alternative, tagger data later: not taken, because tagger design (#48) needs it.

### Modern Standard Arabic data

| Use | Source | Stated licence | Goes into |
|---|---|---|---|
| Held-out and golden words | [QCRI MSA lexicon](https://alt.qcri.org/resources/msa-dictionary/), release 2014-03-17 | Apache-2.0 | `crates/edeng-arb/tests/` only |
| Spelling and sound facts | Wikipedia "Arabic diacritics" and "Arabic phonology", arXiv:2408.02430 | CC BY-SA 4.0 for the articles; no text is copied | The letter rules, written for eDeng |

- The published crate holds no QCRI data, so it ships no Apache-2.0 material.
- The held-out list is Apache-2.0, not CC0 as the guide for new packs asks, like the English list from CMUdict. Alternative, CC0 words written by volunteers: not taken, because the rules would have no wide check until rows arrive.

### Provenance log

A pack crate may hold `provenance.toml`: one entry per file with the author, the model, what the author could see, the prompt log and the date, plus a final similarity check against eSpeak NG's `ku` files. `cargo xtask data` checks a crate that has the log. The similarity check comes last, so the check requires it only once the log says `complete = true`. The person who runs the similarity check never writes for the pack, so the authors never see eSpeak NG. The clean Kurmanji pack (#78) must have one, so it can show that its authors never saw eSpeak-derived material. The same fields hold what NLnet's generative AI policy 1.1 asks for, and the general description of use that policy 2.0 asks for (#85).

- Alternative, a Markdown page with no check: not taken, because nothing would stop a file from going in without an entry.
- Alternative, model and prompts in commit messages, as NLnet's example shows: not taken, because a reader cannot look a file up in history, and a squash merge or rebase can lose the text.
- Alternative, require the log in every pack: not taken, because only the clean pack needs a clean-room record, and the requirement would add work for each contributor of other packs.

### User documentation

User documentation is an Antora component in `docs/`, built by the ZirekHQ docs site (`ZirekHQ.github.io`), like the other ZirekHQ repositories. A `notify-docs` workflow tells the site about changes under `docs/`.

- Alternative: a `docs/` folder with its own playbook and site build. Rejected: every ZirekHQ project would then ship its own site, theme and search.
- Alternative: the README only. Rejected: the library needs pages for usage, language data and architecture, and the site gives them one search and one version list.
- `docs/design.md` stays a Markdown file outside the component. It is a note for contributors, not user documentation.

## 13. eSpeak NG

eDeng holds the main copy of the Kurmanji rules.

eDeng sends nothing to eSpeak NG: no rules and no corrected words. Nobody does this work for the project.

Whoever maintains an export has to read eSpeak's files, and the clean Kurmanji pack (#78) is written by people and tools kept apart from them.

- Alternative, an export held as a separate role that never works on the clean pack: not taken, because the separation would depend on a second person, and a path that does not exist cannot be crossed.

## 14. Order of work

| Step | Content |
|---|---|
| 1 | Normalization types and fixture tables for four languages |
| 2 | Data model: TOML sections, rule and trace types, pack manifest, written against the Kurmanji rules |
| 3 | Engine with tokenizer, clauses, acronym, letter-name and spelled-prefix strategies; Kurmanji letters and stress; `golden_words`, `golden_stress`, sentence and token tests; all test levels; `dengjen` consumer test |
| 4 | Kurmanji normalization; `golden_numbers`, `divergence`, number and date tests; switch `dengjen` |
| 5 | English: word list, rules, tagger |
| 6 | Release 0.1: Kurmanji and English |
| 7 | Spanish |
| 8 | Arabic and the vowel model |

The English voice is trained after 0.1.

## Browser build

`edeng-wasm` passes `check` results to JavaScript as a JSON string that it writes itself. The alternative, `serde-wasm-bindgen`, adds a dependency for one small type. Its direct dependencies beside the engine are `edeng-testkit`, which runs the examples, `wasm-bindgen`, `serde_json` and `unicode-normalization`; the last two serve the nearest sound. The crate asks `Phonemizer::unread_letter` before it reads text, because the passes drop a letter that no rule matches and report nothing. The alternative, a check of the letters against the alphabet, misses a letter that has no rule yet and rejects an accented letter that folding reads. `check_examples` runs the examples with `edeng_testkit::run_examples`, the runner of the draft checks, so a page and `cargo xtask check` agree. Alternative, a second runner in `edeng-wasm`: not taken, because the two could differ.

A voice that reads a new language lacks some of its sounds. `edeng-wasm` owns a table of sounds, `data/sound-features.tsv`, with the class and four categories of the IPA chart for each symbol, written for this project. The distance of two sounds is the number of categories that differ, and a vowel never stands in for a consonant. At the same distance, the closer articulation wins: the fewest steps of place and manner for a consonant, and of height and backness for a vowel. Voicing, aspiration, rounding and length add no steps, because they have no order of articulation to count steps in. At the same gap, a consonant prefers its own long or short form, because rows such as `k` and `kʷ` are equal and `kʷː` should play as `kʷ`. The lower code point of the symbols in NFC with `ɡ` decides the rest, so the spelling of the set cannot change the order. Alternative, the lower code point for every tie: not taken, because `r` then played as `d` with an English voice.

- Alternative, an existing feature database: not taken, because its licence does not fit the data rules here.
- Alternative, weights for the categories: not taken yet, because no voice test says which weights are right. The site offers several candidates, and a speaker picks by ear.
- A nasal, labialized, palatalized or pharyngealized sound has the categories of its plain sound, and a diphthong those of its first part. Alternative, more columns: not taken, because the match only chooses a preview sound.
- A long consonant has the categories of its short one, because geminates are ordinary phonemes in many languages and the table has no length column for consonants. The lookup drops one final `ː`, so a consonant needs no second row. A vowel stays strict, because length is one of its categories. Alternative, one row for each long consonant: not taken, because each row would repeat its short one.

`nearest` and `map_to` read their lists with `serde_json`, because a parser of JSON strings with escapes is easy to get wrong. Symbols are compared, and looked up, in NFC with `g` (U+0067) read as `ɡ` (U+0261), because voices and packs write both. The table then needs one row for both forms of `ã` and of `ɡ`, and a voice that holds one form plays the other without calling it approximate.

Sound sets of real voices hold single characters, and `dengjen`'s encoder takes the longest key of the voice's map at each position. So a set holds a symbol when it has the whole symbol or each of its characters, and a voice with `k` and `ʰ` says `kʰ`. A character that the set lacks is read in its decomposed form. A joined symbol counts only if that longest-key reading gives back the same parts. Alternative, a search for another split that reads back: not taken, because no voice set is known to need it. Alternative, whole symbols only: not taken, because it replaced sounds that the voice can say. Alternative, joined sounds as candidates for other symbols: not taken, because the set does not say which characters make a sound.

## Draft packs

A pack for a language that has no trained voice yet is a folder, `drafts/<code>/`, outside every crate. It holds `language.toml` and the data files that its `[[data]]` entries list. The data audit loads it and runs its examples on the same files, so CI is its gate, and no release ships it.

- Alternative, an unpublished crate for each draft: not taken, because a volunteer's pull request would then also need Rust files, `Cargo.lock` and CI lines.

When a trained voice exists, `cargo xtask new-language <code>` turns the draft into a crate. It is a separate command that reuses the copy, lock and cleanup steps of `new-pack`. It writes the bytes that the draft check read, and removes the draft last, so a failure loses nothing.

- Alternative, `new-pack` that takes a draft when one exists: not taken, because one command would then either create a placeholder pack or delete a folder, by what the disk holds.

## 15. Risks

- **Size for one maintainer:** each step must be usable alone.
- **English:** no working code of ours to compare against, and no voice at 0.1.
- **Strategies:** stress and spelling strategies are shaped by one language. A second language may not fit.
- **Volunteers:** reviewed word lists may grow slowly.

## 16. Open items

- Language pack format, versioning and hosting.
- Whether `edeng-ssml` ships in 0.1.
- Who retrains English, Spanish and Arabic voices.
