# Intentional differences

Rows of `parity_words.tsv` that eDeng reads differently on purpose. `stress.rs` skips them by name.

| Rows | eDeng | Recorded output | Reason |
| --- | --- | --- | --- |
| `ba\u{ad}ran`, `ba\u{200c}ran` | one word: `barˈan` | two words: `bˈa rˈan` | eDeng ignores soft hyphens and zero width non-joiners. |

## Caller word lists

The recorded rows do not cover caller lists. eDeng differs from the old crate in two ways.

| Input | eDeng | Old crate | Reason |
| --- | --- | --- | --- |
| A listed word as a hyphen or camel part | uses the entry | ignores the entry | A part is a word to the listener. |
| Bad IPA such as `/ˈsɪlav/` or `/tʰ/` | rejects the line | accepts it | A voice cannot say a symbol outside the inventory. |
