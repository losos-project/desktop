# derisk

[derisk](https://github.com/losos-project/derisk) is the desktop of LosOS
Desktop: a Wayland compositor and shell built on
[mcsapi](https://github.com/losos-project/mcsapi), with its own login screen,
installer pages, portal backend and apps. It also runs on other distributions,
in a window of another desktop or [as Flatpaks](flatpak-remote.md).

![The desktop with two tiled windows: Files on the left and Text Editor on the right](images/tour-tiled.png)

| Page | What it covers |
| --- | --- |
| [The command palette](command-palette.md) | Super+Space: what it finds and its prefixes |
| [Palette and overview plugins](derisk-plugins.md) | WebAssembly plugins, their limits, and the programs that feed them |
| [Agents and derisk](agent-protocol.md) | The agent protocol, MCP, computer use, and the accessibility tree |
| [Windows in derisk](derisk-windows.md) | Machines' windows, the clipboard, dialogs, attention, screen sharing |
| [The derisk session](derisk-session.md) | systemd units, logind, notifications, the tray, command-line options |
| [Locking and logging in](derisk-lock-and-login.md) | The lock screen, idle times, the polkit dialog, the display manager |
| [Keyboard layouts and special keys](keyboard.md) | Switching layouts with Caps Lock, adding them, volume and brightness keys |
| [Themes and wallpaper](themes.md) | Theme files, what the session publishes, wallpapers |
| [Branding](branding.md) | The system's name, logo, accent and wallpaper |
| [App permissions](app-permissions.md) | The Privacy page of Settings |
| [derisk's apps](derisk-apps.md) | Files, Settings, Store and the others, and how GPUI draws them |
| [Design rules](design-rules.md) | What an interface may not do, and how it is checked |
| [Working on derisk](derisk-development.md) | Building, crates, the browser demo, Flatpaks, releases |

[The terminal](terminal.md), [the Agent](agent.md),
[Enhanced Assistance](enhanced-assistance.md), [Ask derisk](assistant.md),
[the Store](store.md), [screenshots](screenshots.md) and
[how the desktop draws](rendering.md) have pages of their own.

## Keyboard

| Chord | Action |
| --- | --- |
| Super+Space | Command palette |
| Super (tap), Super+A | Overview (typing opens the palette) |
| Super+←/→/↑/↓ | Snap halves and quarters, maximize, restore, minimize |
| F11 | [Fullscreen](derisk-windows.md#fullscreen) and back, in every app |
| Super+1…9 / Super+Shift+1…9 | Switch workspace / move the window there (one past the last opens a new workspace) |
| Super+J / Super+K, Alt+Tab | Focus next / previous |
| Super+Enter | Promote to the main pane |
| Super+Q | Close |
| Super+F / Super+T | Float / tile |
| Super+M / Super+Shift+M | Monocle / tall |
| Super+B | Focus the top bar, or open the app's menus on a [narrow screen](derisk-windows.md#narrow-screens) (Tab moves on, Escape returns to the window) |
| Print | Screenshot of the whole screen, secrets blacked out, to Pictures/Screenshots |
| Escape | Leave the overview |

Settings → Shortcuts rebinds the single-chord ones (palette, overview, focus,
promote, close, float, tile, fullscreen, layouts) or turns them off; the families
(Super+digits, Super+arrows, Alt+Tab) stay fixed.

## What is missing

The change that finishes one of these ticks it and leaves it here.

- [ ] Popup grabs. A client's request for one is ignored.
- [x] A bridge from D-Bus menus (`com.canonical.AppMenu.Registrar`) to
      [the menu in the top bar](derisk-session.md#menus). Apps can also register
      theirs [over the agent protocol](agent-protocol.md#menus).
- [ ] The desktop's own title bar for apps that insist on drawing their own, such
      as GTK's.
