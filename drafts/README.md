# Draft language packs

A language becomes a shipped pack only with voices trained on its sound set. Until then its pack
waits here. No crate includes this folder, so no release ships a draft.

Each draft is a folder, `drafts/<code>/`, where `<code>` is three lowercase letters, such as an
ISO 639-3 code. It holds `language.toml` and each data file that a `[[data]]` entry of
`language.toml` lists. The code is not `zxx`, which means no linguistic content, and not the code of
a language that eDeng ships as `crates/edeng-<code>`.

`cargo xtask check` fails unless each draft:

- loads as a language pack and passes the data audit of a pack;
- reads every example as the example says;
- has a `language` that equals the folder name;
- names its real source in `source`, and in the `source` of each `[[data]]` entry: a `source`
  needs a letter or a digit. After any leading punctuation or spaces, it does not start with
  `REPLACE` in capitals, and its first word is not `replace` in any case;
- has the `licence` `CC0-1.0` or `MPL-2.0`, in `language.toml` and in each `[[data]]` entry.

It also fails on a symbolic link, on a folder inside a draft, and on any other file or folder
here.

When a voice trained on the sound set exists, a maintainer runs `cargo xtask new-language <code>`.
It moves the pack into the crate `crates/edeng-<code>` and removes the draft. To start a pack that
has no draft, use `cargo xtask new-pack <code>`. The guide
[Add a language pack](../docs/modules/ROOT/pages/new-language.adoc) gives the next steps.

A rule example does not prove that the pack reads every mark of a word. The passes drop a
character that no rule matches, such as a virama, and report nothing.
