# The initrd of a BusyBox machine (busybox-guests.nix): the machine's whole
# system, or only what it takes to mount the host's store.
{
  lib,
  pkgs,
  name,
  # The machine's own options (busybox-guest-options.nix).
  config,
  init,
  # The modules that it holds.
  modules,
  # The machine's programs, its files by path, and mdev's configuration.
  path,
  files,
  mdevConf,
  # The static BusyBox of a machine that runs from the host's store.
  busybox,
}:

let
  # From the host's store, the initrd holds a static BusyBox, which
  # needs nothing else, and the modules that mount the store,
  # uncompressed, as BusyBox's modprobe reads them, where it looks:
  # /lib/modules. Everything after that is the host's.
  early =
    pkgs.runCommand "losos-guest-${name}-early-modules"
      {
        nativeBuildInputs = [
          pkgs.kmod
          pkgs.xz
          pkgs.zstd
        ];
      }
      ''
        cp -r --no-preserve=mode ${modules} $out
        find $out -name '*.ko.xz' -exec xz -d {} +
        find $out -name '*.ko.zst' -exec zstd -q -d --rm {} +
        for dir in $out/lib/modules/*; do
          depmod -b $out "$(basename "$dir")"
        done
      '';
  # What a machine run from the host's store runs. /init names

  storeContents = [
    {
      object = init;
      symlink = "/init";
    }
    {
      # For programs that run /bin/sh.
      object = pkgs.runCommand "losos-guest-${name}-bin" { } "ln -s ${path}/bin $out";
      symlink = "/bin";
    }
    {
      object = mdevConf;
      symlink = "/etc/mdev.conf";
    }
  ]
  ++ lib.mapAttrsToList (target: object: {
    inherit object;
    symlink = target;
  }) files;

  hostContents = [
    {
      object = init;
      symlink = "/init";
    }
    {
      object = busybox;
      symlink = "/early/busybox";
    }
    {
      object = "${early}/lib/modules";
      symlink = "/lib/modules";
    }
  ];
in
"${
  pkgs.makeInitrd {
    name = "losos-guest-${name}";
    compressor = "zstd";
    contents = if config.fromHostStore then hostContents else storeContents;
  }
}/initrd"
