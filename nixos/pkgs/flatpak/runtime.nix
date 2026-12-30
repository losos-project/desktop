# What LosOS adds to the runtimes on Flathub (mirror-script.nix merges
# `overlay` over each): the hardened allocator, preloaded into every app, and
# Inter, the interface font derisk and GPUI look up by name. Nothing here
# replaces a file of Flathub's.
#
# QEMU, libvirt and their helpers are an extension of the freedesktop one,
# `machines`, as they are three times its size and few apps run machines.
# They keep Nix's libc and libraries (relocate.nix) in /usr/store, where the
# extension is mounted. `links` puts them in the runtime's /usr/bin, and
# leads nowhere until it is installed.
{ pkgs }:

let
  inherit (import ./relocate.nix { inherit pkgs; }) relocate;

  malloc = pkgs.callPackage ./hardened-malloc.nix { };
  packages = with pkgs; [
    qemu_kvm
    libvirt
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
  extension = "org.losos.Platform.Machines";
  preload = "/usr/lib/x86_64-linux-gnu/libhardened_malloc.so";
  overlay = pkgs.runCommand "losos-flatpak-runtime-overlay" { } ''
    install -Dm755 -t $out/usr/lib/x86_64-linux-gnu ${malloc}/lib/libhardened_malloc.so
    mkdir -p $out/usr/share/fonts
    cp -r ${pkgs.inter}/share/fonts/truetype $out/usr/share/fonts/inter
  '';
  links = pkgs.runCommand "losos-flatpak-machines-links" { } ''
    mkdir -p $out/usr/store $out/usr/bin
    for program in ${machines}/store/bin/*; do
      ln -s "../store/bin/''${program##*/}" "$out/usr/bin/''${program##*/}"
    done
  '';
}
