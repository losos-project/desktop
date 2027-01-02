# From an old computer to this one

LosOS Connect copies a person's files from their old computer to their new one
over the network, and is on every LosOS Desktop. For Windows, macOS and other
Linux systems it is at
[losos-project/connect](https://github.com/losos-project/connect), and so is the
same app for [phones](phones.md).

1. Open LosOS Connect on both computers, which have to be on the same network.
   Press **The old one** on one and **The new one** on the other, and pick the
   old one there.

   ![LosOS Connect asks which computer this is](images/moving-start.webp)

2. Both show six digits. If they are the same, press **Yes** on the old one.

   ![The old computer shows the digits of the new one](images/moving-digits.webp)

3. Pick the folders there: Desktop, Documents, Downloads, Music,
   Pictures, Videos, and any other folder in the home that is not hidden.

Nothing on the new computer is replaced. A file that is there already is not
copied again, so a copy that broke off goes on where it was, and another file of
the same name is kept beside the new one. Hidden folders stay behind: they have
programs' passwords and settings, which fit the old system only. To keep those,
[back up to a LosOS box](backup.md).

## How they reach each other

The new computer calls the old one at TCP port 1765, and finds it over mDNS
(`_losos-moving._tcp`). Everything between them is encrypted with TLS 1.3, and
the six digits are made of both computers' certificates, so nobody can be between
the two without the digits being different. The app's repository
[has the details](https://github.com/losos-project/connect/blob/main/docs/moving.md).

LosOS Desktop can be either one. As the old computer it is called at the address
of [the network machine](network-machine.md#reached-from-the-network), which lets
that port through to the host and no other. The app listens at it only while it
is open and waits as the old computer.

[Schizo mode](schizo-mode.md) cuts the computer off from the local network, so
turn it off to copy.

## The pieces

| Piece | Where |
| --- | --- |
| The app | The flake input `connect`, `nixos/pkgs/losos-connect.nix`, `nixos/modules/connect.nix` |
| The port, and who may call | `reached` in `nixos/modules/network-addresses.nix` |
| The way through the network machine | `nixos/modules/network-machine-netd.nix`, `network-machine-links.nix` |
| The host's address in what it says over mDNS | `src/losos-netd/src/mdns/readdress.rs` |
