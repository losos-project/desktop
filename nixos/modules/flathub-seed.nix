# Flathub's catalogue from the first start on: the installer runs this from
# the `/usr` it has just written, and puts what it fetched into the new root
# (src/losos-installer/src/catalogue.rs), so the Store is full before the
# computer was ever online. flathub-catalogue.nix keeps it fresh from there.
# FlatPark is not seeded: an unreachable flatpark.org must not fail the
# install. Its remote is added at first boot and its catalogue fetched later.
#
# It is on `/usr` rather than on the medium, which has no room for Flatpak
# and what it needs, and so an older medium still pins this system's key.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (config.image.repart.verityStore) partitionIds;

  # The remote is the one flatpak-flathub.service adds, which then finds it
  # there. An install that stops here goes on without a catalogue.
  seed = pkgs.writeShellApplication {
    name = "losos-flathub-seed";
    runtimeInputs = [
      config.services.flatpak.package
      pkgs.coreutils
    ];
    text = ''
      export HOME=/tmp
      flatpak remote-add --system --if-not-exists flathub ${./flathub.flatpakrepo}
      flatpak update --system --appstream --noninteractive flathub
      # Without a network, `update` says so and still exits 0.
      test -e "/var/lib/flatpak/appstream/flathub/$(flatpak --default-arch)/active/appstream.xml.gz"
    '';
  };
in
{
  image.repart.partitions.${partitionIds.store} = {
    storePaths = [ seed ];
    # Where the installer looks for it: /usr/lib/losos/flathub-seed.
    contents."/lib/losos/flathub-seed".source = lib.getExe seed;
  };
}
