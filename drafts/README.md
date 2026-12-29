# Draft language packs

A language becomes a shipped pack only with voices trained on its sound set. Until then its pack
waits here. No crate includes this folder, so no release ships a draft.

Each draft is a folder, `drafts/<code>/`, where `<code>` is three lowercase letters, such as an
ISO 639-3 code. It holds `language.toml` and each data file that a `[[data]]` entry of
`language.toml` lists.

`cargo xtask check` fails unless each draft:

- loads as a language pack and passes the data audit of a pack;
- reads every example as the example says;
- has a `language` that equals the folder name;
- names its real source in `source`, and in the `source` of each `[[data]]` entry: a `source`
  needs a letter or a digit. After any leading punctuation or spaces, it does not start with
  `REPLACE` in capitals, and its first word is not `replace` in any case;
- has the `licence` `CC0-1.0` or `MPL-2.0`, in `language.toml` and in each `[[data]]` entry.

It also fails on a symbolic link, and on any other file or folder here.

A rule example does not prove that the pack reads every mark of a word. The passes drop a
character that no rule matches, such as a virama, and report nothing.
