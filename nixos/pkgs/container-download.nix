# What a guest's container runs in place of its `aria2c` and `wget`, which
# dockur downloads Windows and macOS with. The setups mount it under those
# names in /usr/local/bin, first in the container's PATH
# (windows-app-support.nix, macos-app-support.nix).
#
# Both programs give up on a network that is gone for a few seconds. dockur
# then throws away what had arrived, goes through mirrors of Windows that
# are not Microsoft's, and ends with the container. Here a download that
# fails while nothing can be reached is run again until it is through;
# aria2c goes on where it was, from a file it keeps beside the download. One
# that fails with the network there is run a few times, then left to dockur.
#
# `registry` is where the container's own image came from: with that and the
# download's host both out of reach, it is the network and not the host.
{
  lib,
  writeTextFile,
  shellcheck-minimal,
  registry ? "ghcr.io",
}:

writeTextFile {
  name = "losos-container-download";
  executable = true;
  # The container's bash: nothing of this system is inside it.
  text = ''
    #!/bin/bash
    set -u
    program=/usr/bin/''${0##*/}
    tries=3
    child=

    # The download's address is the last argument.
    host=''${*: -1}
    host=''${host#*://}
    host=''${host%%[/:]*}
    # A minute, as in container-pull.nix: the name alone can take 20 seconds.
    # The host is an argument, never part of the shell's text: a mirror's or a
    # catalogue's address may hold anything.
    reachable() {
      # shellcheck disable=SC2016 # the inner shell reads it
      timeout 60 bash -c ': < "/dev/tcp/$1/443"' _ "$1" 2> /dev/null
    }

    # dockur stops a download by a signal to this process. 7 is what aria2c
    # says when it was stopped.
    stop() {
      [ -z "$child" ] || kill -TERM "$child" 2> /dev/null
      wait
      exit 7
    }
    trap stop INT TERM
    run() {
      "$@" &
      child=$!
      wait "$child"
    }

    while true; do
      run "$program" "$@"
      code=$?
      case $code in 0 | 7) exit "$code" ;; esac
      if run reachable "$host" || run reachable ${registry}; then
        tries=$((tries - 1))
        [ "$tries" -gt 0 ] || exit "$code"
      fi
      run sleep 10
    done
  '';
  checkPhase = ''
    ${lib.getExe shellcheck-minimal} "$target"
  '';
}
