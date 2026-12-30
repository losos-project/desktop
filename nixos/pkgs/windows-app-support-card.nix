# `windows-app-support-card`: gives Windows' container what its apps need to
# draw with the PC's card (docs/windows-graphics.md): a QEMU that shares
# Windows' memory (windows-card/qemu.nix), and the folder with the port that
# losos-windows-card here listens to. Whether they draw with it is asked anew
# for each app, so the container is the same either way, and never has the
# card itself.
#
# Podman cannot change the mounts of a container that is made, so a stopped
# one is made again from its compose file, as container-close.nix does and
# with the same care.
{
  writeShellApplication,
  coreutils,
  jq,
  podman-compose,
  systemd,
  util-linux,
  windows-card-qemu,
}:

writeShellApplication {
  name = "windows-app-support-card";
  # Podman is the caller's, from its PATH.
  runtimeInputs = [
    coreutils
    jq
    podman-compose
    systemd
    util-linux
  ];
  text = ''
    state=''${XDG_STATE_HOME:-$HOME/.local/state}/windows-app-support
    compose=$state/compose.yml

    [ -s "$compose" ] || exit 0
    # Two apps may be opened at once.
    exec 9> "$compose.lock"
    flock 9

    mkdir -p "$state/card"
    # A copy, as the container outlives this image's store. It is put in place
    # whole, for the next start: one that runs keeps the file it has.
    if ! cmp --silent ${windows-card-qemu} "$state/qemu"; then
      install -m 0755 ${windows-card-qemu} "$state/qemu.new"
      mv -f "$state/qemu.new" "$state/qemu"
    fi
    # The program at the port's other end, which a sign-in starts from then on.
    systemctl --user start --no-block losos-windows-card.service || true

    if ! jq -e 'any(.services.windows.volumes[]; endswith(":/card"))' "$compose" > /dev/null; then
      (umask 077 && jq --arg state "$state" '.services.windows.volumes += [
        $state + "/card:/card",
        $state + "/qemu:/usr/local/bin/qemu-system-x86_64:ro"
      ]' "$compose" > "$compose.new")
      mv -f "$compose.new" "$compose"
    fi

    has=$(podman inspect --format '{{.State.Status}} {{json .Mounts}}' -- Windows 2> /dev/null) || exit 0
    case $has in
      *'"/card"'*) exit 0 ;;
      exited* | stopped* | created*) ;;
      *) exit 0 ;;
    esac
    # A Windows without this mark has its disk deleted by any start
    # (windows-app-support-keep.nix), and without its image the container
    # could not be made again before the next download.
    storage=$(jq -r '.services.windows.volumes[] | select(endswith(":/storage")) | rtrimstr(":/storage")' "$compose")
    [ -e "$storage/windows.boot" ] || exit 0
    podman image exists "$(jq -r '.services.windows.image' "$compose")" || exit 0

    podman container rm -- Windows > /dev/null
    podman-compose --in-pod=false --file "$compose" up --no-start
  '';
}
