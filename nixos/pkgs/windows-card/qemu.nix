# What Windows' container runs as `qemu-system-x86_64`: the container's own,
# with what Windows' apps need to draw with the PC's card
# (docs/windows-graphics.md): Windows' memory in a file that the PC can find,
# and a serial port for windows-card-server. The setup mounts it in
# /usr/local/bin, first in the container's PATH (windows-app-support.nix).
#
# It is not dockur's ARGUMENTS, as the file must be as large as what dockur
# gives `-m`, and dockur gives less than RAM_SIZE on a PC that has less free.
#
# The port says nothing while nobody on the PC listens, so Windows starts the
# same on a PC without a card that can draw.
{
  lib,
  writeTextFile,
  shellcheck-minimal,
}:

writeTextFile {
  name = "windows-card-qemu";
  executable = true;
  # The container's bash: nothing of this system is inside it.
  text = ''
    #!/bin/bash
    set -u
    qemu=/usr/bin/qemu-system-x86_64
    socket=/card/port

    memory=
    before=
    for argument; do
      [ "$before" != -m ] || memory=$argument
      before=$argument
    done
    # dockur asks for the version first, and what it would give in a way that
    # is not known here is left to QEMU.
    if ! [[ $memory =~ ^[0-9]+[MG]$ ]] || ! [ -w "''${socket%/*}" ]; then
      exec "$qemu" "$@"
    fi

    # What a QEMU before this one left.
    rm -f "$socket"
    exec "$qemu" "$@" \
      -object "memory-backend-memfd,id=losos-memory,share=on,seal=on,size=$memory" \
      -machine memory-backend=losos-memory \
      -device virtio-serial-pci,id=losos-card \
      -chardev "socket,id=losos-card,path=$socket,server=on,wait=off" \
      -device virtserialport,bus=losos-card.0,chardev=losos-card,name=org.losos.card
  '';
  checkPhase = ''
    ${lib.getExe shellcheck-minimal} "$target"
  '';
}
