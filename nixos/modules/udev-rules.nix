# /etc/udev/rules.d as a real directory of links, not one link to a directory.
#
# NixOS makes the whole directory one link into the store. systemd 262's udevd
# remembers each rules file by its path under /etc, then looks for changes by
# the path the link leads to. The two never match, so it reads every file again
# at each batch of device events, and whatever waits for udev waits for that.
# In a real directory both paths are the same.
{ config, lib, ... }:
let
  rules = config.environment.etc."udev/rules.d".source;
in
{
  config = lib.mkIf config.services.udev.enable {
    environment.etc = {
      "udev/rules.d".enable = false;
      # The `*` is what makes NixOS link each file on its own.
      losos-udev-rules = {
        target = "udev/rules.d";
        source = "${rules}/*";
      };
    };
  };
}
