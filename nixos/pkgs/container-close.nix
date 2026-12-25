# `losos-container-close COMMAND NAME`: takes the published port off the
# screen of a guest that was set up while there was one
# (windows-app-support.nix, macos-app-support.nix). On 127.0.0.1 every
# account of this PC reached that port, and it asked for no password.
#
# Podman cannot change the ports of a container that is made, so a stopped
# one is made again from the compose file it came from, less that port. The
# guest is in its storage folder and is not touched. dockur boots the disk
# there with the same answers as before, which the file holds. The one case
# where it would not is a Windows without `windows.boot`, whose disk any start
# deletes (windows-app-support-keep.nix); that container is left as it is, and
# so is one that runs, until it is next stopped.
{
  writeShellApplication,
  coreutils,
  jq,
  podman-compose,
  util-linux,
}:

writeShellApplication {
  name = "losos-container-close";
  # Podman is the caller's, from its PATH.
  runtimeInputs = [
    coreutils
    jq
    podman-compose
    util-linux
  ];
  text = ''
    compose=''${XDG_STATE_HOME:-$HOME/.local/state}/$1/compose.yml
    name=$2

    [ -s "$compose" ] || exit 0
    # Two apps may be opened at once.
    exec 9> "$compose.lock"
    flock 9

    if jq -e 'any(.services[].ports[]; endswith(":8006"))' "$compose" > /dev/null; then
      (umask 077 && jq '.services[].ports |= map(select(endswith(":8006") | not))' \
        "$compose" > "$compose.new")
      mv -f "$compose.new" "$compose"
    fi

    has=$(podman inspect --format '{{.State.Status}} {{json .HostConfig.PortBindings}}' \
      -- "$name" 2> /dev/null) || exit 0
    case $has in
      exited*'"8006/tcp"'* | stopped*'"8006/tcp"'* | created*'"8006/tcp"'*) ;;
      *) exit 0 ;;
    esac
    storage=$(jq -r '.services[].volumes[] | select(endswith(":/storage")) | rtrimstr(":/storage")' "$compose")
    [ "$name" != Windows ] || [ -e "$storage/windows.boot" ] || exit 0
    # Without its image it could not be made again before the next download.
    podman image exists "$(jq -r '.services[].image' "$compose")" || exit 0

    podman container rm -- "$name" > /dev/null
    podman-compose --in-pod=false --file "$compose" up --no-start
  '';
}
