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
- `phonemize` leaves out, without an error, a combining mark that is not alphabetic (a virama or a nukta) and that no rule reads.
- The pack is the text of its `language.toml`. A pack that declares data files does not load.
