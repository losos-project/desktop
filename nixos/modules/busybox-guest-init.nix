# /init of a BusyBox machine (busybox-guests.nix): what runs in its initrd
# until the machine's program takes its place as PID 1.
{
  lib,
  pkgs,
  name,
  # The machine's own options (busybox-guest-options.nix).
  config,
  # The host's modules, and the ones in the machine's initrd.
  hostModules,
  modules,
  # The machine's programs, its files by path, and mdev's configuration.
  path,
  files,
  mdevConf,
  # The static BusyBox of a machine that runs from the host's store.
  busybox,
  # Kicksecure's sysctls, where the machine is hardened.
  hardened,
  sysctl,
}:

let
  storeInit = ''
    #!${pkgs.busybox}/bin/sh
    export PATH=${path}/bin MODULE_DIR=${modules}/lib/modules
    mkdir -p /proc /sys /dev /run /tmp
    mount -t proc proc /proc
    mount -t sysfs sysfs /sys
    mount -t devtmpfs devtmpfs /dev
    say() { echo "losos-guest: $* ($(cut -d' ' -f1 /proc/uptime) s)" >&2; }
    say "init started"
  '';

  hostInit = ''
    #!${busybox}/bin/sh
    PATH=${busybox}/bin
    mkdir -p /proc /sys /dev /run /tmp /nix/store /etc /bin
    mount -t proc proc /proc
    mount -t sysfs sysfs /sys
    mount -t devtmpfs devtmpfs /dev
    say() { echo "losos-guest: $* ($(cut -d' ' -f1 /proc/uptime) s)" >&2; }
    say "init started"
    for m in virtio_pci vmw_vsock_virtio_transport 9pnet_virtio 9p; do
      modprobe "$m" || echo "losos-guest: cannot load $m" >&2
    done
    say "9p loaded"
    mount -t 9p -o ro,trans=virtio,version=9p2000.L,msize=1048576,cache=loose nix-store /nix/store \
      || { echo "losos-guest: cannot mount the host's store" >&2; exit 1; }
    say "the host's store is mounted"
    ${lib.concatStrings (
      lib.mapAttrsToList (target: object: ''
        mkdir -p "$(dirname ${lib.escapeShellArg target})"
        ln -sfn ${object} ${lib.escapeShellArg target}
      '') (files // { "/etc/mdev.conf" = mdevConf; })
    )}
    for tool in ${path}/bin/*; do
      ln -sf "$tool" /bin/
    done
    say "links made"
    export PATH=${path}/bin MODULE_DIR=${hostModules}/lib/modules
  '';

  mainInit = ''
    mount -t tmpfs -o mode=0755 tmpfs /run
    mount -t tmpfs tmpfs /tmp
    mkdir -p /dev/pts /dev/shm
    mount -t devpts devpts /dev/pts
    hostname ${name}
    ${lib.optionalString hardened (
      lib.concatStrings (
        lib.mapAttrsToList (key: value: ''
          sysctl -q -w ${lib.escapeShellArg "${key}=${toString value}"} \
            || echo "losos-guest: cannot set ${key}" >&2
        '') sysctl
      )
    )}
    for m in virtio_pci vmw_vsock_virtio_transport 9pnet_virtio 9p ${lib.escapeShellArgs config.modules}; do
      modprobe -q "$m" || echo "losos-guest: cannot load $m" >&2
    done
    ${lib.concatMapStrings (s: ''
      mkdir -p ${lib.escapeShellArg s.target}
      mount -t 9p -o trans=virtio,version=9p2000.L,${
        if s.writable then "rw" else "ro"
      } ${lib.escapeShellArg s.tag} ${lib.escapeShellArg s.target} \
        || echo "losos-guest: cannot mount ${s.target}" >&2
    '') config.shares}
    ${lib.optionalString (config.moduleDir != null) ''
      export MODULE_DIR=${lib.escapeShellArg config.moduleDir}
    ''}
    say "shares mounted"
    # The kernel has no uevent helper, so mdev reads its events
    # itself, in the background, after making what is there now.
    mdev -s
    mdev -d
    say "devices made"
    for step in /etc/init.d/*; do
      [ -x "$step" ] && "$step"
    done
    say "starting ${config.init}"
    exec ${config.init}
  '';
in
# From the host's store, the script's text names its store paths
# without depending on them, so they stay out of the initrd.
pkgs.writeScript "losos-guest-${name}-init" (
  if config.fromHostStore then
    builtins.unsafeDiscardStringContext (hostInit + mainInit)
  else
    storeInit + mainInit
)
