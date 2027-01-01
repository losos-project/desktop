# Design rules

What derisk, mcsapi's components and every other interface here may not do, and
how that is checked. No rule depends on somebody remembering it: `nix flake
check` fails on the first list, and an agent looks for the second in the running
system.

## Checked in the code

`cargo losos-rules --design` reads the Rust code without its tests, and the
strings and styles of JavaScript, TypeScript, Python and CSS. It is part of
`nix flake check` in this repository, in derisk and in mcsapi.

| Rule | Not allowed | Instead |
| --- | --- | --- |
| `gray-text` | gray text | the text colour; an app's own description, a disabled item and the hint in an empty field have a widget each |
| `fixed-size` | a number for a distance, a height or a letter size | mcsapi's `Measure`, which is compact without a touchscreen |
| `fixed-color`, `fixed-font` | a colour or a font written out | the theme |
| `bare-scroll` | a part that scrolls and shows no bar | `ScrollArea` |
| `own-frame` | a frame or a shadow around content | nothing; a warning and a field get theirs from the kit |
| `tick-box` | a tick box, a check mark | a switch; a dot for the chosen one of several or a finished step |
| `hardcoded-address` | a URL with its host, an IP address | a setting, or what the system says |
| `hardcoded-path` | an absolute path that can be elsewhere | a setting, XDG, systemd's directories, `PATH` |
| `hardcoded-name` | a name on the repository's list, such as Flathub | what the list says to ask |
| `unwanted-crate` | a dependency the repository gave up, such as egui | what the list says |

The type system holds what it can. An entry of a sidebar can't be made without
its icon, for example.

### When it fails

The finding names the file, the line and what to use instead. In this repository
run `just check-rules --design`, and in derisk's dev shell
`cargo losos-rules --design`.

- **The code is new**: use what it names.
- **Old code moved to another file**: `--design --update` takes its findings
  along. It writes lower counts down too, and never a higher one.
- **The rule doesn't mean this case**: add the file under `allowed` in
  `nix/design-rules/<crate>.json`, with the reason. A reviewer sees it there.

`old` in the same files counts what was there when the rules came. A count may
fall and not rise. `nix/design-rules.json` has the repository's names and
crates, and can list under `waiting` a rule that only informs for now.

### A new rule

A name or a crate is a line in `nix/design-rules.json`. Any other rule goes into
[cargo-losos-rules](https://github.com/losos-project/common/tree/main/crates/cargo-losos-rules),
whose `src/design/` has a file for each kind. `--design --init` counts what is
there already.

## No word twice

A window shows no word twice: not a heading that repeats the entry chosen in the
sidebar, not "7 apps" under "Apps". derisk's tests draw each view without a
screen, read its text back and fail on a word that is there a second time.

- One and several are the same word. Small words, numbers and whole sentences
  don't count.
- What a person, an app or a network is called doesn't count either: a test
  names those words, as it does the few that have to be there twice.
- A page that the sidebar is open at has no title of its own, only a line with
  its state and its buttons (`Frame::state` in `derisk-gpui-kit`).

A new view gets its test in `tests/words.rs` of its crate, with `Screen` and
`Sealed` from `derisk_gpui_kit::reading`.

## Checked in the running system

Some rules can't be seen in the code: questions are dialogs, an app has no bar
with actions at its bottom, and its actions are in the menus, the right click
and the search.
[`tools/agent/design-review/rules.md`](https://github.com/losos-project/desktop/blob/main/tools/agent/design-review/rules.md)
lists them. Every Sunday OpenCode uses the newest image and says for each rule
whether it is kept, with pictures ([A judge for the design](design-review.md)).
That is a model's opinion, so it stops no pull request.
