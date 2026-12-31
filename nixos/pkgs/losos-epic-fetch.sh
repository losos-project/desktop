# losos-epic-fetch DIR: the Epic Games Launcher, unpacked into DIR/app
# (docs/games-machine.md). Epic's licence lets nobody pass the launcher on,
# so the image does not carry it: the first run downloads Epic's own
# AppImage, and each later one fetches it again only when Epic's download
# link points at another build. Without the network, the copy in DIR
# stays. The games machine's `losos-epic` runs this in the person's data
# before it starts the launcher.

url=https://launcher-public-service-prod06.ol.epicgames.com/launcher/api/installer/download/EpicGamesLauncher-x86_64.AppImage
dir=${1:?usage: losos-epic-fetch DIR}
mkdir -p "$dir"
cd "$dir"

# The link redirects to a path that names the build, such as
# .../Builds/EGLv2/0.134.0+gbf12404/Linux/..., so the address it ends at
# says whether the copy here is the build Epic now offers. Asking costs a
# request, and the 170 MB come down only when the build changed.
latest=$(curl --fail --silent --head --location --proto '=https' --tlsv1.2 \
  --output /dev/null --write-out '%{url_effective}' "$url") || latest=
have=$(cat build 2>/dev/null || true)
if [ -z "$latest" ]; then
  echo "losos-epic-fetch: cannot reach Epic's download; keeping the copy here, if there is one" >&2
elif [ "$latest" != "$have" ] || [ ! -f EpicGamesLauncher.AppImage ]; then
  if curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
    --output EpicGamesLauncher.AppImage.part "$latest"; then
    mv EpicGamesLauncher.AppImage.part EpicGamesLauncher.AppImage
    printf '%s\n' "$latest" >build
  else
    echo "losos-epic-fetch: cannot download the Epic Games Launcher; keeping the copy here, if there is one" >&2
  fi
fi
rm -f EpicGamesLauncher.AppImage.part

# Unpacked again when the download is newer than the copy. The new copy
# takes the old one's place in one rename, so a launcher that is loading
# the old one at that moment never finds half of either.
if [ ! -x app/AppRun ] || [ EpicGamesLauncher.AppImage -nt app ]; then
  if [ ! -f EpicGamesLauncher.AppImage ]; then
    echo "losos-epic-fetch: there is no Epic Games Launcher here yet, and it cannot be downloaded" >&2
    exit 1
  fi
  work=$(mktemp -d "$dir/unpack.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  # An AppImage is a small ELF program with a squashfs after it, which
  # starts where the ELF's section headers end. Unpacking it here runs
  # nothing from the download; its own runner would need FUSE as well.
  # The header has where they start at byte 40, their size and their number
  # at 58.
  start=$(od -An -v -t u8 -j 40 -N 8 EpicGamesLauncher.AppImage)
  read -r size count <<<"$(od -An -v -t u2 -j 58 -N 4 EpicGamesLauncher.AppImage)"
  offset=$((start + size * count))
  unsquashfs -quiet -no-progress -offset "$offset" -dest "$work/app" EpicGamesLauncher.AppImage >/dev/null
  touch "$work/app"
  # A file system without renameat2's exchange has a moment with neither.
  if [ ! -e app ]; then
    mv "$work/app" app
  elif ! mv -T --exchange "$work/app" app 2>/dev/null; then
    rm -rf app
    mv "$work/app" app
  fi
  rm -rf "$work"
  trap - EXIT
fi
