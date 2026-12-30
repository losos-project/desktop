# The runtime that tells the Store which apps work (docs/app-trial.md): its
# file is where the Store looks once Flatpak has installed it, and
# losos-flatpak-app-results refuses everything but what app-trial writes.
{ pkgs }:

let
  good = {
    platform = "linux";
    apps = {
      "org.example.Paint" = {
        version = "2.0";
        works = true;
      };
      "org.example.Chess" = {
        version = "1";
        works = false;
        why = "closes by itself";
      };
    };
  };
  one = app: good // { apps."org.example.Paint" = app; };
  json = builtins.toJSON;
  bad = map json [
    (good // { apps = { }; })
    (good // { platform = "android"; })
    { inherit (good) apps; }
    (good // { more = 1; })
    (good // { apps."../Paint" = good.apps."org.example.Paint"; })
    (one {
      version = "2.0";
      works = false;
      why = "closes; open https://example.org";
    })
    (one {
      version = "2.0";
      works = false;
    })
    (one {
      version = "2\n0";
      works = true;
    })
    (one {
      version = 2;
      works = true;
    })
    (one {
      version = "2.0";
      works = "true";
    })
  ]
  ++ [
    (json good + json good)
    "no JSON"
    ""
  ];
in
pkgs.runCommand "losos-desktop-flatpak-app-results"
  {
    nativeBuildInputs = with pkgs; [
      (import ../pkgs/flatpak/app-results-script.nix { inherit pkgs; })
      jq
      ostree
    ];
    good = json good;
    bad = json bad;
    passAsFile = [
      "good"
      "bad"
    ];
  }
  ''
    losos-flatpak-app-results linux "$goodPath" repo
    ostree --repo=repo cat runtime/org.losos.AppResults/x86_64/linux /files/apps.json > apps.json
    jq -e --slurpfile good "$goodPath" '. == $good[0]' apps.json

    for i in $(seq 0 ${toString (builtins.length bad - 1)}); do
      jq -j ".[$i]" "$badPath" > bad.json
      if losos-flatpak-app-results linux bad.json refused; then
        echo "taken: $(cat bad.json)" >&2
        exit 1
      fi
    done
    [ ! -e refused ]
    touch $out
  ''
