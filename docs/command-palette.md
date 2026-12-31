# The command palette

Super+Space (or the search field in the top bar) opens one search field for
everything. Type to search, in a single ranked list:

- **Apps** from their `.desktop` files: every installed application (XDG data
  dirs, user files first, `Hidden`/`NoDisplay`/`OnlyShowIn` respected) and the
  core apps, plus suggestions learned from your habits.
- **App actions** from each `.desktop` file's `[Desktop Action]` groups, such as
  Firefox's "New Private Window". The core apps ship their own `.desktop` files
  (`crates/derisk-apps/data`), so "Appearance" opens Settings on that page and
  "Downloads" opens Files there. From a terminal:
  `derisk launch org.derisk.settings --action power`.
- **Groups** that open like a submenu, so that no kind of row fills the list.
  Each of these is one row: the core apps (`System apps ›`), the apps of another
  system (`Windows ›`, 43 apps), a virtual machine with its apps while Settings
  shows the machines (`work ›`), an app's actions (`Settings ›`, 18 actions),
  what the focused window does (`Window ›`) and what the desktop does, such as
  Lock Screen and Restart (`System actions ›`). Enter, a click or → opens a
  group and searches in it alone; Backspace on an empty field, ← or the group's
  name goes back. An entry called exactly what you typed, the only one of its
  group that begins with it and one you picked before are listed directly, and
  so are up to three of the desktop's own. After `>` the desktop's commands are
  listed one by one.
- **Windows** on every workspace; choosing one switches there and focuses it.
- **App commands**: every item in the focused app's global menus
  (`register_menu`), so an app that has menus has palette commands too.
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
step with its progress (✔ done, ⟳ waiting for a launched app's window, ✖ failed
and why), and the outcome. Keep typing to follow up; Backspace on an empty field
returns to search, `?` opens the conversation directly, and "New" starts over.
Requests from external agents (`ask` and `dispatch` over the agent protocol)
appear in the same conversation, and the panel shows a ✨ count of agent activity
you haven't seen (or ✨ while a request is still working); click it to open the
conversation. Typing on the overview opens the palette with what you typed.

Prefixes narrow the list: `>` commands, `@` windows, `/` or `~` files, `?` ask
the assistant. ↑/↓ (or Tab, Ctrl+N/P) select, Enter runs, Esc closes. Picks you
use often rise to the top. Agents can open and close it with
`{"action":"palette"}` and open files with `{"action":"open","path":...}`
(absolute paths only; executables and `.desktop` files are refused).

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).
