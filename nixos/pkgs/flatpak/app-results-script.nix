# losos-flatpak-app-results PLATFORM FILE REPO: what came of opening PLATFORM's
# apps in CI (docs/app-trial.md) as the runtime org.losos.AppResults//PLATFORM
# in the ostree repository REPO. The Store reads apps.json from it.
#
# The jobs before this one ran strangers' programs, and what this makes gets
# LosOS's signature. So FILE is only read, and has to be exactly what
# a trial writes: IDs, versions, and one of a few reasons.
{ pkgs }:

pkgs.writeShellApplication {
  name = "losos-flatpak-app-results";
  runtimeInputs = with pkgs; [
    flatpak
    jq
    coreutils
  ];
  text = ''
    platform=''${1:?linux or android} file=''${2:?apps.json} repo=''${3:?repository}
    id=org.losos.AppResults
    if [ "$(stat -c %s "$file")" -gt 2000000 ]; then
      echo "$file is larger than 2 MB" >&2
      exit 1
    fi
    # An Android app's ID starts with the store that it is from.
    case $platform in
      linux) source= ;;
      android) source='(fdroid|izzy|play|appgallery)/' ;;
      *)
        echo "$platform is no platform with a trial" >&2
        exit 1
        ;;
    esac
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    export HOME="$work" XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache"

    mkdir -p "$work/runtime/usr" "$work/runtime/files"
    if ! jq -ceSs --arg platform "$platform" --arg source "$source" '
      def result:
        type == "object" and (keys - ["version", "why", "works"] == [])
        and (.version | type == "string" and test("\\A[^\\p{C}]{1,100}\\z"))
        and (.works | type == "boolean")
        and (if .works then has("why") | not
          else .why | IN("shows an empty window", "shows no window", "closes by itself")
            or ($platform == "android" and . == "doesn\u0027t install") end);
      if length != 1 then empty else .[0] end
      | if type == "object" and keys == ["apps", "platform"]
          and .platform == $platform
          and (.apps | type == "object" and length > 0)
          and all(.apps | keys[]; test("\\A" + $source + "[A-Za-z0-9_.-]{1,255}\\z"))
          and all(.apps[]; result)
        then . else empty end' "$file" > "$work/runtime/usr/apps.json"; then
      echo "$file is not what a trial of $platform's apps writes" >&2
      exit 1
    fi
    cat > "$work/runtime/metadata" <<END
    [Runtime]
    name=$id
    runtime=$id/x86_64/$platform
    sdk=$id/x86_64/$platform
    END
    flatpak build-export --runtime --arch=x86_64 "$repo" "$work/runtime" "$platform"
  '';
}
