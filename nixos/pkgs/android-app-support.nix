# Android app support: a person's own Pixel, a virtual one, and its apps
# as windows of their own on the desktop (docs/android-apps.md). The Pixel
# is Google's Android Emulator, a QEMU with KVM, running Android 17 with
# Google Play from Google's own system image, made as Android Studio makes
# a Pixel 10 Pro. Each app's window is a scrcpy window onto a display of
# the Pixel's made for that app alone.
#
# What ships here is open source: the setup and the commands around it
# (android-app-support/), the libraries the emulator links, and the program
# that lists the Pixel's apps. The emulator and the system image are Google's
# and not ours to hand on, so each person's setup downloads them.
{
  lib,
  stdenvNoCC,
  buildFHSEnv,
  writeShellApplication,
  writeShellScript,
  fetchurl,
  makeDesktopItem,
  symlinkJoin,
  jdk21_headless,
  android-tools,
  scrcpy,
  coreutils,
  curl,
  gawk,
  gnugrep,
  jq,
  libnotify,
  losos-draws-with-card,
  socat,
  systemd,
  unzip,
  util-linux,
  findutils,
}:

let
  # The newest of each on Google's stable channel, as its SDK repository
  # (dl.google.com/android/repository/repository2-3.xml and
  # sys-img/google_apis_playstore/sys-img2-3.xml) listed them. The sizes
  # are the archives', for the setup's progress and its disk check; the
  # hashes are taken from the archives themselves, whose SHA-1s match the
  # ones Google lists.
  emulator = {
    build = "16740729";
    version = "37.2.13";
    url = "https://dl.google.com/android/repository/emulator-linux_x64-16740729.zip";
    # Hex, not Nix SRI: setup.sh checks the file with sha256sum.
    sha256 = "cbc7c3cfb83220b8a0f9c513fdab557712e74d339ec19ddffa43f23350ae9bdd";
    size = 349658551;
  };
  # Android 17 (API level 37.2) with Google Play, in its 4 KB page size
  # build. The 16 KB one refuses to load the native code of older apps,
  # which is laid out for 4 KB, and this one loads both. Google's AOSP images
  # without Google's apps stop at Android 16, and without Play Services
  # most of the apps people want do not run.
  image = {
    name = "Android 17 with Google Play";
    target = "android-37.2";
    tag = "google_apis_playstore";
    # What Pixels had until 30 December 2026.
    earlierTag = "google_apis_playstore_ps16k";
    tagDisplay = "Google Play";
    revision = "8";
    url = "https://dl.google.com/android/repository/sys-img/google_apis_playstore/x86_64-37.2_r08.zip";
    sha256 = "3da9bb1f20619b3a3b815daac147c5e1fb9c6d712c76775e69aec13ada6dff0c";
    size = 2466342817;
  };
  # Android Studio's Pixel 10 Pro, the newest Pixel in its hardware
  # profiles (sdklib's devices/nexus.xml): its screen in pixels and its
  # density bucket.
  device = {
    id = "pixel_10_pro";
    name = "Pixel 10 Pro";
    width = 1280;
    height = 2856;
    density = 480;
  };
  # An app's window when it opens: the Pixel 10 Pro's screen in Android's
  # density-independent pixels (414 by 923), at twice the size, so an app
  # lays itself out as on the phone. The window can then be resized, and
  # the app's display with it.
  window = {
    width = 828;
    height = 1846;
    density = 320;
  };

  emulatorEnv = import ./android-app-support/emulator-env.nix {
    inherit buildFHSEnv writeShellScript;
  };
  appsDex = import ./android-app-support/apps-dex.nix {
    inherit stdenvNoCC fetchurl jdk21_headless;
  };

  cli = writeShellApplication {
    name = "android-app-support";
    runtimeInputs = [
      android-tools
      scrcpy
      coreutils
      curl
      findutils
      gawk
      gnugrep
      jq
      libnotify
      losos-draws-with-card
      socat
      systemd
      unzip
      util-linux
    ];
    text = import ./android-app-support/script.nix {
      inherit
        lib
        emulator
        image
        device
        window
        emulatorEnv
        appsDex
        ;
    };
  };

  # "Open" on an APK in Files installs it into the Pixel, whose app then
  # joins the app grid. It is the handler android-apps.nix makes the
  # default for Android's package type, and not an app of its own.
  installer = makeDesktopItem {
    name = "android-app-support-install";
    desktopName = "Install in Android";
    exec = "android-app-support install %F";
    icon = "phone";
    mimeTypes = [ "application/vnd.android.package-archive" ];
    noDisplay = true;
  };
in
symlinkJoin {
  pname = "android-app-support";
  version = "1";
  paths = [
    cli
    installer
  ];
  passthru = {
    inherit
      appsDex
      emulatorEnv
      emulator
      image
      device
      ;
  };
  meta = {
    description = "Android apps from a virtual Pixel as windows of their own on the desktop";
    license = lib.licenses.agpl3Plus;
    platforms = [ "x86_64-linux" ];
    mainProgram = "android-app-support";
  };
}
