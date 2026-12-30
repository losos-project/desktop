# puredarwin-predeploy.sh on a made-up disk, laid out as PureDarwin's: what
# shows its apps in windows of their own lands on it, root's and startable,
# the new kernel names the ID the disk's other extensions ask for, and all of
# it again changes nothing. kc-builder is a stand-in that lists what it joins.
{ pkgs }:

let
  predeploy = pkgs.callPackage ../pkgs/puredarwin-predeploy.nix {
    kc-tools = pkgs.writeShellScriptBin "kc-builder" ''
      echo "$@" | grep -o '[A-Za-z]*\.kext' > parts
      while [ "$1" != -o ]; do shift; done
      printf '<key>_PrelinkKCID</key>\n<data>bmV3</data>\n' > "$2"
    '';
  };
in
pkgs.runCommand "losos-puredarwin-predeploy"
  {
    nativeBuildInputs = [
      pkgs.dosfstools
      pkgs.e2fsprogs
      pkgs.mtools
      pkgs.util-linux
      predeploy
    ];
  }
  ''
    mkdir -p root/{System/Library/Kernels,Library/KernelCollections,Library/LaunchDaemons,usr/sbin}
    mkdir -p root/System/Library/Extensions/{First,Second,Left}.kext
    echo kernel > root/System/Library/Kernels/kernel
    printf '<key>_BootKCID</key>\n<data>b2xk</data>\n' \
      > root/Library/KernelCollections/AuxiliaryKernelExtensions.kc
    printf 'set -- "$@" -kext "$KEXTS/%s.kext"\n' First Second > root/usr/sbin/pd-rebuild-kc

    truncate --size=1M disk
    truncate --size=40M esp
    mkfs.vfat esp > /dev/null
    mmd -i esp ::/EFI ::/EFI/BOOT
    echo old | mcopy -i esp - ::/EFI/BOOT/kernel
    mkfs.ext4 -q -d root system 40M
    cat esp system >> disk
    truncate --size=82M disk
    printf 'label: gpt\n,40M,U\n,40M,L\n' | sfdisk --quiet disk

    look() {
      puredarwin-predeploy disk
      debugfs -R "ls -l /usr/local/libexec/losos" 'disk?offset=42991616' 2> /dev/null
      debugfs -R "ls -l /Library/LaunchDaemons" 'disk?offset=42991616' 2> /dev/null
      mtype -i disk@@1048576 ::/EFI/BOOT/kernel
    }
    look | tee once
    grep -E '100755 .* 0 +0 .* darwin-app-server' once
    grep -E '100755 .* 0 +0 .* waypipe' once
    grep -E '100644 .* 0 +0 .* org.losos.apps.plist' once
    grep '<data>b2xk</data>' once
    printf '%s\n' First.kext Second.kext LososVsock.kext | diff - <(grep -v codeless parts | head -n 3)
    look > twice
    [ "$(wc -l < once)" = "$(wc -l < twice)" ]
    e2fsck -f -n 'disk?offset=42991616'
    touch $out
  ''
