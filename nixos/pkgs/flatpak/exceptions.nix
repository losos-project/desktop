# The exceptions for single apps, checked (nixos/flatpak-exceptions). A
# coding agent may propose one (docs/app-trial.md), so what a file can say is
# a short list, and all else fails the build.
{
  pkgs,
  source ? ../../flatpak-exceptions,
}:

pkgs.runCommand "losos-flatpak-exceptions" { } ''
  fail() {
    echo "$1" >&2
    exit 1
  }
  name='[A-Za-z_][A-Za-z0-9_-]*(\.[A-Za-z0-9_-]+)+'
  mkdir -p $out/flathub
  cd ${source}
  find . -mindepth 1 -maxdepth 1 ! -name README.md ! -name flathub | grep . &&
    fail "only Flathub's apps can have exceptions"
  [ -d flathub ] || exit 0
  cd flathub
  for app in $(find . -mindepth 1 -printf '%P\n'); do
    [[ -f $app && ! -L $app && $app =~ ^[A-Za-z_][A-Za-z0-9_-]*(\.[A-Za-z0-9_-]+){2,}$ ]] ||
      fail "$app is not an app's ID"
    section=
    while IFS= read -r line || [ -n "$line" ]; do
      case $line in
        "" | "#"*) continue ;;
        "[Context]" | "[Session Bus Policy]" | "[Environment]") section=$line && continue ;;
      esac
      case $section in
        "[Context]")
          case $line in "unset-environment=LD_PRELOAD;" | "features=jit;") continue ;; esac
          ;;
        "[Environment]") [[ $line =~ ^[A-Z][A-Z0-9_]*=[[:print:]]*$ && $line != LD_* ]] && continue ;;
        "[Session Bus Policy]")
          case $line in
            org.freedesktop.Flatpak* | org.freedesktop.systemd1* | org.freedesktop.secrets* | \
              org.freedesktop.impl.* | org.freedesktop.DBus* | org.freedesktop.portal.*) ;;
            *) [[ $line =~ ^$name=talk$ ]] && continue ;;
          esac
          ;;
      esac
      fail "$app: no exception can say \"$line\" (nixos/flatpak-exceptions/README.md)"
    done < "$app"
    cp "$app" $out/flathub/
  done
''
