# A part of flatpak-apps.nix's test script.
with subtest("apps' sound server plays, and does nothing else for them"):
    # A computer without a card has the null sink of the person's server.
    alice("pactl info")
    server = f"PULSE_SERVER=unix:{runtime}/losos-app-machine/sound timeout 60 "
    written = "/home/alice/written"
    alice(f"head -c 200000 /dev/zero | {server} pacat --raw --property=debug.wav-path={written}")
    machine.fail(f"test -e {written}")
    assert "denied" in alice(server + "pactl load-module module-null-sink 2>&1 || true")
    assert alice(server + "pactl list clients short | wc -l").strip() == "1"
