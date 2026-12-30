# Programs, menu entries and icons of the image come before those of Flatpak
# apps with the same name or ID, which NixOS has the other way round.
#
# derisk's apps are installed as Flatpaks too (flatpak-losos.nix), and the
# menu keeps the image's own: Flatpak's entries would also list Android,
# Windows and macOS on a computer without support for them. No other Flatpak
# can take the place of something of the system either.
{ lib, ... }:

{
  options.environment.profiles = lib.mkOption {
    apply =
      profiles:
      let
        system = "/run/current-system/sw";
      in
      [ system ] ++ lib.remove system profiles;
  };
}
