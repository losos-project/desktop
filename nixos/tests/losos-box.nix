# A real LosOS box beside the desktop (docs/losos-boxes.md, docs/backup.md).
#
# losos-boxes.nix and backup.nix each stand a fake box up: nginx answering
# the routes the desktop reads, Nextcloud and Forgejo where a box's own
# services used to be. This one boots the box's own modules, from the LosOS
# commit the desktop's `losos` client is built from (nixos/pkgs/losos-pin.nix,
# `losos.box`), so a change on either side that breaks the other shows up
# here: the announcement, the setup routes, the terminal envelope, LosOS
# Cloud and LosOS Repos, all as the box serves them.
#
# `box` is that box: lososd, LosOS Login, LosOS Cloud and LosOS Repos behind
# the front nginx, announcing itself through resolved as
# modules/configuration.nix makes every box do. It is claimed by `matus`, as
# the setup wizard would. `desktop` is a person's session with the backups
# module, losos-boxes and the losos client, and a keychain on its session
# bus. It:
#
#   * finds the box by its `_losos._tcp` announcement, with its release;
#   * signs the losos client in through LosOS Login, approved in a browser,
#     and reads its account with it;
#   * pins the box's certificate for the backups and signs in to LosOS
#     Cloud with matus's LosOS Login password, the fallback;
#   * signs the backups in through LosOS Login with a device code, which
#     matus approves on LosOS Login's page in a browser, and gets
#     a LosOS Cloud app password and a LosOS Repos token of the desktop's;
#   * backs a home up to both: files to LosOS Cloud, a repository to LosOS
#     Repos.
#
# Not the whole image, only what the desktop side needs, so it boots the
# test driver's kernel and runs without KVM too, slowly.
#
# Both machines run on the nixpkgs the box's tree locks, which is what its
# modules are written for and its programs are built with. The desktop's own
# programs are the ones the OS ships, built with this repository's nixpkgs.
{ pkgs }:

let
  desktopPkgs = pkgs.extend (import ../pkgs);
  # The box's tree at the pinned commit. Imported, not only built: its
  # modules are this test's box.
  src = desktopPkgs.losos.box;
  boxPkgs = import (builtins.fetchTree (builtins.fromJSON (builtins.readFile "${src}/flake.lock"))
    .nodes.nixpkgs.locked) { inherit (pkgs.stdenv.hostPlatform) system; };
  lososPkgs = import "${src}/nix/packages.nix" { pkgs = boxPkgs; };

  password = "Correct-Horse-Battery-9";

  # The admin pages are not what this test reads, and building them builds
  # the Lab's Bevy canvas for wasm32. LosOS Login only needs them present.
  adminUi = boxPkgs.writeTextDir "index.html" "admin pages";
in
boxPkgs.testers.runNixOSTest {
  name = "losos-desktop-losos-box";

  # The desktop's packages come from an overlay.
  node.pkgsReadOnly = false;

  # What takes an hour to compile. CI builds these before the VM tests and
  # keeps them in the cache (ci.yml, `prebuild`).
  passthru = { inherit (lososPkgs) losos-ctl losos-db losos-plugins; };

  nodes.box =
    { pkgs, ... }:
    {
      imports = [
        "${src}/modules/options.nix"
        "${src}/modules/configuration.nix"
        "${src}/modules/containers.nix"
        "${src}/modules/tls.nix"
        "${src}/modules/setup.nix"
        "${src}/modules/daemon.nix"
        "${src}/modules/identity.nix"
        "${src}/modules/cloud.nix"
        "${src}/modules/repos.nix"
        "${src}/modules/config-repo.nix"
      ];
      losos = {
        hostName = "mattbox";
        backend.package = lososPkgs.losos-ctl;
        backend.plugins = lososPkgs.losos-plugins;
        admin.ui = adminUi;
        cloud.enable = true;
        cloud.photos.faces = false;
        git.enable = true;
      };
      # The test network's address is static, as NetworkManager would not
      # keep it without DHCP; every other link stays NetworkManager's.
      networking.networkmanager.unmanaged = [ "eth1" ];
      environment.systemPackages = [ pkgs.jq ];
      virtualisation = {
        memorySize = 3072;
        cores = 2;
        diskSize = 4096;
      };
    };

  nodes.desktop = import ./losos-box/desktop.nix { inherit src desktopPkgs; };

  testScript = ''
    import json
    import shlex

    BOX = "mattbox.local"
    URL = f"https://{BOX}"
    PASSWORD = "${password}"
    BUS = "unix:path=/run/user/1000/bus"

    def alice(command, check=True):
        """A command as alice, on her session bus, as her terminal runs it."""
        script = f"export DBUS_SESSION_BUS_ADDRESS={BUS}; cd; {command}"
        full = f"su - alice -c {shlex.quote(script)}"
        return desktop.succeed(full) if check else desktop.execute(full)

    def approve(link, client):
        """Approves a device code on LosOS Login's page for one, as matus."""
        assert link.startswith(f"{URL}/auth/device?user_code="), link
        name = client.lower().replace(" ", "-")
        shot = {
            "name": name,
            "path": link[len(URL):],
            "waitFor": {"selector": f"p:has-text('{client} wants to act as you')"},
            "steps": [
                {"click": {"selector": "button:has-text('Allow')"}},
                {"waitText": "Access allowed"},
            ],
        }
        plan = json.dumps({"width": 1280, "height": 800, "shots": [shot]})
        desktop.succeed(f"echo {shlex.quote(plan)} > /tmp/plan.json")
        _, said = desktop.execute(
            f"losos-capture --base {URL} --plan /tmp/plan.json"
            f" --out /tmp/{name} --user matus --password '{PASSWORD}' 2>&1",
            timeout=1800,
        )
        print(said)
        desktop.copy_from_machine(f"/tmp/{name}", "")

    start_all()
    box.wait_for_unit("lososd.service")
    box.wait_for_unit("nginx.service")
    box.wait_for_unit("systemd-resolved.service")
    box.wait_for_open_port(443)
    desktop.wait_for_unit("systemd-resolved.service")
    desktop.wait_for_unit("user@1000.service")

    with subtest("the box is claimed as the setup wizard claims it"):
        claim = json.dumps({"name": "matus", "password": PASSWORD})
        # From the desktop: the box takes a claim from the LAN only.
        desktop.wait_until_succeeds(f"curl -skf {URL}/api/setup/claim | jq -e .ready", timeout=600)
        out = desktop.succeed(
            f"curl -sk -w '\\n%{{http_code}}' -X POST {URL}/api/setup/claim"
            f" -H 'Content-Type: application/json' -d {shlex.quote(claim)}"
        )
        body, code = out.rsplit("\n", 1)
        assert code == "200", (code, body)
        box.wait_for_unit("losos-login.service")
        box.wait_for_open_port(9091)
        box.wait_for_unit("losos-cloud.service")
        box.wait_for_unit("losos-repos.service")

    with subtest("losos-boxes finds the box by its announcement"):
        found = desktop.wait_until_succeeds(
            "out=$(losos-boxes list) && echo \"$out\" | grep -P '^mattbox\\t' && echo \"$out\"",
            timeout=180,
        )
        print(found)
        name, url, version = found.splitlines()[0].split("\t")
        assert url == f"http://{BOX}", url
        # The release the box's tree says it is, which its TXT record carries.
        assert version == "${import "${src}/nix/version.nix"}", version

    with subtest("losos signs in through LosOS Login, approved in a browser"):
        # A keychain on alice's session bus, unlocked, as a desktop has.
        alice("printf hunter2 | gnome-keyring-daemon --unlock --replace --daemonize --components=secrets")
        # What the box's own wizard shows for its certificate.
        served = desktop.succeed(f"curl -sk {URL}/setup/state.json | jq -r .certificate.fingerprint").strip()
        pin = served.removeprefix("sha256:")
        alice(f"setsid nohup losos login {URL} --fingerprint {pin} >/tmp/login.out 2>&1 &")
        try:
            desktop.wait_until_succeeds("grep -q user_code= /tmp/login.out", timeout=120)
        except Exception:
            print(desktop.execute("cat /tmp/login.out; pgrep -af '[l]osos'")[1])
            raise
        printed = desktop.succeed("cat /tmp/login.out")
        approve(next(w for w in printed.split() if "user_code=" in w), "LosOS terminal")
        desktop.wait_until_fails("pgrep -f '[l]osos login'", timeout=300)
        print(desktop.succeed("cat /tmp/login.out"))
        hosts = alice("losos hosts")
        assert URL in hosts, hosts
        me = json.loads(alice("losos call GET /api/me"))
        assert me["name"] == "matus", me

  ''
  + import ./losos-box/backups.nix;
}
