# Contributing to eDeng

eDeng turns text into phonemes for speech engines. Language rules live in plain data files, so
native speakers can improve a language without writing Rust. The project is MPL-2.0, except
the Kurmanji pack `edeng-kmr`, which is GPL-3.0-or-later. Contributions need the Contributor License Agreement below.

## Contributor License Agreement (required)

Before your first PR is merged, read the [Contributor License Agreement](../CLA.md) and agree to it
by adding a comment to the PR that holds only this sentence:

> I have read the Zirek Individual Contributor License Agreement, version 2.0, and I agree to it.

The `CLA` check on the PR turns green once every commit author, every person in a `Co-authored-by`
line, every committer and the person who opened the PR have agreed. You sign once per CLA version and repository: the check records it, so your later eDeng
PRs pass without a new comment. If it lists an email instead of your name, that commit's email
isn't linked to your GitHub account. Amend the commit and push again, or add the email to your
account and post the agreement comment again to re-run the check.

You keep the copyright in your work. The CLA lets the project change its licence later without
tracking down every contributor. eDeng used it to move from GPL-3.0-or-later to MPL-2.0; every
release published under GPL-3.0-or-later stays available under it. A Developer Certificate of Origin (DCO) sign-off would not be
enough: it only confirms that you may submit the work under the current licence.

Material copied or converted from third parties keeps its own licence, and the agreement does not
let the project relicense it.

If an AI tool produced any part of your change, say so in the pull request or issue: name the tool,
the model and the parts it produced (section 5 of the CLA).

## Org rules

Every ZirekHQ repository follows the [org rules](https://github.com/ZirekHQ/.github/blob/main/AGENTS.md): nothing derived from eSpeak NG outside espeak-ng-oxide and the current Kurmanji data in eDeng's `edeng-kmr`, pronunciation rules and word lists in eDeng, a named source and licence for every language data file, and one owning repository per feature. The [decision records](https://github.com/ZirekHQ/.github/blob/main/docs/decisions/README.md) explain why.

Before you add a feature, check which repository owns it on the org [architecture page](https://github.com/ZirekHQ/.github/blob/main/docs/architecture.md). This repository's structure is in [`architecture.adoc`](../docs/modules/ROOT/pages/architecture.adoc); update it in the same pull request when your change alters it.

## Set up

    git clone https://github.com/ZirekHQ/eDeng
    cd eDeng
    cargo build --release

`rust-toolchain.toml` installs `clippy`, `rustfmt` and the `wasm32-unknown-unknown` target. The
minimum supported Rust version is 1.85.

## Layout

- `crates/edeng`: the engine.
- `crates/edeng-normalize`: number types and number reading.
- `crates/edeng-testkit`: runs the examples and golden tests of language packs, and checks that work is linear.
- `crates/edeng-kmr`: the Kurmanji pack.
- `crates/edeng-eng`: the American English pack: sounds, letter rules, suffixes and numbers. `arpabet.tsv` gives the IPA of each CMUdict symbol.
- `crates/edeng-eng-words`: the American English word list.
- `crates/edeng-eng-tagger`: the American English homograph tagger.
- `crates/edeng-eng-gb`: the Standard Southern British English pack: its sound set, word list, letter rules and a sounds pass that drops an `r` that no vowel follows, in the word or at the start of the next one, and adds the intrusive `r` of `law and order`.
- `crates/edeng-arb`: the Modern Standard Arabic pack, for text written with its vowel marks. Its word lists come from the QCRI lexicon.
- `crates/edeng-wasm`: checks a draft pack and reads text with it in a browser. crates.io does not have it.
- `crates/edeng-template`: the placeholder pack that `cargo xtask new-pack <code>` and `cargo xtask new-language <code>` copy. See [Add a language pack](../docs/modules/ROOT/pages/new-language.adoc).
- `drafts`: packs of languages that have no trained voice yet. No release ships them.
- `xtask`: repository tasks.

## English word list

`crates/edeng-eng-words/list/words.tsv` holds the first CMUdict pronunciation of each word. To
correct a word, edit its `say` and add a note in the third column. To add a word, add a noted row.
`cargo xtask eng-words <cmudict.dict>` writes the list again from a
[CMUdict](https://github.com/cmusphinx/cmudict) file. It keeps every noted row and replaces the
others. It leaves out the words that a word list cannot hold, such as words with a hyphen or a
full stop, or with an apostrophe at the start or the end. It writes nothing if the engine refuses
the list joined with `list/homographs.tsv`. When a new row repeats an unconditional reading there,
remove that row of `homographs.tsv`, or give it a condition. For another CMUdict commit, update
`list/data.toml`.

`list/homographs.tsv` holds the readings of a homograph that a word type selects, one row for each
type whose sound differs from the listed one. The build puts these rows before `words.tsv`. A word
that `words.tsv` lacks also has a row without a condition there.

## Letters behind the sounds of the English word list

`cargo xtask eng-align` links each sound of the American word list to the letters that wrote it. It
prints how many rows it cannot align, with examples. `cargo xtask eng-align <word>` prints the
links of one word:

    thought /θˈɔt/ th=θ ough=ˈɔ t=t

`xtask/src/eng_align/spellings.toml` lists the sounds that letters can write, each with an example
word. To add one, put it in `[spellings]`, or in `[rare]` when only a few words have it. A test
fails when the example word does not use it, and another when more than 1% of the rows are not
aligned. Do not add a spelling for a row whose sounds are wrong: correct the row instead.

## British word list

`cargo xtask eng-gb-words` writes `crates/edeng-eng-gb/pack/words.tsv` from the American lists. Run it
after each change to those lists, the rules or the spellings; a test fails when the committed list differs.
Do not edit `words.tsv` while the command runs. If the file changed, the command fails and leaves it as it is,
but it checks just before it replaces the file, so a save after the check is lost. `cargo xtask eng-words` does the same.

The engine takes the first row whose condition holds. The command puts the noted rows of a word with a condition
first, in the order that you give them, and the row without a condition last.

`xtask/src/eng_british/rules.toml` holds the rules. The first rule that fits a sound converts it, and
a sound that no rule fits stays. Every condition reads the American sounds. Each rule has example
words, and a test fails when the rule does not convert its examples. An example row keeps each `ɹ`,
because the pack drops the silent ones when it reads. A rule may name:

- `sound`: the sounds it converts.
- `letters`: the letters that wrote the sound. `after_letters`: those that wrote the sound before it.
- `after`: the sound before it. `before`: the sounds after it, one list for each; `$` is the word end.
- `stress`: the stress marks that the sound may carry; `""` is none.
- `begins`: how the word begins. `rest`: how it goes on after `letters`. In both, `$` is the word end.
- `stem`: true when the word up to `letters`, or without a doubled last letter, is a listed word that
  ends in the sound.
- `say`: the British sounds, which take the stress mark, unless the list `reduced` at the top of the
  file names them. `onset` comes before the mark.

In `after` and `before`, `@<class>` stands for the sounds of that name under `[classes]`. `sound` takes
no class.

`xtask/src/eng_british/spellings.toml` holds the British spellings, such as `our` for `or` in
`colour`. The British spelling gets the reading of the American word, also when the American lists
have a row for the British one. Entries of one family apply together with those of another, so
`colorize` gives `colourize`, `colorise` and `colourise`. An entry may name:

- `letters`: each American run of letters and the British one.
- `stems`: all that may stand before the letters, as whole texts; without it, anything.
- `rest`: all that may follow the letters, as whole texts without a final `'s`; without it, anything.
- `except`: how the American words begin that keep their spelling; `$` is the word end.

Each example is a British spelling and its American word. To add a word, put its stem or its letters
in the entry that fits. A test fails when an entry fits no listed word. Write the pairs yourself: do
not copy a spelling list.

To correct one word, edit its `say` and add a note in the third column. The command keeps every row
with a note, also for a word that the American lists lack. Correct a wrong American sound in the American list instead.

## English homograph tagger

`cargo xtask eng-tagger <data dir>` trains `crates/edeng-eng-tagger/model/model.tsv` on the
`train` sentences in the `data` directory of the
[Wikipedia homograph data](https://github.com/google-research-datasets/WikipediaHomographData)
at commit `8f008f021e88f8b71118a27ae655f1f3121162bc`. `types.tsv` gives the word type of each sense of that data, and a `type=`
row of `homographs.tsv` names one of those types. The held-out sentences are only for the test
`tests/held_out.rs`. Do not tune the training by their results.

## Kurmanji sound coverage lists

`cargo xtask kmr-sounds <sentences.txt> <commit>` writes the lists in `xtask/data/kmr-sounds/` again
from `server/data/kmr/sentence-collector.txt` of
[Common Voice](https://github.com/common-voice/common-voice), which is under CC0 1.0. `<commit>` is
the full id of the Common Voice commit the file comes from; the command writes it to `source.toml`.
Do not add the corpus to the repository.

- `words.tsv`: words that show the letters at the start, in the middle and at the end of a word, and
  next to each other. No frequent word of two or more letters starts with `u` or `û`.
- `sentences.tsv`: sentences that show which letters meet between two words.

The command prints how many targets the lists cover and which targets they lack. A native speaker
fills the `sounds`, `reviewer` and `date` columns. Do not fill `sounds` from `crates/edeng-kmr`, from
`dengjen` or from eSpeak output. The design note gives the selection rules.

A second run keeps each filled row as it is. When a new list lacks the text of a filled row, the
command names the row, fails and changes no file. It does the same when it can not read a header or a
row, for example after a spreadsheet saved the list with commas in place of tabs.

`cargo xtask data` audits the lists. A row is empty after its first column, or it has the sounds, the
person who transcribed it and the day as `YYYY-MM-DD`. A row that names eSpeak, `dengjen` or eDeng
fails, and so does a `source.toml` that names another corpus or licence. The audit reads what a row
says about itself. It can not tell whether sounds were copied, so ask the reviewer.

## Before you open a PR

Run the gates CI runs:

    cargo xtask check
    GH_TOKEN="$(gh auth token)" zizmor .    # after workflow changes; no token skips the online audits

`cargo xtask check` runs these steps and stops at the first failure: `format`, `lint`, `test`
(doctests included), `wasm32`, `fuzz` and `data`. The `fuzz` step type-checks the fuzz target in
`fuzz/` against the committed `fuzz/Cargo.lock`. The `data` step audits every pack. It fails when the
pack does not load with its data files, when a file in a pack directory is not listed as a `[[data]]`
entry in `language.toml`, when an entry names a missing file, or when the directory holds a symbolic
link or a file name that is not UTF-8. Each entry needs `file`, `licence` and `source`. When the
pack's crate holds `provenance.toml`, the step also checks that log, as the page "Provenance log"
describes. The step also audits the Kurmanji sound coverage lists. CI also builds the library crates
with Rust 1.85.

The `data` step also checks the draft packs, the folders `drafts/<code>/`, by the rules in
[`drafts/README.md`](../drafts/README.md). A draft holds a language that has no trained voice yet.
No crate includes it, so no release ships it.

`xtask/tests/cla.rs` runs the script of the `CLA` workflow against a fake `gh`. It runs on Linux
only and needs `bash`, `jq` and GNU `base64`. `xtask/tests/release.rs` runs the published-format check of
the `Release` workflow against a fake `curl`. It runs on Linux only and needs `bash`, `jq` and `git`.

Run `cargo xtask schema` after you change the pack format. It rewrites `schema/language.schema.json`
from the loader types. Commit the rewritten file with the format change.

`min_engine` in a pack names the oldest engine that can load it. An engine compares only the three
release numbers, so `0.2.0-alpha.1` and `0.2.0` count as the same engine. `schema/released/` holds the
pack format of each released engine. A test fails when a pack uses a key that its `min_engine` does not
know. Set `min_engine` to the version in `Cargo.toml` then. When `schema/released/` already has a file
for that version, first raise a release number in `Cargo.toml`, as step 1 of [Cut a release](#cut-a-release) describes.

## Trace a word

`cargo xtask trace kmr <word>` prints one line for each pass rule that fires, in order:

    letters language.toml:108 g -> ɟ

The line gives the pass, the pack file, the line of the rule, the folded letters the rule read and
the IPA it wrote. `Phonemizer::trace` returns the same steps. The trace covers letters pass rules and suffixes
only, not word lists, spelling, stress or sounds passes, so a listed or spelled word can sound different in normal
reading.

## Examples

Each rule needs `examples`, pairs of a word and the output of the pass for it. An example passes only if its own rule fired. A pack can also hold `[[example]]` entries for the whole chain:

    [[example]]
    text = "..."
    out = "..."

`out` is the IPA of each sentence, joined with a space. `edeng_testkit::run_examples` runs both kinds and names the file and line of each failure.

## Suffixes

A `[[suffix]]` section cuts an ending from a word, reads the stem with the `letters` pass, and adds the sound of the ending. The first suffix in file order that holds wins, and only one is cut.

When no word list has a word but one has its stem, repaired if a repair holds, the word says the stem entry and then the sound of the ending. The order is: caller entry for the word, pack entry for the word, caller entry for the stem, pack entry for the stem. A capitalized entry matches the stem as the word writes it.

    [[suffix]]
    spelling = "ed"
    min_stem = 2
    stem_needs = "@W"
    left = ["!@ER"]
    repair = "stem"
    forms = [{ after = ["t", "d"], sounds = "əd" }, { sounds = "d" }]
    examples = [["ended", "ˈɛndəd."]]

| Key | Meaning |
|---|---|
| `spelling` | Letters at the end of the word. |
| `min_stem` | Fewest letters the stem may have, at least 1. |
| `stem_needs` | Optional class. The stem must hold one of its letters. |
| `left` | Optional condition on the end of the stem, written like the `left` of a rule. |
| `repair` | Optional name of a `[[repairs.<name>]]` list. |
| `forms` | Sounds of the ending. The first form whose `after` holds the last sound of the stem wins. The last form has no `after`. |
| `examples` | Words and the output of the whole chain for them. |

An example of a suffix or a repair passes only if its section reads the word. Put a word that no suffix may change into an `[[example]]` entry.

A pack holds at most 64 suffixes and 64 repairs in a list. A pack with a `suffix-final` stress pass cannot use suffixes.

A repair changes the end of the stem before the `letters` pass reads it. The first repair of the list that holds wins. `ends` is removed, `becomes` is added, and `left` is a condition on what stands before `ends`:

    [[repairs.stem]]
    ends = "i"
    becomes = "y"
    left = ["@C"]
    examples = [["tried", "tɹˈaɪd."]]

## Stress pass

A pack may hold one `stress` pass, after its `letters` pass. It marks the vowels of each word. Its `strategy` is `first-full`, `syllable-weight` or `suffix-final`.

`first-full` puts primary stress on the first vowel that is not in `reduced`, or on the first vowel when all are. Each sound in `reduced` must be a vowel of the inventory. It takes no `boundary`, `plural` or word list, and each example has `rule = "default"`:

    [[pass]]
    type = "stress"
    strategy = "first-full"
    reduced = ["..."]

`syllable-weight` splits a word into syllables. One consonant between two vowels opens the second syllable, and the others close the first. A syllable is heavy when its vowel is in `long` or a consonant closes it. A final syllable is superheavy when it has a long vowel and a closing consonant, or two closing consonants. Primary stress goes on a final superheavy syllable, else on the first of two syllables, else on a heavy penult, else on the antepenult. Each sound in `long` must be a vowel of the inventory. It takes no `reduced`, `boundary`, `plural` or word list, and each example has `rule = "default"`:

    [[pass]]
    type = "stress"
    strategy = "syllable-weight"
    long = ["..."]

`suffix-final` stresses the end of the stem, with word lists for the exceptions:

    [[pass]]
    type = "stress"
    strategy = "suffix-final"
    boundary = "stress"
    plural = "..."
    unstressed = ["..."]
    unless_final = ["..."]
    initial = ["..."]

    [[pass.example]]
    word = "..."
    out = "..."
    rule = "default"

`boundary` names the suffix set, `context` or `stress`, whose suffixes are removed to find the stem. The removal stops before a stem would have no vowel, so a pack with a `stress` pass needs the class `V`. A word is listed if it is in `unstressed`, or in `unless_final` and does not end its clause. A word ends its clause only if punctuation or the line end follows it and it has no hyphen or camel case parts. The first rule that matches wins:

| `rule` | Condition | Marks |
| --- | --- | --- |
| `unstressed` | The word is listed. | None. |
| `listed-suffix` | One suffix was removed and the stem is listed. | Secondary on the first vowel. |
| `listed-plural` | The word ends in `plural` and the rest is listed. | Secondary on the last vowel. |
| `initial` | The stem, with or without `plural`, is in `initial`. | Primary on the first vowel, secondary on every second vowel of the stem after it. |
| `default` | Every other word. | Primary on the last vowel of the stem, secondary on the first, third and so on, before the vowel next to the primary. |

An example passes only if its `rule` placed the stress. A stress pass needs at least one example.

## Sounds passes

A pack may hold any number of `sounds` passes, after its stress pass. Each one rewrites sounds by the sounds around them. `match`, the literal context items and `sounds` are inventory symbols without stress marks, and `@Name` names a set from `[sound_classes]`:

    [sound_classes]
    C = ["k", "r", "s", "t"]

    [[pass]]
    type = "sounds"

    [[pass.rule]]
    match = "r"
    right = [["@C", "$"]]
    sounds = ""
    examples = [["kart", "kat"]]

The k-th vowel that a rule writes takes the stress of the k-th vowel it matched. The passes rewrite every reading of the pack, but not phonemes that the caller wrote for a whole word. Add `scope = "clause"` to a pass to let its contexts see the next word: `#` reads the boundary between two words, and `^` and `$` hold at the ends of the clause, and at a phrase break, unread input or a hyphen between spaces. The page "Language data" gives the full rules.

## Notations

`[notation.<name>]` shows the sounds of a pack in other symbols, for readers. It has one entry for every symbol of `[inventory]`:

    [notation.modern]
    "əʊ" = "əw"

Write everything else in the pack in inventory symbols. A change to a notation does not change `inventory_version`. The page "Language data" gives the full rules.

## Word lists

A word list is a file of tab-separated lines. A pack declares `words.tsv`, `volunteers.tsv` or both, each in its own `[[data]]` entry with its own `licence` and `source`. They are the only data files the engine reads, and a pack that declares another one does not load. A caller passes the same format to `Phonemizer::parse_lexicon`.

`volunteers.tsv` holds rows from volunteers under their own source and licence. `dengjen-werger` writes it. It has the format of `words.tsv`, header included, and either header may have the `when` column without the other. The engine reads the two files as one list, `words.tsv` first. A word may have readings in both files when the conditions differ. The same word with the same condition in both files is an error, and so is a reading that a reading without a condition in the other file hides.

```text
written	say	note
anji	/anʒˌɪ/
AB	Yekîtiya Ewropayê	a note is optional
```

- The first line is the header. Blank lines are skipped.
- `written` is one word of letters, at most 64 characters, listed once. With a capital it matches that spelling only. Otherwise it matches any case, by folded form.
- Every letter of `written` must be one that folding keeps. A joiner of the pack that folding keeps, such as `'` or `’`, may stand between two letters. A hyphen may not. Joiners that fold to the same mark are the same spelling.
- `say` has at most 128 characters. `/…/` is IPA from the inventory, and each space starts a new part. A `say` that starts with `/` must end with `/`. Anything else is a respelling. A respelling must not contain `/`. Folding must keep each of its letters and digits, and at least one letter.
- A caller entry is looked up for the whole word, then for each hyphen piece, then for each camel part. A pack entry is looked up for each hyphen piece, then for each camel part, never for a whole word with a hyphen. A caller entry wins: when the caller's list names a camel part, the pack entry for its piece is not used.
- A respelling uses pack entries that hold IPA. It uses no caller entry and no other respelling.

A word may have several readings. Give the header a fourth column, `when`, and list the word once for each reading:

```text
written	say	note	when
read	/ɹˈɛd/		prev=has
read	/ɹˈiːd/
```

- `when` is empty, or terms joined by commas that must all hold: `prev=<word>`, `next=<word>`, `type=<name>`. A term appears once.
- `prev` and `next` are the written word before and after the token in its clause, compared by folded form. A list folds both sides with its own fold table, so a caller list keeps matching in an engine whose table differs. A word in `when` is folded once, as `written` is. No word stands before the first word of a clause or after the last. A neighbor that is a number, a symbol, a replaced span or unread input is no word. A digit or sign that the pack does not read is unread input too, so in `has % read` the word before `read` is not `has`. A hyphen between spaces, as in `has - read`, separates two words in the same way.
- The engine uses the first reading whose condition holds, in file order, with `words.tsv` before `volunteers.tsv`. A reading without a condition always holds, so it goes last, and a reading after it is an error. A condition is listed once for a word.
- `type` is 1 to 16 characters of `a` to `z`, `0` to `9` and `_`. A model added with `Phonemizer::with_model` supplies word types. `edeng-eng-tagger` is such a model for English. Without a model, a `type` reading is never used.
- The pieces of a hyphenated or camel-case token use the neighbors and the type of the whole token.
- A respelling uses only the reading of a word that has no condition. A word whose readings all fail is read by the rules.
- A caller entry wins over a pack entry for the same token, as before. A condition does not change that order.
- A part of a respelling with no IPA entry follows the same spelling rules as a word in text, so a letter run may be spelled out.

### Compiled word lists

A pack may hold `words.bin` in place of its lists. `words.bin` covers every declared list, and the `[[data]]` entries still name `words.tsv` or `volunteers.tsv`. A pack that holds `words.bin` and one of these files does not load. The engine searches `words.bin` as it is, so a large list loads fast and builds no table of its entries.

- `Phonemizer::compile_pack` makes the bytes from the lists that a pack declares, and names the file and line of every faulty row. `Phonemizer::compile_lexicon` makes them from one source. It refuses the same sources as `Phonemizer::parse_lexicon`.
- `words.bin` has a format version, now 2. An engine refuses another version, so compile the list again after an engine upgrade.
- The bytes load only in an engine with the same fold table and inventory. Compile again after a change to either.
- A language crate compiles its lists in its build script. See `crates/edeng-kmr/build.rs`, which calls `Phonemizer::build_folder`, which needs the feature `pack-folder` on its `edeng` build dependency. Git holds only the TSV files.
- The engine checks every record when it loads `words.bin`. An invalid record is a load error that names its entry, and a fault of the file as a whole, such as wrong magic bytes, names `words.bin`. The check does not detect every changed byte.

## Spelling

A pack may hold one `[spelling]` section, with letter names in IPA:

    [spelling]
    group = 3
    max_unsplit = 4
    names = { b = ["b", "e"] }
    vowel_names = { a = ["", "a"] }

- A name is `[onset]` or `[onset, vowel]`, with 1 to 8 phonemes. A key is one letter as folding writes it.
- A word whose every letter is in `names` is spelled. `vowel_names` do not make a word spelled.
- A word longer than `max_unsplit` is cut into groups of `group` letters from the front, until at most `max_unsplit` letters remain. `group` is at least 1, and `max_unsplit` is at least `group`.
- In each group, the last vowel gets primary stress and earlier vowels get secondary stress.
- In `prefix'rest`, a prefix of two or more letters that can be spelled is spelled. The rest is read by the passes with default stress, without any word list.
- A word is looked up in this order: caller word list for the whole word, then acronym. Otherwise, for each hyphen piece: caller word list, then pack word list, unless the caller's list names a camel part of the piece. Otherwise, for each camel part: caller word list, pack word list, spelling, spelled prefix, passes.

A pack with `[spelling]` may also hold one `[acronym]` section. `[acronym]` without `[spelling]` is a load error.

    [acronym]
    min = 2
    max = 3
    lowercase_over = 3

- An acronym is a word of `min` to `max` capitals, in a clause of lowercase text. `min` is at least 1, and `max` is at least `min`.
- A clause is lowercase text if its written words hold more than `lowercase_over` lowercase letters, and no more capitals than lowercase letters. Uncased letters count as neither.
- An acronym is spelled with `names` and `vowel_names`, in the same groups and with the same stress. A word with an unnamed letter is not spelled as an acronym.

## Rule limits

The engine rejects a pack that breaks one of these limits, and names the file and line:

- `match` and each literal in `left` or `right` have at most 16 characters.
- `left` and `right` have at most 8 items each.
- A list of alternatives has at most 32 entries.
- `sounds` of a rule has at most 16 phonemes.
- A value in the `map` of `[fold]` has at most 16 characters.
- A word or reading in `[numbers]` has at most 128 characters: number words, sounds, units, titles, currency words and signs, and fixed readings.
- A unit or title name in `[numbers]` has letters only, so `m²`, `km/h` and `°C` are rejected.
- A unit, title or currency word is one word, without a space. A title of a pack with `[numbers.english]` may have several words, and is then read only when written with its full stop. The rule holds for the optional `minor` word of a currency, which names one hundredth of it and is read after a two-digit amount that the sign touches on both sides, as in `5€50`.
- A key in the `map` of `[fold]` lowercases to one letter, and no two keys lowercase to the same letter.
- The rules whose `match` starts with the same letter have a context cost of at most 4096 together.

The context cost counts the work to read `left` and `right`. Each side is walked from the item next to `match` outwards, with `places = 1` at the start. An item costs its number of alternatives times `places`. Then `places` becomes the smaller of two numbers. The first is `places` times the number of different lengths. The second is 1 plus the sum, over the items walked so far, of the longest length minus the shortest. A class or a single literal is one alternative with one length. A rule without context costs 1.

A rule with the same `match`, `left`, `right` and `scope` as an earlier rule never fires. It costs nothing, but the engine still checks it.

## Tests

Add a test with every fix, named for the behaviour. Never edit a test to make it pass; fix the code.

Reading must take work in proportion to the input. `crates/edeng-kmr/tests/linear.rs` checks this
with `Phonemizer::step_count`, which sees only the scans and rules that the engine counts. Count a
new scan with `steps::add`, and add input that reaches it to the test. The same file times
`phonemize` and `trace` on long inputs, which also covers uncounted work. Release builds run every shape.
Time a new test with `edeng_testkit::check_linear`, never against a fixed limit: it compares two input
sizes, so a busy machine is less likely to fail it.

`fuzz/` holds two fuzz targets. `phonemize` reads arbitrary text, notes and caller word lists
with the Kurmanji pack. `compiled` reads arbitrary `words.bin` files with a small pack. The `Fuzz` workflow
runs each one every week for 10 minutes. They need a nightly toolchain and `cargo-fuzz`:

```sh
cargo install cargo-fuzz --locked --version 0.13.2
cargo +nightly fuzz run phonemize -- -max_total_time=600 -timeout=10
cargo +nightly fuzz run compiled -- -max_total_time=600 -timeout=10
```

A failing input is saved under `fuzz/artifacts/<target>/`. Run it again with
`cargo +nightly fuzz run <target> <file>`, then add a test for the fault.

## Accuracy

`crates/edeng-kmr/tests/held_out.tsv` is the held-out list. It has four tab-separated columns:
`word`, `sounds`, `reviewer` and `date`. `sounds` is the IPA of the one word. A row counts only when
`reviewer` is not empty. The full stop that ends a reading does not count. Do not tune rules or word
lists to the rows of this list.

A list may add a fifth column, `source`, which no row may leave empty.
`crates/edeng-eng/tests/held_out.tsv` is the English held-out list. No command scores it yet, and it
has no reviewed row. `crates/edeng-eng/tests/golden_words.tsv` lists the words that the English
letter rules must read; `tests/golden.rs` of that crate reads each one with the engine.

`cargo xtask accuracy` prints the number of reviewed words and the word error rate.
`cargo xtask accuracy <list>` scores another list with the Kurmanji pack. On a pull request, the `accuracy` job runs
`cargo xtask accuracy --base <checkout>`. It scores the engine of the base and of the pull request on
the list of the pull request. It fails when the list has at least 1,000 reviewed words and the rate
rose. It also fails when the base has the command and the command fails.

`cargo xtask compare-espeak <corpus.txt>` reads each line with eDeng and with an installed
`espeak-ng`, and prints the lines that differ. Punctuation is not compared. The CI job
`compare-espeak` writes the report for `crates/edeng-kmr/tests/compare.txt` to the job summary. It
informs only and never fails the workflow.

`cargo xtask compare-file <corpus.txt> <expected.txt>` reads each line of the corpus and prints the
lines that differ from the same line of the expected file. Write the sentences of one line with
` | ` between them. Punctuation is compared.

## Language volunteers

Native speakers follow the guide
[Help with your language](https://github.com/ZirekHQ/eDeng/blob/main/docs/modules/ROOT/pages/volunteer.adoc).
They sign up in the
[Language volunteers](https://github.com/ZirekHQ/ZirekHQ.github.io/discussions/categories/language-volunteers)
discussion category and send work through the `Language:` issue forms. The forms add the labels
`volunteer` and `area/language-data`.

When a volunteer issue arrives:

1. Reply within 7 days. The guide promises it.
2. Check that every terms box on the form is ticked. Without them, the answers cannot be used.
3. Check each named source and its licence. Data in MPL-2.0 packs must be CC0, public domain, MIT,
   BSD or Apache-2.0.
4. Ask questions as comments on the issue. Turn the answers into rules with examples,
   `pack/words.tsv` rows or number sections, and name the issue in the `source` of each entry.
5. Credit the volunteer as the form says: in the pack's `NOTICE`, in the `reviewer` column of the
   rows they reviewed, and in the release notes. A volunteer who chose "Not at all" is credited
   only by the issue number.
6. Close the issue with the commit that uses it.

`.github/ISSUE_TEMPLATE/` also holds copies of the org's `bug_report.yaml`, `feature_request.yaml`
and `config.yml`, because a repository's own forms hide the org's. The `Issue forms` workflow fails
when a copy differs from `ZirekHQ/.github`. Change the org's file first, then copy it. The workflow
runs weekly and on pull requests that change these files, so an edit to the org's file makes it fail
there too: copy the changed file in a separate pull request.

## Keep docs up to date

Update docs in the same PR as the code: `README.md`, `CHANGELOG.md`, `AGENTS.md`, the pages under
`docs/` and doc comments. A renamed crate, feature, flag, command or workflow changes everywhere it
appears.

The pages under `docs/modules/ROOT/pages/` are an Antora component that the ZirekHQ docs site
builds. Add a new page to `docs/modules/ROOT/nav.adoc`. Run `cargo xtask check` for the code gates;
the site build runs in the `ZirekHQ.github.io` repository.

Record each design decision that outlasts your change in [`docs/design.md`](../docs/design.md): the
choice, the alternatives you considered, and why. Keep specs and plans out of the repository.

## Commits and PRs

We squash-merge, so the PR title becomes the commit on `main`. Use a Conventional Commit title with
the issue id: `fix: read the Kurmanji ê after a consonant (#123)`, or `NO_ISSUE` when none exists.

Branch names: `<type>/<issue>_<snake_case_description>`, for example `fix/123_kurmanji_e`.

Record user-visible changes under `## [Unreleased]` in `CHANGELOG.md`.

## Working with AI tools (optional)

You are the author of your change. AI tools make mistakes, so use them to help you, not to decide
the fix for you. Before you ask for review:

- read every changed line, and be able to explain why it is there
- run `cargo xtask check` yourself
- check claims in AI-written issue or pull request text against the code
- sign the contributor agreement yourself

The provenance rules in [`AGENTS.md`](../AGENTS.md) apply to AI tools too.

If you use Claude Code, the steps below need two plugins. `.claude/settings.json` registers the
`ustekai-skills` marketplace but enables no plugin, so install them yourself:

```text
/plugin marketplace add austek/ustekai-skills
/plugin install pr-workflow-oss@ustekai-skills
/plugin install pr-review-toolkit@claude-plugins-official
```

The steps need `pr-workflow-oss` 1.23.0 or later. If you installed an older version, run these in a
terminal and restart Claude Code:

```sh
claude plugin marketplace update ustekai-skills
claude plugin update pr-workflow-oss@ustekai-skills
```

If Claude Code does not find a short command name below, add the plugin prefix, as in
`/pr-workflow-oss:next-issue`.

1. `/next-issue`, if you don't know what to work on. It fixes the issue it picks, reviews it and
   commits it. It can also push it, and with push access it can open a pull request that is ready
   for review. Tell it to ask you before it opens or updates one.
2. Or work on an issue yourself. Understand the problem before you accept a fix.
3. `/review-pr-oss --uncommitted` for changes you have not committed, or `--branch` for committed
   ones. Judge each finding yourself.
4. `/create-pr-oss`. Ask it to show you the description before it posts.
5. `/review-pr-oss <pr> --pending`, and read the draft before you submit it.
6. `/land-pr-oss <pr> --autonomy off` or `/babysit-pr-oss <pr> --autonomy off`, so that every push
   waits for you. Without the flag, small fixes are pushed without asking.

## Cut a release

The four crates share one version. Maintainers release them together.

1. Set the new version in `Cargo.toml`, in `[workspace.package]` and in each `[workspace.dependencies]` entry. Each entry pins the exact version, so keep its `=` prefix. Update the version in the `cargo add` lines of `README.md` and `docs/modules/ROOT/pages/installation.adoc`.
   When `schema/language.schema.json` changed since the last release, or the engine accepts something in a pack that the last release rejects, raise one of the three release numbers. A new pre-release suffix is not enough, because an engine does not compare it.
2. Run `cargo check`, then `cargo check --manifest-path fuzz/Cargo.toml`, so both lock files take the new version.
3. In `CHANGELOG.md`, move the `[Unreleased]` entries under a heading for the new version and date.
4. Look for `schema/released/<release numbers>.schema.json`, for example `0.2.0.schema.json` for `0.2.0-alpha.1`.
   - If the file exists, compare it with `cmp schema/language.schema.json schema/released/<release numbers>.schema.json`. When they differ, do not overwrite the file: go back to step 1 and raise a release number.
   - If the file does not exist, copy `schema/language.schema.json` there.

   Run `cargo xtask check`, then commit the change.
5. Run `cargo publish --workspace --locked --dry-run`. Commit first, because the dry run refuses uncommitted changes. Merge the change to `main`.
6. Tag that commit on `main` as `v<version>`, for example `v0.1.0-alpha.1`, and push the tag. Finish the [setup](#release-setup) before the first tag.
7. Approve the `publish` job of the `Release` workflow. A published version cannot be replaced or deleted.
8. Check that crates.io lists the new version of all four crates.

The workflow stops before publishing when the tag does not match the crate versions, when the tagged commit is not on `main`, or when `schema/released/` lacks a copy of the current schema for the release. It also stops when that copy differs from the schema of a version on crates.io with the same release numbers. It reads the schema of that version from its tag, so keep the tag of every published version.

If the workflow fails before it publishes anything, do not move or reuse the tag. Fix the cause on `main`, then release the next version.

The `main` check stops mistakes only. A tag runs the workflow file of the tagged commit, so that commit can remove the check. The real controls are the required reviewers of the `release` environment and a ruleset that restricts who can create `v*` tags.

If publishing stops part way, do not run the workflow again. Publish from your machine instead:

1. Create a new crates.io token with the scopes below. GitHub does not show the value of the stored secret.
2. Check out the tagged commit.
3. For each crate that crates.io lacks, `edeng-normalize` first, then `edeng`, then the others:
   1. Run `cargo publish --locked -p <crate> --dry-run` without the token.
   2. Run `cargo publish --locked -p <crate> --no-verify` with the token in `CARGO_REGISTRY_TOKEN`, set for that command only. `--no-verify` stops build scripts and macros from running while the token is present.
4. Revoke the token.
5. Download the `edeng-wasm` artifact of the failed run: `gh run list --workflow release.yaml --branch <tag>` shows the run id, then run `gh run download <run-id> --name edeng-wasm --dir dist`.
6. If the tag has no GitHub release, create it: `gh release create <tag> --verify-tag --title <tag> --notes "See CHANGELOG.md."`, with `--prerelease` for a tag that has a `-`.
7. Attach both files: `gh release upload <tag> dist/edeng_wasm.js dist/edeng_wasm_bg.wasm --clobber`.

A release that you create in step 6 notifies the docs site by itself. After a successful publish, the `release` job creates the release, `notify` starts `notify-docs.yml` for it, and `assets` attaches the files. If `notify` or `assets` fails, run the failed jobs again. If `notify` still fails, run `gh workflow run notify-docs.yml --ref <tag> -f ref=<tag>`. Run the same command if `notify` was skipped for a release that this run created, which happens when the `release` job fails after it creates the release and is run again.

### Release setup

The workflow needs this setup once. Finish it before the first tag, because GitHub creates a missing environment without any protection.

- A GitHub environment named `release`, with required reviewers, limited to tags `v*`.
- A tag ruleset that restricts the creation of `v*` tags to maintainers.
- A trusted publisher on crates.io for each of the four crates: repository `ZirekHQ/eDeng`, workflow `release.yaml`, environment `release`. The `publish` job exchanges its GitHub identity for a short-lived token, so no secret is stored. crates.io accepts a trusted publisher only for a crate that exists, so a new crate needs one publish from a maintainer's machine with a token, as in the steps above.

Each packaged MPL-2.0 crate has a `LICENSE` and a `NOTICE` link to the files at the root. A new published crate needs both links and an `include` list in its `Cargo.toml`. `edeng-kmr` holds its own `COPYING` with the GPL text and sets `license = "GPL-3.0-or-later"`.

## Commit signing (recommended)

Signed commits are marked Verified on GitHub. See
[GitHub's guide](https://docs.github.com/en/authentication/managing-commit-signature-verification).

## Licence and attribution

Keep the copyright notices in `NOTICE` and in source headers when you copy or convert code or data.
Credits for material in `edeng-kmr` go into `crates/edeng-kmr/NOTICE`.

To write engine code, do not read any eSpeak source, including the ports `espeak-ng-rs` and
`espeak-ng-oxide`. Do not read `dengjen`'s `kurmanji-phonemizer/src/`. The one exception is its
`#[cfg(test)]` blocks. Put eSpeak-derived material only in `crates/edeng-kmr/`, the one crate under GPL-3.0-or-later. Code
outside it is MPL-2.0 and must not be derived from GPL sources. Third-party data outside it, such as
the CMUdict word lists (BSD-2-Clause), keeps its own licence.
[`AGENTS.md`](../AGENTS.md) lists the allowed sources under "Provenance".
