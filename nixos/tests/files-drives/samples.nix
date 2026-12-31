# What files-drives.nix has on its disk and in alice's home: a table of
# partitions, a BitLocker volume that a Windows made (cryptsetup is tested with
# it, so it is in its sources) and the image of a disc.
{
  runCommand,
  cdrkit,
  cryptsetup,
}:

runCommand "files-drives-samples" { nativeBuildInputs = [ cdrkit ]; } ''
  mkdir $out
  cat > $out/partitions <<'EOF'
  label: gpt
  size=100M, type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7
  size=100M, type=linux
  size=100M, type=linux
  size=100M, type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7
  EOF

  tar -xf ${cryptsetup.src} --wildcards --strip-components=2 '*/tests/bitlk-images.tar.xz'
  tar -xf bitlk-images.tar.xz --wildcards --strip-components=1 '*/bitlk-togo-aes-xts-128.img'
  mv bitlk-togo-aes-xts-128.img $out/bitlocker

  mkdir disc
  echo "from the trip" > disc/photo
  genisoimage -quiet -R -V TRIP -o $out/trip.iso disc
''
