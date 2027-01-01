# Exceptions for single apps

`flathub/<app ID>` changes the permissions of one app from Flathub, on top of
those that `nixos/modules/flatpak-sandbox.nix` gives all apps. What a person
sets with `flatpak override` still wins. Say why in a comment.

```ini
# It has an allocator of its own, and closes with ours.
[Context]
unset-environment=LD_PRELOAD;
```

A file can have these lines, and `nixos/pkgs/flatpak/exceptions.nix` refuses
any other:

- `unset-environment=LD_PRELOAD;` under `[Context]` leaves out the hardened
  allocator.
- `features=jit;` under `[Context]` lets the app make machine code while it
  runs (docs/jit.md). Java, browsers and Electron need no file.
- `<name>=talk` under `[Session Bus Policy]` lets the app call a service. The
  ones that start programs outside the sandbox or have passwords are refused.
- `NAME=value` under `[Environment]`.

An app that needs a folder is no case for this: people are asked about
folders. There is no exception from the rules on system calls.
