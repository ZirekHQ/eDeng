# Intentional differences

Inputs that eDeng reads differently from the old crate on purpose. The first table lists rows of `parity_words.tsv`, which `stress.rs` skips by name.

| Rows | eDeng | Recorded output | Reason |
| --- | --- | --- | --- |
| `ba\u{ad}ran`, `ba\u{200c}ran` | one word: `barˈan` | two words: `bˈa rˈan` | eDeng ignores soft hyphens and zero width non-joiners. |

## Other inputs

The recorded rows do not hold these inputs.

| Input | eDeng | Old crate | Reason |
| --- | --- | --- | --- |
| `roj?Ew` | two words: `rˈoʒ eʊ.` | one word | A `?` between two letters stays inside the word. The capital after a small letter then splits it. |
| `Dr . Azad`, `Dr .. Azad` | two sentences: `doktˈor.`, `azˈad.` | one sentence | A full stop after a space is not part of the title. |
| `1001000000` | `hɛzˈar jˈɛk mɪljˈon.` | `hɛzˈar mɪljˈon.` | Without `jˈɛk` the number sounds the same as `1000000000`. |

## Old inline tests

The old crate has 118 inline tests. All 301 text inputs that these tests use give the same output in both engines. A test that has the name of an old test, or a row in a `parity_*.tsv` file, runs the input. The tests that call a private function of the old crate have no equivalent, because eDeng has no such function. Their inputs run as rows of `parity_sentences.tsv`.

| Old module | Tests | Where the behaviour runs in eDeng |
| --- | --- | --- |
| `lib` | 31 | `sentences.rs`, by the same names, and `parity_sentences.tsv` |
| `tokens` | 19 | `parity_sentences.tsv`. The old tests read the token list, which eDeng does not have. |
| `numeric`, `phrases`, `numbers`, `spell` | 24 | `numbers.rs`, `parity_numbers.tsv` and `parity_sentences.tsv` |
| `stress`, `suffix`, `letters` | 27 | `stress.rs`, `golden_stress.tsv`, `parity_words.tsv` and the examples of the pack. The old tests give IPA to a private function, so they have no text input. |
| `normalize`, `expand` | 10 | `parity_sentences.tsv` |
| `lexicon` | 7 | `lexicon.rs`, by the same names |

## Caller word lists

The recorded rows do not cover caller lists. eDeng differs from the old crate in two ways.

| Input | eDeng | Old crate | Reason |
| --- | --- | --- | --- |
| A listed word as a hyphen or camel part | uses the entry | ignores the entry | A part is a word to the listener. |
| Bad IPA such as `/ˈsɪlav/` or `/tʰ/` | rejects the line | accepts it | A voice cannot say a symbol outside the inventory. |
