# What LosOS adds to the runtimes on Flathub (mirror-script.nix merges
# `overlay` over each): the hardened allocator and what switches off engines'
# machine code (docs/jit.md), both preloaded into every app, and Slop Sans, the
# interface font derisk and GPUI look up by name, with Inter for a theme that
# names it. Nothing here replaces a file of Flathub's.
#
# QEMU and its helpers are an extension of the freedesktop one,
# `machines`, as they are three times its size and few apps run machines.
# They keep Nix's libc and libraries (relocate.nix) in /usr/store, where the
# extension is mounted. `links` puts them in the runtime's /usr/bin, and
# leads nowhere until it is installed.
#
# The KDE ones also get Kvantum's style plugin, which draws Qt Widgets in
# derisk's theme (docs/themes.md). Flathub has it as an extension that nothing
# installs, for some branches only. `kvantum` is its branch for Qt 6: Qt loads
# a plugin that was built for an older 6.x, so this one fits those that follow.
{ pkgs }:

let
  inherit
    (import ./relocate.nix {
      inherit pkgs;
      inherit (pkgs.callPackage ../glibc-fixed.nix { glibcs = [ pkgs.glibc ]; }) inPlace;
    })
    relocate
    ;

  malloc = pkgs.callPackage ./hardened-malloc.nix { };
  noJit = pkgs.callPackage ./no-jit.nix { };
  libraries = "/usr/lib/x86_64-linux-gnu";
  packages = with pkgs; [
    qemu_kvm
    swtpm
    dnsmasq
  ];
  machines = relocate {
    name = "losos-flatpak-machines";
    prefix = "/usr";
    roots = packages;
    postBuild = ''
      mkdir $store/bin
      for package in ${toString packages}; do
        for program in "$package"/bin/[!.]*; do
          ln -s "/usr/store/''${program#/nix/store/}" "$store/bin/''${program##*/}"
        done
      done
    '';
  };
in
{
  inherit machines;
  kvantum = "6.10";
  extension = "org.losos.Platform.Machines";
  preload = "${libraries}/libhardened_malloc.so:${libraries}/libno_jit.so";
  overlay = pkgs.runCommand "losos-flatpak-runtime-overlay" { } ''
    install -Dm755 -t $out${libraries} \
      ${malloc}/lib/libhardened_malloc.so ${noJit}/lib/libno_jit.so
    mkdir -p $out/usr/share/fonts
    cp -r ${pkgs.slop-sans}/share/fonts/truetype $out/usr/share/fonts/slop-sans
    cp -r ${pkgs.inter}/share/fonts/truetype $out/usr/share/fonts/inter
  '';
  links = pkgs.runCommand "losos-flatpak-machines-links" { } ''
    mkdir -p $out/usr/store $out/usr/bin
    for program in ${machines}/store/bin/*; do
      ln -s "../store/bin/''${program##*/}" "$out/usr/bin/''${program##*/}"
    done
  '';
}
