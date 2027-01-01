# Translations

The first-time setup offers the languages in `nixos/modules/languages.json`.
Coding agents in CI translate the text of derisk, mcsapi and this repository
into all of them. Until a text is translated it shows in English.

## Writing text

Write the English text in the code, inside `t!`:

```rust
use derisk_words::t;

t!("Shut down")
t!("Delete %{name}?", name = file.name())
```

The English text is what its translation is looked up by, so there is no key to
make up. Changed English counts as a new text.

This repository's own programs take `t!` from `src/losos-words` instead. Each of
them starts with `Words::speak_environment()`, or it stays English. Danube runs
in a machine of its own, which gets the language as `LOSOS_LANG`. Its `LANG`
stays as it is, because Danube would tell every site.

- Write whole sentences. A sentence put together from pieces can't be
  translated, as other languages have another order.
- Give one thing and several things a text each: `"1 file"` and
  `"%{count} files"`. The second is translated to be right for any number.
- A constant is made before the language is known. Mark its text with `mark!`
  and show it with `Words::of(TEXT)`.
- Leave out what no person reads, such as logs, and what a program reads, such
  as keys and IDs. Never compare with a translated text.
- The plugins of the command palette and the overview use `t!` from their SDK.
- The names and comments in `crates/derisk-apps/data/*.desktop` are translated
  as they are.

## Where the translations are

Each crate with text has a folder in `locales/`, with a TOML file for each
language:

```toml
"Delete %{name}?" = "Zmazať %{name}?"
"Shut down" = "Vypnúť"
```

The files are built into the programs by
[rust-i18n](https://github.com/longbridge/rust-i18n). `de-AT` reads `de.toml`.
Chinese and Portuguese have a file for each country instead, such as
`pt-BR.toml`. In mcsapi the files are in `crates/mcsapi-components-gpui/locales/`,
because derisk builds that crate by itself.

To correct a translation, edit its line. CI doesn't translate it again while the
English text stays the same. The same file takes translations that people write.

## In CI

`translations.yml` runs once a day on desktop's main branch:

1. `tools/agent/words/next` takes the repositories in turn and lists the texts
   that have no translation. An agent gets 300 texts in one language, as a small
   model mixes two up. It is the language that misses the most of the setup, the
   installer and the login screen, and their texts come first.
2. The [agent](ci-agents.md) writes the translations to one file. It has the
   code at hand, to see where a text is shown.
3. `tools/agent/words/land` puts them into `locales/`. It leaves out a
   translation that hasn't the same `%{name}`s as the English text, or that has
   an address, a hidden character or a length that the English text doesn't
   explain. Those are tried again. Translations of text that is gone are
   removed.
4. The result is pushed to a branch `translations/…`, as one open pull request in
   each repository. The workflow then starts again, up to ten times a day.

Nobody reads the translations before the pull request, and a small model makes
mistakes. Read the languages you know before you merge.

To add a language, add its locale to `nixos/modules/languages.json`. The setup
needs its name too, in derisk's `crates/derisk-install/src/locale/language.rs`.

`MERGE_TOKEN` and `OPENCODE_CID` are the actions secrets that it needs, as for
[merge conflicts](ci-agents.md#merge-conflicts). The repository variable
`TRANSLATIONS` set to `off` stops it.

To see what is missing:

```bash
$(tools/words/build) count ../derisk $(jq -r '.[]' nixos/modules/languages.json)
```

`tools/agent/words/test` tries all of this but the agent.
