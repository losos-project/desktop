# A Flatpak repository of one tiny app, built offline for the VM tests:
# org.losos.Probe, on a runtime that is a static BusyBox, says what it is
# run in, and sandbox-probe what it is let do. It asks for the home folder and
# for Flatpak's way out of the sandbox, which an app here does not get.
{
  runCommand,
  flatpak,
  ostree,
  pkgsStatic,
  writeScript,
}:

let
  probe = writeScript "probe" ''
    #!/bin/sh
    echo "kernel=$(cat /proc/sys/kernel/osrelease)"
    echo "uid=$(id -u)"
    echo "app=$(grep -c '^name=org.losos.Probe$' /.flatpak-info)"
    echo "earlier-runs=$(cat /var/data/runs 2>/dev/null | wc -l)"
    echo "interfaces=$(ls /sys/class/net | tr '\n' ' ')"
    echo run >> /var/data/runs
    [ -z "$1" ] || echo "file=$(cat "$1")"
  '';
in
runCommand "losos-flatpak-probe"
  {
    nativeBuildInputs = [
      flatpak
      ostree
      pkgsStatic.stdenv.cc
    ];
  }
  ''
    export HOME=$TMPDIR
    runtime=org.losos.MiniPlatform/$(flatpak --default-arch)/1
    mkdir -p runtime/{files,usr/bin,usr/etc} app/files/{bin,share/applications}
    cp -L ${pkgsStatic.busybox}/bin/busybox runtime/usr/bin/
    for tool in sh cat grep id ls sleep stty test tr wc; do ln -s busybox runtime/usr/bin/$tool; done
    printf '[Runtime]\nname=org.losos.MiniPlatform\nruntime=%s\nsdk=%s\n' $runtime $runtime > runtime/metadata
    ostree init --mode=archive --repo=$out
    flatpak build-export --runtime $out runtime 1

    printf '[Application]\nname=org.losos.Probe\nruntime=%s\nsdk=%s\ncommand=probe\n' $runtime $runtime > app/metadata
    printf '[Desktop Entry]\nType=Application\nName=Probe\nExec=probe %%F\n' > app/files/share/applications/org.losos.Probe.desktop
    install -m 755 ${probe} app/files/bin/probe
    $CC -static -O2 -o app/files/bin/portal-version ${./flatpak-portal-version.c}
    $CC -static -O2 -o app/files/bin/nearby ${./flatpak-nearby.c}
    $CC -static -O2 -o app/files/bin/sandbox-probe ${./flatpak-sandbox-probe.c}
    flatpak build-finish app --filesystem=home --socket=session-bus --talk-name=org.freedesktop.Flatpak
    flatpak build-export $out app stable
  ''
