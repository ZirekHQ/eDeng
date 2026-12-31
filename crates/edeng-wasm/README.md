# edeng-wasm

Checks a draft [eDeng](https://github.com/ZirekHQ/eDeng) language pack and reads text in a browser. It also finds the nearest sound of a voice to a sound that the voice lacks. It is not on crates.io. Each GitHub release has `edeng_wasm.js` and `edeng_wasm_bg.wasm`.

```js
import init, { check, check_examples, phonemize } from "./edeng_wasm.js";

await init();
const problems = JSON.parse(check(packToml));
const failures = JSON.parse(check_examples(packToml)); // throws if the pack does not load
const sounds = phonemize(packToml, "a a"); // "a | a"
```

- `check` returns a JSON array of `{ "rule": string | null, "sound"?: string, "message": string }`. `rule` is the `match` value of the rule at fault. `sound` is the symbol of the inventory at fault, and the key is absent when no one sound is at fault. The first item is the problem that stops loading, and the rest come by line. There is one item for each rule, class or section at fault, and at most 100 items, so a pack with more faults does not list them all. A check that depends on a faulty part is left out, so more items can appear after that part is fixed. A fault that hides other parts of the pack, such as text that is not TOML, comes alone.
- `phonemize` puts one space between sounds and ` | ` between words. It leaves out a word without sounds. It throws a string when the pack does not load or cannot read the text.
- A pack without `[tokens]` gives an error for punctuation.
- `check` does not run the examples of a pack, so an empty result does not mean that the examples are right. `check_examples` runs them.
- `check_examples` runs every example of the pack as `cargo xtask check` does. It returns a JSON array of `{ "rule": string | null, "word": string, "expected": string, "got": string, "fired": boolean }`, one item for each failure. `rule` is the `match` value of the rule under test, and `null` for an example that has none, such as one of `[[example]]`. `fired` is `false` when the rule, suffix or repair under test did not fire. It throws a string when the pack does not load.
- `phonemize` can give an error that names a letter which `[spelling]` or `[acronym]` would read.
- A combining mark that no rule reads, such as a virama or a nukta, gives an error, as a letter does. An accent gives none only when it composes with its letter into one character that folding reads, as `á` read as `a`. An accent that stays separate, as in `q́` or `ọ́`, gives an error unless a rule reads it. The exception is the dot above after `i`, as in a decomposed `İ`, which counts as read with `i`.
- The pack is the text of its `language.toml`. A pack that declares data files does not load.

## Nearest sound

A voice that reads another language lacks some of its sounds. A sound set is the list of symbols that the voice has.

```js
import init, { nearest, map_to } from "./edeng_wasm.js";

await init();
const set = JSON.stringify(["a", "c", "k"]);
const candidates = JSON.parse(nearest("cʰ", set, 3)); // ["c", "k"]
const mapped = JSON.parse(map_to(JSON.stringify(["cʰ", "a"]), set));
// { phonemes: ["c", "a"], approximate: [["cʰ", "c"]] }
```

- `nearest` returns up to `count` sounds of the set, nearest first. A symbol that the set holds comes first. The result is empty when the set has no sound of the class of the symbol, vowel or consonant.
- `map_to` replaces each sound that the set does not hold with its nearest one. `approximate` lists each replaced pair once.
- The set holds a sound when it has the whole symbol, or each of its characters: a set with `k` and `ʰ` holds `kʰ`. The result then joins the spellings of the set. A character that the set lacks counts when the set has each character of its decomposed form, as `i` and U+0303 for `ĩ`. A whole symbol of the set wins over its characters. The set holds a joined sound only if reading it, with the longest symbol of the set at each position, gives the same parts: a set with `a`, `ĩ` written as `i` and U+0303, and `ai` does not hold `aĩ`, because a voice reads `ai` first. Sounds are joined only for the asked symbol, so no other candidate is a joined one.
- Both take one sound per item, without stress marks. `phonemize` writes a stress mark in front of its sound and ` | ` between words, so split these off first.
- Two symbols are one sound when they are equal in Unicode NFC with `g` (U+0067) read as `ɡ` (U+0261). The result has the spelling of the set, also for each part of a joined sound, and `approximate` does not list it. Of two spellings of one sound in the set, the lower code points win.
- A consonant needs no row for its long form: one `ː` at its end is dropped to find the row. So `tː` plays as `t` in a set that does not hold `tː`, and `approximate` lists the pair. A long vowel needs its own row.
- Both throw a string that names a symbol which the set does not hold and which has no row in [`data/sound-features.tsv`](data/sound-features.tsv). `map_to` also throws it for a symbol which the set does not hold and whose class the set lacks.
- Each row has four features. The distance of two sounds is the number of features that differ. At the same distance, the closer articulation wins, so `r` plays as `ɹ` rather than `d` in the English set. The gap counts the steps of place and manner for a consonant, and of height and backness for a vowel, in the orders of the table header. At the same gap, a consonant prefers its own long or short form, so `kʷː` plays as `kʷ` rather than `k`. The lower Unicode code point of the symbols in NFC with `ɡ` decides the rest.
