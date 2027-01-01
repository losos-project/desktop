# The launcher knows which apps may make machine code (flatpak-apps.nix,
# docs/jit.md): this one may once its entry in the menu is a browser's.
def may_make_code():
    return "jit_both=ok" in alice("flatpak run --command=sandbox-probe org.losos.Probe")

with subtest("a browser may make machine code, unless the person takes that"):
    assert not may_make_code()
    installed = machine.succeed("flatpak info --show-location org.losos.Probe").strip()
    entry = f"{installed}/export/share/applications/org.losos.Probe.desktop"
    machine.succeed(f"echo 'Categories=Network;WebBrowser;' >> {entry}")
    assert alice("flatpak losos-jit org.losos.Probe").strip() == "yes"
    assert may_make_code()
    alice("flatpak override --user --disallow=jit org.losos.Probe")
    assert not may_make_code()
    alice("flatpak override --user --reset org.losos.Probe")
    machine.succeed(f"sed -i /^Categories=/d {entry}")
