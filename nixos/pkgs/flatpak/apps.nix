# Every app the image ships, as a Flatpak on the (patched) Platform
# (export.nix): derisk and its core apps from the derisk input, and Danube.
# `tools/flatpak-build` builds each of these and uploads it to the LosOS
# remote (docs/flatpak-remote.md).
#
# The core apps are one binary, derisk-gpui, which opens the app it is
# named for, so each app here is that binary behind a launcher named for
# the app. Their .desktop files are derisk's own (crates/derisk-apps/data
# at the pinned revision): the export rewrites their `derisk launch`
# Exec lines to the launcher, actions and all.
#
# Not here, on purpose, but in the image: the daemons (losos-machine,
# losos-netd, the *-machine programs under src/), which talk to systemd,
# libvirt and devices as the system, and the installer and first-boot setup,
# which need root and the disk.
{
  pkgs,
}:

let
  inherit (import ./export.nix { inherit pkgs; }) mkApp;

  derisk = pkgs.derisk;
  deriskSource = (import ../sources.nix).derisk;

  # What a Wayland app needs to draw. /dev/kvm is not listed per app: the
  # runtime grants it by default (tools/flatpak-runtime), and the apps
  # that run machines say so themselves below anyway.
  wayland = [
    "--socket=wayland"
    "--socket=fallback-x11"
    "--share=ipc"
    "--device=dri"
  ];

  gpuiApp =
    id: slug: name: summary: extra:
    mkApp {
      appId = id;
      inherit slug name summary;
      payload = derisk.gpui;
      command = slug;
      launchers.${slug} = ''exec /app/bin/derisk-gpui ${id} "$@"'';
      desktopSource = "${deriskSource}/crates/derisk-apps/data/${id}.desktop";
      finishArgs = wayland ++ extra;
      license = "GPL-3.0-only";
      homepage = "https://github.com/losos-project/derisk";
    };

  machineApp =
    name: title: summary:
    gpuiApp "org.derisk.${name}" "derisk-${name}" title summary machines;

  machines = [
    "--device=kvm"
    "--share=network"
    "--filesystem=home"
    "--system-talk-name=org.libvirt.XX"
    "--talk-name=org.freedesktop.Notifications"
  ];
in
{
  # derisk itself: the compositor session, nested in the host's Wayland
  # compositor the way `derisk session` runs on any other desktop. The
  # parts --execute drives through the host's systemd user manager stay
  # the image's; see docs/flatpak-remote.md.
  derisk-shell = mkApp {
    appId = "org.derisk.Shell";
    slug = "derisk-shell";
    payload = derisk;
    command = "derisk-shell";
    launchers.derisk-shell = ''exec /app/bin/derisk session "$@"'';
    name = "derisk";
    summary = "The derisk desktop session, nested in your compositor";
    license = "GPL-3.0-only";
    homepage = "https://github.com/losos-project/derisk";
    finishArgs = wayland ++ [
      "--device=kvm"
      "--share=network"
      "--filesystem=home"
      "--filesystem=xdg-run/derisk"
      "--own-name=org.freedesktop.Notifications"
      "--own-name=org.freedesktop.ScreenSaver"
      "--system-talk-name=org.freedesktop.login1"
      "--system-talk-name=org.freedesktop.home1"
      "--system-talk-name=org.freedesktop.timedate1"
      "--system-talk-name=org.freedesktop.hostname1"
      "--system-talk-name=org.libvirt.XX"
    ];
    desktop.categories = "System;";
  };

  derisk-files = gpuiApp "org.derisk.files" "derisk-files" "Files" "Browse, copy, rename, and trash files" [
    "--filesystem=home"
    "--talk-name=org.freedesktop.FileManager1"
    "--talk-name=org.freedesktop.Trash"
    "--talk-name=org.freedesktop.Notifications"
  ];
  derisk-settings =
    gpuiApp "org.derisk.settings" "derisk-settings" "Settings"
      "Appearance, wallpaper, network, users, privacy, power and updates" [
        "--filesystem=home"
        "--share=network"
        "--system-talk-name=org.freedesktop.home1"
        "--system-talk-name=org.freedesktop.timedate1"
        "--system-talk-name=org.freedesktop.hostname1"
        "--system-talk-name=org.freedesktop.login1"
        "--system-talk-name=org.freedesktop.NetworkManager"
        "--talk-name=org.freedesktop.Notifications"
      ];
  derisk-editor =
    gpuiApp "org.derisk.editor" "derisk-editor" "Text Editor" "Edit plain-text files" [
      "--filesystem=home"
    ];
  derisk-viewer =
    gpuiApp "org.derisk.viewer" "derisk-viewer" "Image Viewer" "Look at screenshots, photos and other pictures" [
      "--filesystem=home"
    ];
  derisk-calculator =
    gpuiApp "org.derisk.calculator" "derisk-calculator" "Calculator" "Arithmetic and scientific functions" [ ];
  # A sandbox has its own pid namespace, so this monitor sees the
  # sandbox's processes, not the host's. It is published as the app it
  # is; the host's monitor remains the image's.
  derisk-monitor =
    gpuiApp "org.derisk.monitor" "derisk-monitor" "System Monitor" "CPU, memory, and running processes" [
      "--filesystem=/proc:ro"
    ];
  derisk-store = gpuiApp "org.derisk.store" "derisk-store" "Store" "Find, install and update apps from Flathub" [
    "--share=network"
    "--system-talk-name=org.freedesktop.Flatpak.SystemHelper"
    "--talk-name=org.freedesktop.Flatpak"
  ];
  derisk-machines = machineApp "machines" "Machines" "Make, start and stop the machines apps run in";
  derisk-android = machineApp "android" "Android" "Your own Pixel, and its apps in windows of their own";
  derisk-windows = machineApp "windows" "Windows" "Your own Windows, and its apps in windows of their own";
  derisk-macos = machineApp "macos" "macOS" "Your own macOS, and its apps in windows of their own";
  derisk-ios = machineApp "ios" "iOS" "Your own iOS, without a virtual machine";
  derisk-ipados = machineApp "ipados" "iPadOS" "Your own iPadOS, without a virtual machine";
  derisk-watchos = machineApp "watchos" "watchOS" "Your own watchOS, without a virtual machine";

  derisk-terminal = mkApp {
    appId = "org.derisk.terminal";
    slug = "derisk-terminal";
    payload = derisk.terminal;
    command = "derisk-terminal";
    name = "Terminal";
    summary = "Use the command line";
    license = "GPL-3.0-only";
    homepage = "https://github.com/losos-project/derisk";
    finishArgs = wayland ++ [ "--filesystem=home" ];
    desktop.categories = "System;TerminalEmulator;";
  };

  derisk-agent = mkApp {
    appId = "org.derisk.agent";
    slug = "derisk-agent";
    payload = derisk.agent;
    command = "derisk-agent";
    name = "Agent";
    summary = "Build apps, change the desktop and run routines with an agent";
    license = "GPL-3.0-only";
    homepage = "https://github.com/losos-project/derisk";
    finishArgs = wayland ++ [
      "--share=network"
      "--filesystem=home"
      "--filesystem=xdg-run/derisk"
    ];
    desktop.categories = "Development;Utility;";
  };

  # Danube, the image's browser, for desktops that are not LosOS: the
  # same Nix package the overlay builds (danube.nix), with the helpers
  # its wrapper names beside it. Its own sandboxing applies inside
  # Flatpak's, as it does on the host.
  losos-danube = mkApp {
    appId = "org.losos.Danube";
    slug = "losos-danube";
    payload = pkgs.danube;
    command = "danube";
    name = "Danube";
    summary = "The LosOS web browser, on WPE WebKit";
    license = "AGPL-3.0-or-later";
    extraBins = with pkgs; [
      xdg-dbus-proxy
      aria2
      glib-networking
    ];
    finishArgs = wayland ++ [
      "--share=network"
      "--filesystem=xdg-download"
      "--talk-name=org.freedesktop.FileManager1"
      "--talk-name=org.freedesktop.Notifications"
      "--talk-name=org.freedesktop.ScreenSaver"
      "--talk-name=org.freedesktop.secrets"
      "--own-name=org.mpris.MediaPlayer2.danube"
      "--system-talk-name=org.freedesktop.UPower"
    ];
    desktop.categories = "Network;WebBrowser;";
  };
}
