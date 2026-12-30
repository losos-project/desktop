# `macos-app-support-card`: gives macOS this PC's graphics card or takes it
# away, as the person wants (losos-draws-with-card), and tells macOS how fast
# the processor's clock runs where QEMU does not by itself. With `wanted`,
# only says whether it gets the card, Y or N as dockur's GPU takes it, and
# with `clock`, only what goes into dockur's CPU_FLAGS.
#
# Podman cannot change the devices of a container that is made, so a stopped
# one is made again from its compose file, as container-close.nix does. macOS
# is in its storage folder and is not touched. One that runs is left as it is
# until it is next stopped.
{
  lib,
  writeShellApplication,
  coreutils,
  gawk,
  jq,
  losos-draws-with-card,
  podman-compose,
  util-linux,
  # Whether dockur's image has Reims vGPU, as its releases after 3.12 will.
  # 3.12 takes GPU=Y on a PC with an Intel or AMD card, then hands QEMU a
  # device it does not have, and macOS never starts.
  reims ? false,
  cpuinfo ? "/proc/cpuinfo",
}:

writeShellApplication {
  name = "macos-app-support-card";
  # Podman is the caller's, from its PATH.
  runtimeInputs = [
    coreutils
    gawk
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

    # macOS keeps time by the processor's clock (TSC) and reads its speed
    # from QEMU, which tells it only for a clock that is marked as steady
    # (invtsc) or whose speed it is given. A virtual machine that runs LosOS
    # seldom has the mark, and there Linux shows the clock's speed as the
    # processor's.
    clock=$(awk -F ':' '
      /^flags/ && / hypervisor( |$)/ && !/ nonstop_tsc( |$)/ { unmarked = 1 }
      /^cpu MHz/ && !hz { hz = sprintf("%.0f", $2 * 1000000) }
      END { if (unmarked && hz > 0) print "tsc-frequency=" hz }' ${cpuinfo})
    if [ "''${1:-}" = clock ]; then
      echo "$clock"
      exit
    fi

    [ -s "$compose" ] || exit 0
    # Two apps may be opened at once.
    exec 9> "$compose.lock"
    flock 9
    has=$(jq -r '.services[].environment | "\(.GPU) \(.CPU_FLAGS // "")"' "$compose")
    [ "$has" != "$gpu $clock" ] || exit 0
    state=$(podman inspect --format '{{.State.Status}}' -- macOS 2> /dev/null) || exit 0
    case $state in
      exited | stopped | created) ;;
      *) exit 0 ;;
    esac
    # Without its image it could not be made again before the next download.
    podman image exists "$(jq -r '.services[].image' "$compose")" || exit 0

    (umask 077 && jq --arg gpu "$gpu" --arg clock "$clock" '.services[] |= (.environment.GPU = $gpu
      | .environment.CPU_FLAGS = $clock
      | .devices -= ["/dev/dri"]
      | if $gpu == "Y" then .devices += ["/dev/dri"] else . end)' "$compose" > "$compose.new")
    podman container rm -- macOS > /dev/null
    mv -f "$compose.new" "$compose"
    podman-compose --in-pod=false --file "$compose" up --no-start
  '';
}
