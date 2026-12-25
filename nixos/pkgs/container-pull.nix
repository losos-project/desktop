# `losos-container-pull IMAGE STATE`: the container image an app support runs
# in, downloaded before its container is made (windows-app-support.nix,
# macos-app-support.nix).
#
# `podman-compose up` pulls a missing image as well, but gives up on the
# first name that does not resolve, so a network that is gone for a few
# seconds ended the whole setup. Here a download that fails while the
# registry cannot be reached waits for it and goes on; layers that had
# arrived are kept. One that fails with the registry there has another
# cause, a full disk say, and is tried a few times only.
#
# What the person should know is left for the setup and the app to show:
# STATE/pull holds the layers while they download, and STATE/problem one
# sentence once this has given up.
{
  writeShellApplication,
  coreutils,
}:

writeShellApplication {
  name = "losos-container-pull";
  # Podman is the caller's, from its PATH.
  runtimeInputs = [ coreutils ];
  text = ''
    image=$1
    state=$2
    # How many failures with the registry there end this, and how many
    # seconds of it being gone.
    tries=5
    patience=1800

    if podman image exists "$image"; then
      exit 0
    fi

    registry=''${image%%/*}
    case $registry in
      *:*) host=''${registry%:*} port=''${registry##*:} ;;
      *) host=$registry port=443 ;;
    esac
    # A minute, as the name alone can take 20 seconds: that long is a
    # resolver waited for which gives IPv4 addresses and never answers for
    # IPv6 ones. Podman gets through there, so this has to as well.
    reachable() {
      # shellcheck disable=SC2016 # the inner shell reads them
      timeout 60 bash -c ': < "/dev/tcp/$1/$2"' _ "$host" "$port" 2> /dev/null
    }
    give_up() {
      echo "$1" | tee "$state/problem" >&2
      exit 1
    }

    rm -rf "$state/pull"
    mkdir -p "$state/pull"
    trap 'rm -rf "$state/pull"' EXIT
    until TMPDIR=$state/pull podman pull "$image"; do
      if reachable; then
        tries=$((tries - 1))
        [ "$tries" -gt 0 ] || give_up "The download from $host failed."
        sleep 10
        continue
      fi
      echo "$host cannot be reached; waiting for it" >&2
      gone=$SECONDS
      until reachable; do
        [ $((SECONDS - gone)) -lt "$patience" ] || give_up "There is no internet connection."
        sleep 10
      done
    done
  '';
}
