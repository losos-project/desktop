# The USB machine that stays on (peripherals-usb.nix, docs/peripherals.md).
# The test VM has two USB controllers the host can spare: `on`, with a serial
# adapter in it since before the start, and `pt`, which is empty.
#
# - `on` is sys-usb-online's from the start, and the adapter gets its machine;
#   `pt` stays the host's, and sys-usb doesn't run;
# - a stick in `pt` starts sys-usb, and sys-usb killed leaves the adapter
#   where it is;
# - with the adapter and the stick gone, sys-usb stops and sys-usb-online
#   doesn't;
# - sys-usb-online killed comes back by itself, and so does the adapter.
#
# ./peripherals.nix has the rest, and says how the machines run here.
{ lib, hostPkgs, ... }:

{
  name = "losos-desktop-peripherals-online";
  globalTimeout = 2 * 3600;

  node.pkgsReadOnly = false;

  nodes.machine = {
    imports = [ ./peripherals/node.nix ];
    virtualisation.qemu.options = [
      "-device qemu-xhci,id=on,addr=0x0f"
      "-chardev null,id=line"
      # Without always-plugged, QEMU plugs it in once its line's end is open.
      "-device usb-serial,bus=on.0,id=adapter,chardev=line,always-plugged=on"
    ];
  };

  testScript = lib.concatStringsSep "\n" [
    (import ./peripherals/driving.nix { inherit hostPkgs; })
    (builtins.readFile ./peripherals/online.py)
  ];
}
