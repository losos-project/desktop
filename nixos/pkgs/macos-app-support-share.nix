# `macos-app-support-share SOURCE INSTALL TOKEN SHARED`: fills the folder that
# macOS mounts from here (macos-app-support.nix) with the app server's source,
# its installer and the token.
#
# macOS writes to that folder while it runs, and 9p lets it make symlinks
# there that are real ones here. So nothing on this side opens a path below
# it: the new files are written in a folder beside it, which macOS cannot
# see, and moved in by their names. A move puts them in place of whatever has
# that name, a link too, and removing a link leaves what it points to. The
# folder itself stays, as macOS' container has it mounted.
{
  writeShellApplication,
  coreutils,
}:

writeShellApplication {
  name = "macos-app-support-share";
  runtimeInputs = [ coreutils ];
  text = ''
    source=$1 install=$2 token=$3 shared=$4

    mkdir -p "$shared"
    new=$(mktemp --directory "$shared.XXXXXX")
    trap 'rm -rf "$new"' EXIT
    cp -r --no-preserve=mode "$source" "$new/app-windows"
    install -m 0755 "$install" "$new/install"
    install -m 0600 "$token" "$new/token"

    rm -rf "''${shared:?}"/*
    for name in app-windows install token; do
      mv --no-copy --force -T "$new/$name" "$shared/$name"
    done
  '';
}
