# Goes on from steps.py: packages inside archives and on discs, and the Store.
import json

with subtest("a package in an archive goes out of it"):
    for name, inner, question, verb in [
        ("tool.tar.xz", "tool.deb", "Install “tool.tar.xz” in Ubuntu?", "ubuntu install "),
        ("image.zip", "Tidy.dmg", "Open “image.zip” in macOS?", "macos send "),
    ]:
        begin(0)
        open_file(name)
        asks = lines("asked")
        assert len(asks) == 1 and question in asks[0], asks
        machine.wait_until_succeeds(f"grep -q '^{verb}' {desk}/told", timeout=30)
        told = [line for line in lines("told") if line.startswith(verb)]
        assert len(told) == 1 and told[0].endswith(f"/{inner}"), told
        machine.succeed(f"cmp {desk}/given {samples}/{inner.lower()}")
        machine.succeed(f"rmdir {home}/.cache/losos-packages")

with subtest("the Store learns what a package is, and hands it over without a question"):
    about = json.loads(machine.succeed(as_alice(f"losos-packages about {samples}/office.iso")))
    assert about["name"] == "office.iso" and about["system"] == "Windows", about
    assert about["setup"] is None and about["installs"] is False, about
    error = machine.fail(as_alice(f"losos-packages about {samples}/system.iso 2>&1"))
    assert "error: It is a disc that installs a whole system" in error, error
    begin(None)
    machine.succeed(as_alice(f"losos-packages install {samples}/tool.rpm"))
    assert not lines("asked") and lines("told")[-1].endswith("/tool.rpm"), lines("told")

with subtest("an installer has what is beside it, from a folder and from a mounted disc"):
    office = f"{home}/Documents/Office"
    drive = "/run/media/alice/OFFICE"
    machine.succeed(
        as_alice(f"mkdir -p {office}; cp {samples}/setup.exe {office}; touch {office}/a.cab"),
        f"mkdir -p {drive}; mount -o loop,ro {samples}/office.iso {drive}",
    )
    begin(None)
    machine.succeed(as_alice(f"losos-packages install {office}/setup.exe"))
    there = r"\\host.lan\Data\Documents\Office\setup.exe"
    assert f"windows open-file {there}" in lines("told"), lines("told")
    begin(None)
    machine.succeed(as_alice(f"losos-packages install {drive}/setup.exe"))
    told = lines("told")
    assert f"router put windows {drive}" in told, told
    assert r"windows open-file C:\Users\Ann\Downloads\OFFICE\setup.exe" in told, told
