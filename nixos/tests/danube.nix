# The two scripts around Danube's Flatpak (modules/danube-flatpak.nix): what
# the command `danube` tells Flatpak, and what becomes of the machine that the
# browser was in. Flatpak and the keeper of the machines write down what they
# are told.
{ pkgs, losos-docs }:

let
  flatpak = pkgs.writeShellScriptBin "flatpak" ''
    if [ "$1" = list ]; then
      [ ! -e installed ] || echo org.losos.Danube
    else
      printf '%s\n' "$*" > told
    fi
  '';
  busctl = pkgs.writeShellScriptBin "busctl" ''
    printf '%s\n' "''${@: -1}" > defined
  '';
  notify-send = pkgs.writeShellScriptBin "notify-send" "touch notified";
in
pkgs.runCommand "danube-flatpak"
  {
    nativeBuildInputs = [
      busctl
      flatpak
      notify-send
    ];
  }
  ''
    danube() { bash -euo pipefail ${../modules/danube.sh} "$@"; }
    tells() {
      local expected="run --file-forwarding $1"
      shift
      danube "$@"
      [ "$(cat told)" = "$expected" ] || { echo "$*: $(cat told), not $expected" >&2; exit 1; }
    }

    ! danube https://example.org/ 2> said
    grep -q "not installed yet" said
    [ -e notified ] && [ ! -e told ]
    touch installed

    tells "org.losos.Danube"
    tells "org.losos.Danube https://example.org/?a=%20b" "https://example.org/?a=%20b"
    tells "org.losos.Danube @@u file:///a%20b/page.html @@" file:///a%20b/page.html
    tells "--filesystem=/a b:ro org.losos.Danube --background file:///a%20b/page.html --size 8x8" \
      --background file:///a%20b/page.html --size 8x8
    mkdir extension
    tells "--filesystem=$PWD/extension:ro org.losos.Danube install-extension $PWD/extension" \
      install-extension extension

    old() { bash -euo pipefail ${../modules/danube-old-machine.sh} machine.xml; }
    disk="<disk type='file' device='disk'><source file='/disk'/><target dev='vda'/></disk>"
    disc="<disk type='file' device='cdrom'><driver name='qemu' type='raw'/>"
    disc+="<source file='/nix/store/x-losos-danube-cd.iso'/><target dev='sdb' bus='sata'/><readonly/></disk>"
    mark="<service xmlns='https://losos-project.github.io/xmlns/pm-machine/1'>true</service>"
    echo "<domain><metadata>$mark</metadata><devices>$disk$disc</devices></domain>" > machine.xml
    old
    [ "$(cat defined)" = "<domain><metadata></metadata><devices>$disk</devices></domain>" ]
    mv defined machine.xml
    old
    [ ! -e defined ]

    # The page that the handbook's entry opens (handbook.nix).
    [ -s ${losos-docs}/share/doc/losos/sections/index.html ]
    touch $out
  ''
