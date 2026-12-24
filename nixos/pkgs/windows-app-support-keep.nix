# `windows-app-support-keep [if-answered]`: has dockur keep the Windows that
# is installed (windows-app-support.nix).
#
# dockur takes Windows for installed only once it has written
# `windows.boot`, which it does when its container stops in an orderly way.
# A container started without that file deletes Windows' disk and installs
# Windows again. So a power cut before the first orderly stop would cost the
# person their Windows. The setup and the launcher write the file as soon as
# Windows' server answers, which it does only in a Windows that is installed.
#
# With `if-answered`, it does so only for a Windows that has answered
# before: its apps' entries are newer than `windows.base`, dockur's note of
# the ISO it installs from. That covers a Windows set up before this
# program was there, which has to be kept before its container starts. One
# that dockur had installed a second time by then looks half-installed, as
# app-windows leaves entries that did not change as they were.
{
  writeShellApplication,
  coreutils,
  findutils,
}:

writeShellApplication {
  name = "windows-app-support-keep";
  runtimeInputs = [
    coreutils
    findutils
  ];
  text = ''
    data=''${XDG_DATA_HOME:-$HOME/.local/share}
    storage=$data/windows-app-support

    if [ "''${1:-}" = if-answered ]; then
      ! [ -e "$storage/windows.boot" ] || exit 0
      newer=$(find "$data/applications" -maxdepth 1 -name 'windows.*.desktop' \
        -newer "$storage/windows.base" -print -quit 2> /dev/null) || true
      [ -n "$newer" ] || exit 0
    fi

    # On the disk itself before anything is removed.
    if ! [ -e "$storage/windows.boot" ] &&
      ! { touch "$storage/windows.boot" && sync "$storage/windows.boot" "$storage"; }; then
      echo "windows-app-support: Windows cannot be marked as installed in $storage" >&2
      exit 1
    fi

    # The installation media, about 8 GB, which dockur removes only as it
    # writes the file itself. QEMU may have them open and keeps them until
    # it ends; Windows starts without them from then on. An ISO of the
    # person's own has another name in windows.base and stays.
    iso=$(cat "$storage/windows.base" 2> /dev/null) || true
    case $iso in
      */*) ;;
      *.iso) rm -f -- "$storage/$iso" || true ;;
    esac
    rm -f -- "$storage/setup.img" || true
  '';
}
