# The command palette

![The command palette with nothing typed: the built-in apps as one row, the other apps under it, and the desktop's commands](images/command-palette.png)

Super+Space (or the search field in the top bar) opens one search field for
everything. Type to search, in a single ranked list:

- **Apps** from their `.desktop` files: every installed application (XDG data
  dirs, user files first, `Hidden`/`NoDisplay`/`OnlyShowIn` respected) and the
  core apps, plus suggestions learned from your habits.
- **Actions** of apps, from each `.desktop` file's `[Desktop Action]` groups, such as
  Firefox's "New Private Window". The core apps ship their own `.desktop` files
  (`crates/derisk-apps/data`), so "Appearance" opens Settings on that page and
  "Downloads" opens Files there. From a terminal:
  `derisk launch org.derisk.settings --action power`.
- **Notification centre**: the notifications that came in, newest first, also
  those whose card has left the screen. With nothing typed the first three are
  above the apps, and `Older` unfolds the rest under them. Each row shows when
  it came in, the app and the text. Enter or a click does what clicking the card
  does. For a notification without an action that is opening its app, or showing
  its card again when derisk does not know the app. × or Delete dismisses one,
  and `Clear` every one. With nothing typed, the first row below them is the one
  that is picked.
- **Groups** that open in place, so that no kind of row fills the list. Each of
  these is one row with the number of rows it has: the core apps (`Built in`),
  the apps of another system (`Windows`), a virtual machine with its apps while
  Settings shows the machines (`work`), an app's actions (`Settings`), what the
  focused window does (`Focused`) and what the desktop does, such as Lock Screen
  and Restart (`Desktop`). All of them are folded when the palette opens. Enter,
  a click or → lists a group's rows under it, set in, and Enter, a click or ←
  folds it again; ← does so from any of its rows. Typed text still finds the
  rows of a folded group: an entry called exactly what you typed, the only one
  of its group that begins with it and one you picked before are listed
  directly, and so are up to three of the desktop's own. After `>` the desktop's
  commands are listed one by one.
- **Windows** on every workspace; choosing one switches there and focuses it.
- **Menus**: every item in the focused app's global menus
  (`register_menu`), so an app that has menus has palette commands too. Type the
  name of any open app, and its group (`Files`) has everything the top
  bar shows for it, the Window menu included, and the app's own actions after
  that. Picking an item goes to the app's window first, the one used last when it
  has several. An app that is not running has sent no menus, so its group has only
  its own actions.
- **Commands**: window management (snap, maximize, float, tile, close),
  overview, layouts, focus, workspaces and moving the window between them.
- **System actions**: lock, suspend, hibernate, log out, reboot, power off
  (destructive ones need a second Enter), tray items and failed units (restart
  or dismiss). There is no separate system menu, and the top bar's ⚠ count opens
  the palette on them.
- **Tabs and extensions** of a browser that registers them: Danube's tabs
  (switch, close, new tab) and its extensions (enable, disable, options). An
  address typed into the palette opens in Danube, or in the default browser when
  Danube is not running.
- **Files** under your home folder, and other folders named on Settings' Privacy
  page, by name and by what is in them, PDFs and office documents included. A
  file found by its text shows the line that matched and the folder it is in
  (`~/notes · Quarterly budget: rent, …`). The text comes from
  `derisk-index.service`, a user service that indexes home once and then follows
  what changes; hidden files and whatever a `.gitignore` or `.ignore` leaves out
  are skipped, and without the service the palette finds files by name only
  (`crates/derisk-index`).
- **Files on your LosOS boxes** that have the typed text, in LosOS Cloud and in
  LosOS Git's repositories, from every box `losos` is signed in to
  (`budget.md  mattbox · LosOS Cloud › Documents · the rent is due`). A cloud
  file opens its folder in LosOS Cloud and a line in Git opens the file there,
  in the default browser. LosOS Desktop's `losos-boxes search` asks the boxes,
  in the LosOS boxes machine and only while it runs; it never asks for the
  keyring's password, and without it there are no such rows. Nor are there any
  for someone who is not an administrator, since typing must not bring up a
  password dialog (`crates/derisk-services/src/box_search.rs`,
  `plugins/palette/boxes`).

## Requests

Anything else goes to [the assistant](assistant.md):
`open firefox and snap it left`, then Enter. When a typed sentence is something
the assistant understands and no entry title contains all its words, the
assistant row comes first.

A request opens the palette's conversation view: what you asked, each planned
step with its progress (● done, ⟳ waiting for a launched app's window, ✖ failed
and why), and the outcome. Keep typing to follow up; Backspace on an empty field
returns to search, `?` opens the conversation directly, and "New" starts over.
Requests from external agents (`ask` and `dispatch` over the agent protocol)
appear in the same conversation, and the panel shows a ✨ count of agent activity
you haven't seen (or ✨ while a request is still working); click it to open the
conversation. Typing on the overview opens the palette with what you typed.

Prefixes narrow the list: `>` commands, `@` windows, `/` or `~` files, `?` ask
the assistant. ↑/↓ (or Tab, Ctrl+N/P) select, Enter runs, Delete dismisses a
notification, Esc closes. Picks you use often rise to the top. Agents can open and close it with
`{"action":"palette"}` and open files with `{"action":"open","path":...}`
(absolute paths only; executables and `.desktop` files are refused).

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).
