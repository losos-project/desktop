# A person's install from a remote whose list is on another host than its
# images, as the LosOS remote's is (docs/flatpak-remote.md). Flatpak's helper
# checks the signature then, and has to expect the address of the image
# (patches/flatpak-oci-registry.patch).
{ pkgs, ... }:

let
  make = import ./flatpak-signed-images.nix pkgs;
  files = "/srv/flatpak";
in
{
  name = "losos-desktop-flatpak-registry";

  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      nixpkgs.overlays = [ (import ../pkgs) ];
      services.flatpak.enable = true;
      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
      services.getty.autologinUser = "admin";
      users.users.admin = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
      };
      networking.hosts."127.0.0.1" = [
        "list.test"
        "images.test"
      ];
      services.nginx = {
        enable = true;
        virtualHosts."list.test".root = "${files}/list";
        virtualHosts."images.test" = {
          root = "${files}/images";
          locations."= /v2/".return = "200";
          locations."~ ^/v2/.+/manifests/".extraConfig = ''
            types { }
            default_type application/vnd.oci.image.manifest.v1+json;
          '';
        };
      };
    };

  testScript = ''
    machine.wait_for_unit("nginx.service")
    machine.succeed("mkdir -p ${files} && ${pkgs.lib.getExe make} ${files} >&2")
    machine.wait_until_succeeds("pgrep -u admin bash")
    machine.succeed(
        "flatpak remote-add --system --gpg-import=${files}/key.gpg"
        " --signature-lookaside=http://list.test/signatures example oci+http://list.test/"
    )

    def install(name):
        """Installs it in the administrator's session, and returns what Flatpak said."""
        machine.execute("rm -f /tmp/status")
        machine.send_chars(
            f"flatpak install --system --noninteractive example {name} > /tmp/said 2>&1; echo $? > /tmp/status\n"
        )
        machine.wait_until_succeeds("test -s /tmp/status")
        said = machine.succeed("cat /tmp/said")
        print(said)
        return machine.succeed("cat /tmp/status").strip(), said

    def installed():
        return machine.succeed("flatpak list --system --all --columns=application").split()

    with subtest("an image signed for the address it has is installed"):
        assert install("org.example.right")[0] == "0"
        assert "org.example.right" in installed()

    with subtest("one signed for another address is refused"):
        status, said = install("org.example.wrong")
        assert status != "0"
        assert "no valid signatures for images.test/example/org.example.wrong" in said, said
        assert "org.example.wrong" not in installed()
  '';
}
