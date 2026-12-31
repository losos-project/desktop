# The android-app-support command: its parts, each in a file of its own here,
# joined with android-app-support.sh last, which runs what it was asked for, and
# with what ../android-app-support.nix pins filled in.
{
  lib,
  emulator,
  image,
  device,
  window,
  emulatorEnv,
  appsDex,
  serve-files,
}:

builtins.replaceStrings
  [
    "@emulatorUrl@"
    "@emulatorSha256@"
    "@emulatorSize@"
    "@emulatorBuild@"
    "@imageUrl@"
    "@imageSha256@"
    "@imageSize@"
    "@imageName@"
    "@imageTarget@"
    "@imageTagDisplay@"
    "@imageRevision@"
    "@imageDir@"
    "@earlierImageDir@"
    "@playStore@"
    "@deviceId@"
    "@deviceName@"
    "@lcdWidth@"
    "@lcdHeight@"
    "@lcdDensity@"
    "@windowWidth@"
    "@windowHeight@"
    "@windowDensity@"
    "@emulatorEnv@"
    "@appsDex@"
    "@serveFiles@"
  ]
  [
    emulator.url
    emulator.sha256
    (toString emulator.size)
    emulator.build
    image.url
    image.sha256
    (toString image.size)
    image.name
    image.target
    image.tagDisplay
    image.revision
    "${image.target}/${image.tag}/x86_64"
    "${image.target}/${image.earlierTag}/x86_64"
    "true"
    device.id
    device.name
    (toString device.width)
    (toString device.height)
    (toString device.density)
    (toString window.width)
    (toString window.height)
    (toString window.density)
    (lib.getExe emulatorEnv)
    "${appsDex}"
    (lib.getExe serve-files)
  ]
  (
    builtins.readFile ./connection.sh
    + builtins.readFile ./slim.sh
    + builtins.readFile ./setup.sh
    + builtins.readFile ./pixel.sh
    + builtins.readFile ./apps.sh
    + builtins.readFile ./windows.sh
    + builtins.readFile ./links.sh
    + builtins.readFile ./device.sh
    + builtins.readFile ./files.sh
    + builtins.readFile ./android-app-support.sh
  )
