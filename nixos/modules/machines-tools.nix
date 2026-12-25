# The CDs of guest tools that a machine installed from its own CD is given
# beside it (machines.nix), where losos-machine looks for them.
{ lib, pkgs }:

let
  # A CD of `dir`'s files, which Windows and Linux both read: Joliet for
  # Windows' long names, Rock Ridge for Linux's modes, so setup.sh stays
  # executable.
  cd =
    name: volume: dir:
    pkgs.runCommand name { nativeBuildInputs = [ pkgs.buildPackages.xorriso ]; } ''
      xorriso -as mkisofs -quiet -J -joliet-long -R -V ${volume} -o $out ${dir}
    '';

  # The CD a Windows machine is made with (docs/hypervisor.md, "Windows"),
  # where losos-machine looks for it: virtio's disk and network drivers for Windows 10
  # and 11 and the answer file that has Setup load them, then the rest of
  # virtio's drivers and the QEMU guest agent at the first sign-in. Only
  # what that needs from virtio-win, not its drivers for every Windows since
  # XP, which would be most of a GiB in /usr.
  windowsTools =
    let
      drivers = [
        "viostor"
        "NetKVM"
      ];
      windows = [
        "w11"
        "w10"
      ];
      # Every letter Setup may give this CD, behind the Windows CD and
      # anything else it finds first.
      letters = lib.stringToCharacters "DEFGHIJK";
      paths = lib.concatMap (
        letter:
        lib.concatMap (driver: map (version: "${letter}:\\${driver}\\${version}\\amd64") windows) drivers
      ) letters;
      driverPaths = lib.concatStrings (
        lib.imap1 (key: path: ''
          <PathAndCredentials wcm:action="add" wcm:keyValue="${toString key}">
            <Path>${path}</Path>
          </PathAndCredentials>
        '') paths
      );
      answers = pkgs.replaceVars ../guest-tools/windows/autounattend.xml { inherit driverPaths; };
      tree = pkgs.runCommand "losos-windows-tools-tree" { } ''
        mkdir -p $out/losos
        cp ${answers} $out/autounattend.xml
        cp ${pkgs.virtio-win}/virtio-win-guest-tools.exe ${pkgs.virtio-win}/virtio-win_license.txt $out/
        ${lib.concatMapStrings (
          driver:
          lib.concatMapStrings (version: ''
            mkdir -p $out/${driver}/${version}
            cp -r ${pkgs.virtio-win}/${driver}/${version}/amd64 $out/${driver}/${version}/
          '') windows
        ) drivers}
        # A batch file with Unix line ends can lose its labels and the
        # line after a `call`; cmd reads CRLF as written.
        sed 's/$/\r/' ${../guest-tools/windows/setup.cmd} > $out/losos/setup.cmd
      '';
    in
    cd "windows-tools.iso" "LOSOS_WINTOOLS" tree;

  # The CD another distribution's machine is made with (docs/hypervisor.md,
  # "Other distributions"): setup.sh, run once in the installed system, and
  # the losos-guest-run it installs, which reads the user setup.sh was given.
  linuxTools = cd "linux-tools.iso" "LOSOS_TOOLS" (
    pkgs.runCommand "losos-linux-tools-tree" { } ''
      mkdir $out
      install -m 0755 ${../guest-tools/linux/setup.sh} $out/setup.sh
      {
        echo '#!/bin/bash'
        echo 'set -euo pipefail'
        sed -e 's|^user=@user@$|user=$(cat /etc/losos-guest-user)|' \
          -e 's|^display=@display@$|display=losos-wayland|' \
          ${../guest/losos-guest-run.sh}
      } > $out/losos-guest-run
      chmod 0755 $out/losos-guest-run
    ''
  );
in
# Where losos-machine looks for each, under XDG_DATA_DIRS.
pkgs.runCommand "losos-machine-tools" { } (''
  mkdir -p $out/share/losos/machines
  ln -s ${linuxTools} $out/share/losos/machines/linux-tools.iso
  ln -s ${windowsTools} $out/share/losos/machines/windows-tools.iso
'')
