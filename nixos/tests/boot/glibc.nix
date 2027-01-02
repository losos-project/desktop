# The image has the fixed glibc in every place where nixpkgs' would be
# (glibc-fixes.nix), and the first program of the system runs on it.
{ nodes }:

let
  inherit (nodes.machine.system.build.glibcFixed) inPlace partition;
in
''
  with subtest("every glibc of the image has the fixes nixpkgs does not have yet"):
      import hashlib
      import pathlib
      places = pathlib.Path("${inPlace}")
      fixed = {
          f"/nix/store/{library.relative_to(places)}": hashlib.sha256(library.read_bytes()).hexdigest()
          for library in places.glob("*/lib/libc.so.6")
      }
      if ${if partition == { } then "False" else "True"}:
          found = machine.succeed("sha256sum /nix/store/*-glibc-[0-9]*/lib/libc.so.6")
          assert {place: digest for digest, place in map(str.split, found.splitlines())} == fixed, found
          running = machine.succeed("grep -o '/nix/store/.*/libc.so.6' /proc/1/maps | sort -u")
          assert running.strip() in fixed, running
''
