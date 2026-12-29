# edeng-wasm

Checks a draft [eDeng](https://github.com/ZirekHQ/eDeng) language pack and reads text in a browser. It is not on crates.io. Each GitHub release has `edeng_wasm.js` and `edeng_wasm_bg.wasm`.

```js
import init, { check, phonemize } from "./edeng_wasm.js";

await init();
const problems = JSON.parse(check(packToml));
const sounds = phonemize(packToml, "a a"); // "a | a"
```

- `check` returns a JSON array of `{ "rule": string | null, "message": string }`. Loading stops at the first problem, so the array has at most one item. `rule` is the `match` value of the rule at fault.
- `phonemize` puts one space between sounds and ` | ` between words. It throws a string when the pack does not load or cannot read the text.
- A pack without `[tokens]` gives an error for punctuation.
- `check` does not run the examples of a pack, so an empty result does not mean that the examples are right.
- `phonemize` can give an error that names a letter which `[spelling]` or `[acronym]` would read.
- A combining mark that no rule reads, such as a virama or a nukta, gives an error, as a letter does. An accent gives none only when it composes with its letter into one character that folding reads, as `á` read as `a`. An accent that stays separate, as in `q́` or `ọ́`, gives an error unless a rule reads it. The exception is the dot above after `i`, as in a decomposed `İ`, which counts as read with `i`.
- The pack is the text of its `language.toml`. A pack that declares data files does not load.
