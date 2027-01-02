"""Makes what GitHub answers about a release's manifest, with an authority made
for the tests (attestation-keys.nix).

  python3 attestation.py KEYS MANIFEST [NAME=VALUE ...] > attestation.json

A NAME is one of `defaults`, and changes that one thing from what is right.
"""

import base64
import hashlib
import json
import pathlib
import subprocess
import sys

keys, manifest = (pathlib.Path(argument) for argument in sys.argv[1:3])
defaults = {
    "signer": "signer",
    "authority": "authority",
    "repository": "42",
    "kind": "https://in-toto.io/attestation/release/v0.2",
    "name": "SHA256SUMS-x86_64",
    "sha256": hashlib.sha256(manifest.read_bytes()).hexdigest(),
    "stamped": "",
    "changed": "",
}
chosen = defaults | dict(argument.split("=", 1) for argument in sys.argv[3:])
assert chosen.keys() == defaults.keys()


def openssl(*arguments, data):
    return subprocess.run(
        ["openssl", *arguments], input=data, stdout=subprocess.PIPE, check=True
    ).stdout


def text(data):
    return base64.b64encode(data).decode()


statement = json.dumps(
    {
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [
            {"uri": "pkg:github/o/r@nightly-1", "digest": {"sha1": "0" * 40}},
            {"name": chosen["name"], "digest": {"sha256": chosen["sha256"]}},
        ],
        "predicateType": chosen["kind"],
        "predicate": {"repositoryId": chosen["repository"], "tag": "nightly-1"},
    }
).encode()
format_name = "application/vnd.in-toto+json"
message = b"DSSEv1 %d %s %d %s" % (
    len(format_name),
    format_name.encode(),
    len(statement),
    statement,
)
signer = keys / chosen["signer"]
signature = openssl("dgst", "-sha256", "-sign", f"{signer}.key", data=message)

query = pathlib.Path("query")
query.write_bytes(
    openssl(
        "ts", "-query", "-sha256", data=chosen["stamped"].encode() or signature
    )
)
authority = keys / chosen["authority"]
stamp = openssl(
    "ts", "-reply", "-queryfile", str(query), "-config", str(keys / "ts.cnf"),
    "-signer", f"{authority}.crt", "-inkey", f"{authority}.key", data=b"",
)  # fmt: skip

certificate = openssl("x509", "-in", f"{signer}.crt", "-outform", "DER", data=b"")
if chosen["changed"]:
    statement = statement.replace(b"nightly-1", b"nightly-2")
bundle = {
    "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
    "verificationMaterial": {
        "certificate": {"rawBytes": text(certificate)},
        "timestampVerificationData": {
            "rfc3161Timestamps": [{"signedTimestamp": text(stamp)}]
        },
    },
    "dsseEnvelope": {
        "payload": text(statement),
        "payloadType": format_name,
        "signatures": [{"sig": text(signature)}],
    },
}
certificates = f"{keys}/between.crt"
json.dump(
    {
        "attestations": [{"bundle": bundle}],
        "certificates": pathlib.Path(certificates).read_text(),
    },
    sys.stdout,
)
