# `macos-app-support-card`: gives macOS this PC's graphics card or takes it
# away, as the person wants (losos-draws-with-card). With `wanted`, only says
# which: Y or N, as dockur's GPU takes it.
#
# Podman cannot change the devices of a container that is made, so a stopped
# one is made again from its compose file, as container-close.nix does. macOS
# is in its storage folder and is not touched. One that runs is left as it is
# until it is next stopped.
{
  lib,
  writeShellApplication,
  coreutils,
  jq,
  losos-draws-with-card,
  podman-compose,
  util-linux,
  # Whether dockur's image has Reims vGPU, as its releases after 3.12 will.
  # 3.12 takes GPU=Y on a PC with an Intel or AMD card, then hands QEMU a
  # device it does not have, and macOS never starts.
  reims ? false,
}:

writeShellApplication {
  name = "macos-app-support-card";
  # Podman is the caller's, from its PATH.
  runtimeInputs = [
    coreutils
    jq
    losos-draws-with-card
    podman-compose
    util-linux
  ];
  text = ''
    compose=''${XDG_STATE_HOME:-$HOME/.local/state}/macos-app-support/compose.yml

    # Reims vGPU where this PC has a render node for it: Metal inside macOS
    # drawn by this GPU through Vulkan. Without one, QEMU's VMware adapter,
    # drawn in software.
    gpu=N
    if ${lib.boolToString reims} && losos-draws-with-card org.derisk.macos; then gpu=Y; fi
    if [ "''${1:-}" = wanted ]; then
      echo "$gpu"
      exit
    fi

    [ -s "$compose" ] || exit 0
    # Two apps may be opened at once.
    exec 9> "$compose.lock"
    flock 9
    [ "$(jq -r '.services[].environment.GPU' "$compose")" != "$gpu" ] || exit 0
    state=$(podman inspect --format '{{.State.Status}}' -- macOS 2> /dev/null) || exit 0
    case $state in
      exited | stopped | created) ;;
      *) exit 0 ;;
    esac
    # Without its image it could not be made again before the next download.
    podman image exists "$(jq -r '.services[].image' "$compose")" || exit 0

    (umask 077 && jq --arg gpu "$gpu" '.services[] |= (.environment.GPU = $gpu
      | .devices -= ["/dev/dri"]
      | if $gpu == "Y" then .devices += ["/dev/dri"] else . end)' "$compose" > "$compose.new")
    podman container rm -- macOS > /dev/null
    mv -f "$compose.new" "$compose"
    podman-compose --in-pod=false --file "$compose" up --no-start
  '';
}
