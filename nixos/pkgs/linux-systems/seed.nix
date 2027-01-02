# The CDs in Ubuntu's and Fedora's machines (docs/linux-apps.md#how-it-works).
#
# Each is what cloud-init reads the first time (cloud-config.yaml): it makes
# the person's user and a unit that runs `prepare` and `serve` from the CD.
# Those two are read again at every start, so a machine that was set up long
# ago does what the LosOS it runs on now has in them.
{
  lib,
  runCommand,
  writeText,
  writeTextDir,
  libisoburn,
  librsvg,
  waypipe,
  xwayland-satellite,
  programs,
}:

let
  systems = {
    ubuntu = "Ubuntu";
    fedora = "Fedora";
  };

  # The system's own programs come first, so that an app finds those.
  serve = writeText "serve" ''
    set -a
    [ ! -r /etc/locale.conf ] || . /etc/locale.conf
    [ ! -r /etc/default/locale ] || . /etc/default/locale
    PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/usr/games:/snap/bin:${
      lib.makeBinPath [
        librsvg
        waypipe
        xwayland-satellite
      ]
    }
    XDG_DATA_DIRS=/usr/local/share:/usr/share:/var/lib/flatpak/exports/share:/var/lib/snapd/desktop
    exec ${programs}/bin/linux-app-server
  '';

  # foot is the terminal that comes with Wayland alone. It is here under the
  # system's name, which its window has too where the shell gives it no other,
  # and its server and client, which nobody opens, are not.
  terminal =
    name:
    writeTextDir "foot.desktop" ''
      [Desktop Entry]
      Type=Application
      Name=${name} Terminal
      Exec=foot "--title=${name} Terminal"
      Icon=foot
    '';
  hidden = writeText "hidden.desktop" ''
    [Desktop Entry]
    Type=Application
    Name=foot
    Exec=foot
    NoDisplay=true
  '';

  seed =
    key: name:
    runCommand "${key}-seed.iso" { nativeBuildInputs = [ libisoburn ]; } ''
      mkdir -p cd/applications
      cp ${./cloud-config.yaml} cd/user-data
      printf 'instance-id: losos-1\nlocal-hostname: ${key}\n' > cd/meta-data
      cp ${./prepare.sh} cd/prepare
      cp ${serve} cd/serve
      cp ${terminal name}/foot.desktop cd/applications/
      for part in footclient foot-server; do
        cp ${hidden} cd/applications/$part.desktop
      done
      # cloud-init finds the CD by its name. The same files make the same CD.
      xorriso -as mkisofs -quiet -output $out -volid cidata -joliet -rational-rock \
        --set_all_file_dates 2026010100000000 --modification-date=2026010100000000 cd
    '';
in
runCommand "linux-systems-seeds" { } ''
  mkdir $out
  ${lib.concatStrings (
    lib.mapAttrsToList (key: name: ''
      ln -s ${seed key name} $out/${key}.iso
    '') systems
  )}
''
