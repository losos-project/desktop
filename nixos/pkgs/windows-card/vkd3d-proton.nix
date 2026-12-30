# Direct3D 12 on Vulkan. nixpkgs builds it for Wine; this is for Windows
# itself, so it brings mingw's threads along.
{
  lib,
  vkd3d-proton,
  wine,
  windows,
}:

(vkd3d-proton.override { inherit wine; }).overrideAttrs (old: {
  buildInputs = [ windows.pthreads ];
  env = (old.env or { }) // {
    NIX_LDFLAGS = "-L${lib.getLib windows.mcfgthreads}/lib";
  };
  preConfigure = (old.preConfigure or "") + ''
    export NIX_CFLAGS_LINK="$NIX_CFLAGS_LINK -static"
  '';
  meta = old.meta // {
    platforms = lib.platforms.windows;
  };
})
