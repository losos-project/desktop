# Router (modules/router.nix, docs/router.md): a file opens in the app for it,
# in Ubuntu and Windows too, what is saved there comes back, and a system's
# files are a folder here.
#
# The systems are stand-ins (router/guest.sh) around the real file server, and
# their apps write down what they are given and change it.
{
  name = "losos-desktop-router";

  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    let
      app =
        name: keys:
        pkgs.writeTextDir "share/applications/${name}.desktop" (
          lib.generators.toINI { } {
            "Desktop Entry" = {
              Type = "Application";
              Name = name;
            }
            // keys;
          }
        );
      of =
        system: id: types:
        app "${system}.${id}" {
          Exec = "losos-router in ${system} ${id} %f";
          X-App-Windows-Guest = system;
          MimeType = types;
        };
      word = "application/vnd.openxmlformats-officedocument.wordprocessingml.document;";
      note = pkgs.writeShellScriptBin "note" ''echo "$*" >> /home/alice/desk/opened'';
    in
    {
      imports = [ ../modules/router.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      xdg.mime.enable = true;
      programs.fuse.enable = true;
      environment.systemPackages = [
        note
        pkgs.xdg-utils
        (app "org.derisk.editor" {
          Exec = "note editor %f";
          MimeType = "text/plain;text/markdown;";
        })
        (app "writer" {
          Exec = "note writer %U";
          MimeType = word;
        })
        (of "ubuntu" "gedit" "text/markdown;text/plain;")
        (of "windows" "word" word)
      ]
      ++
        map
          (
            name:
            pkgs.writeShellScriptBin "${name}-app-support" ''
              serve=${lib.getExe pkgs.serve-files}
              ${builtins.readFile ./router/guest.sh}
            ''
          )
          [
            "ubuntu"
            "windows"
          ];
      systemd.tmpfiles.rules = [
        "d /home/alice/desk 0700 alice users"
        "d /srv/ubuntu/home 0755 alice users"
      ];
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
        linger = true;
      };
    };

  testScript = builtins.readFile ./router/steps.py;
}
