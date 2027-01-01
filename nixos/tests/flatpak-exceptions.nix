# The check of exceptions for single apps (pkgs/flatpak/exceptions.nix): what
# the README names passes, and what opens the sandbox does not build.
{ pkgs }:

let
  inherit (pkgs) lib;
  check =
    name: text:
    import ../pkgs/flatpak/exceptions.nix {
      inherit pkgs;
      source = pkgs.writeTextDir "flathub/${name}" text;
    };
  bad = lib.mapAttrsToList (name: text: check name text) {
    "global" = "";
    "org.example.Home" = "[Context]\nfilesystems=home;\n";
    "org.example.Host" = "[Context]\nfilesystems=host;\n";
    "org.example.Bus" = "[Context]\nsockets=session-bus;\n";
    "org.example.System" = "[Context]\nsockets=system-bus;\n";
    "org.example.Calls" = "[Context]\nfeatures=devel;\n";
    "org.example.Both" = "[Context]\nfeatures=jit;devel;\n";
    "org.example.Unset" = "[Context]\nunset-environment=PATH;\n";
    "org.example.Spawn" = "[Session Bus Policy]\norg.freedesktop.Flatpak=talk\n";
    "org.example.Units" = "[Session Bus Policy]\norg.freedesktop.systemd1=talk\n";
    "org.example.Secrets" = "[Session Bus Policy]\norg.freedesktop.secrets=talk\n";
    "org.example.All" = "[Session Bus Policy]\norg.*=talk\n";
    "org.example.Own" = "[Session Bus Policy]\norg.example.Service=own\n";
    "org.example.Preload" = "[Environment]\nLD_PRELOAD=/app/lib/a.so\n";
    "org.example.Bare" = "filesystems=home;";
  };
  good = check "org.example.Paint" ''
    # Why.
    [Context]
    unset-environment=LD_PRELOAD;
    features=jit;

    [Session Bus Policy]
    org.example.Service=talk
    [Environment]
    PAINT_MODE=a b'';
in
pkgs.runCommand "losos-desktop-flatpak-exceptions"
  { failed = map pkgs.testers.testBuildFailure bad; }
  ''
    grep -q talk ${good}/flathub/org.example.Paint
    for one in $failed; do
      grep -E "no exception can say|not an app's ID" $one/testBuildFailure.log
    done
    touch $out
  ''
