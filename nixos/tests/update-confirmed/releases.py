"""releases.py TAG VERSION ...: GitHub's list of these releases, in www."""

import json
import pathlib
import shutil
import sys

for old in pathlib.Path("www").glob("*-*T*"):
    shutil.rmtree(old)

releases = []
for tag, version in zip(sys.argv[1::2], sys.argv[2::2]):
    folder = pathlib.Path("www", tag)
    folder.mkdir()
    names = [f"os_{version}_limine.efi", f"os_{version}_x86_64.efi"]
    (folder / "SHA256SUMS-x86_64").write_text("".join(f"{'0' * 64}  {name}\n" for name in names))
    assets = ["SHA256SUMS-x86_64", "SHA256SUMS-x86_64.gpg", "SHA256SUMS-x86_64.sig", *names]
    releases.append({
        "tag_name": tag,
        "draft": False,
        "assets": [
            {"name": name, "size": 1, "browser_download_url": f"https://localhost:8443/{tag}/{name}"}
            for name in assets
        ],
    })
pathlib.Path("www/repos/o/r/releases").write_text(json.dumps(releases))
