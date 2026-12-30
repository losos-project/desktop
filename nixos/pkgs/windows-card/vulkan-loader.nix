# vulkan-1.dll, which Vulkan programs call and Windows does not have. It is
# in its own folder with nothing beside it, so mingw's DLLs are linked in.
{
  lib,
  vulkan-loader,
  windows,
}:

vulkan-loader.overrideAttrs (old: {
  env = (old.env or { }) // {
    NIX_LDFLAGS = "-L${lib.getLib windows.mcfgthreads}/lib";
  };
  preConfigure = (old.preConfigure or "") + ''
    export NIX_CFLAGS_LINK="$NIX_CFLAGS_LINK -static"
  '';
})
