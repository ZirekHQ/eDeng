# Draft language packs

A language becomes a shipped pack only with voices trained on its sound set. Until then its pack
waits here. No crate includes this folder, so no release ships a draft.

Each draft is one file, `drafts/<code>/language.toml`, where `<code>` is three lowercase letters,
such as an ISO 639-3 code.

`cargo xtask check` fails unless each draft:

- loads as a language pack;
- reads every example of its rules as the example says;
- has a `language` that equals the folder name;
- names its real source in `source`, which does not start with `REPLACE`;
- has the `licence` `CC0-1.0` or `MPL-2.0`.

It also fails on any other file or folder here.

A rule example does not prove that the pack reads every mark of a word. The passes drop a
character that no rule matches, such as a virama, and report nothing.
