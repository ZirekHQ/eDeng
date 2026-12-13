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

## Caller word lists

The recorded rows do not cover caller lists. eDeng differs from the old crate in two ways.

| Input | eDeng | Old crate | Reason |
| --- | --- | --- | --- |
| A listed word as a hyphen or camel part | uses the entry | ignores the entry | A part is a word to the listener. |
| Bad IPA such as `/ˈsɪlav/` or `/tʰ/` | rejects the line | accepts it | A voice cannot say a symbol outside the inventory. |
