# LosOS's own line in the UKI's .sbat section, the way a distribution's is:
# shim refuses a program whose generation is older than the one its list in
# the firmware asks for, whatever its signature (docs/secure-boot.md). A UKI
# from before this line, with systemd's lines only, can't be named there
# without naming every distribution's.
#
# Raise the generation in the release that closes a hole an earlier UKI can
# be started for. Nothing refuses the earlier ones yet: that takes a program
# that writes `losos,<generation>` into shim's list, and only once no release a
# PC may fall back to has the lower one.
#
# The installed system and the installer medium both import this. ukify adds
# the stub's lines and leaves out its own default, which is the `uki` line.
{ config, pkgs, ... }:

let
  sbat = pkgs.writeText "losos.sbat.csv" ''
    sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md
    uki,1,UKI,uki,1,https://uapi-group.org/specifications/specs/unified_kernel_image/
    losos,1,LosOS Desktop,losos-desktop,${config.system.image.version},https://github.com/losos-project/desktop
  '';
in
{
  boot.uki.settings.UKI.SBAT = "@${sbat}";
}
