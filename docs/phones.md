# Phones

LosOS Desktop connects to phones that run
[KDE Connect](https://kdeconnect.kde.org), or
[LosOS Connect](https://github.com/losos-project/connect), our own app for
iPhones and Android phones. Turn on **Settings › Phones › Connect to phones**, and the phones on
your network that have the app open are listed. Press **Pair** and accept on the
phone, if it shows the same code.

![Settings, Phones: a phone was asked to pair and the page shows the code](images/phones.png)

A phone is paired until you press **Forget** on that page or unpair it in the
app, and connects by itself when both are on one network.

## What a phone can do

| | KDE Connect on Android | LosOS Connect |
| --- | --- | --- |
| Send files, which are saved in Downloads | yes | yes |
| Lock the computer, and see whether it is locked | no | yes |
| See the system's version, whether an update is ready and how many apps have one | no | yes |
| See whether [Schizo mode](schizo-mode.md) is on | no | yes |
| See your other systems, and start or stop one | no | yes |

No phone can unlock the computer. The computer does not send files to a phone
yet, and it ignores links and texts that a phone sends. LosOS Connect is not in
the App Store or on Google Play.

On an iPhone, a Live Activity shows the computer on the lock screen, with a
button that locks it. On Android, a notification does.

The same app [brings your files over from an old computer](moving.md).

## How it connects

The work is done by `derisk-connect` (`crates/derisk-connect` in derisk), a user
service that `nixos/modules/phones.nix` starts with the session. Until the
switch is on, it only waits for Settings on `$XDG_RUNTIME_DIR/derisk/connect.sock`.
It speaks version 8 of KDE Connect's protocol.

- The computer calls the phone, never the other way round. It listens on no
  port, and the firewall has none open for it. This also works behind
  [the network machine](network-machine.md), which passes mDNS on.
- It finds phones over mDNS (`_kdeconnect._udp`), through systemd-resolved, and
  calls one only after you press **Pair**, or while it is paired.
- The connection is encrypted with TLS. Before that, a phone learns only a random
  ID and the name "Computer".
- A phone makes its own certificate. The code on both screens is made of both
  public keys and the time, and a paired phone has to show the same certificate
  each time.
- Its key and the paired phones are in `~/.local/state/derisk-connect`, which
  only you can read.

In Schizo mode the local network cannot be reached, so phones are not connected
while it is on.

## The packets of our own

Both are lines of JSON, as the rest of KDE Connect's protocol is. An app that
does not know them ignores them.

`kdeconnect.losos.status` goes to the phone when it connects, when it asks and
when something changes. What the computer cannot find out is left out.

| Field | Value |
| --- | --- |
| `version` | the version of LosOS Desktop that runs |
| `update` | `current`, `installing`, or `restart` when a new version waits for a restart |
| `appUpdates` | how many apps have an update, counted once an hour |
| `schizoMode` | `true` or `false` |
| `machines` | your systems, each with `id`, `name` and `running` |

`kdeconnect.losos.request` comes from the phone, with `request` being `status`,
`start` or `stop`, and `machine` the `id` of the system to start or stop.

`journalctl --user -u derisk-connect` says which phones it reached and why one
was not.
