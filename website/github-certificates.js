// The certificates GitHub signs its releases' attestations with, from where
// `gh` takes them too: https://tuf-repo.github.com, a folder of plain files.
// That folder's own signatures are not checked. The certificates in between
// are no secret and are not trusted: whoever uses them checks that they lead
// to the root in nixos/keys/attestation-root.pem.

const { X509Certificate } = require('node:crypto');

async function json(path) {
  const answer = await fetch(`https://tuf-repo.github.com/${path}`, {
    signal: AbortSignal.timeout(20_000),
  });
  if (!answer.ok) throw new Error(`github-certificates: ${path}: ${answer.status}`);
  return answer.json();
}

// The newest list of GitHub's certificate authorities.
async function trustedRoot() {
  const { signed: timestamp } = await json('timestamp.json');
  const snapshot = timestamp.meta['snapshot.json'].version;
  const { signed: versions } = await json(`${snapshot}.snapshot.json`);
  const { signed: targets } = await json(`${versions.meta['targets.json'].version}.targets.json`);
  const { sha256 } = targets.targets['trusted_root.json'].hashes;
  return json(`targets/${sha256}.trusted_root.json`);
}

// That list's certificates that are still good on `day`, as PEM: the roots,
// and the others, each once and in the same order every time.
function sort(list, day) {
  const chains = [...list.certificateAuthorities, ...list.timestampAuthorities];
  const all = chains.flatMap(({ certChain }) => certChain.certificates);
  const pems = new Set();
  for (const { rawBytes } of all) {
    const certificate = new X509Certificate(Buffer.from(rawBytes, 'base64'));
    if (new Date(certificate.validTo) > day) pems.add(certificate.toString());
  }
  const isRoot = (pem) => {
    const certificate = new X509Certificate(pem);
    return certificate.verify(certificate.publicKey);
  };
  const sorted = [...pems].sort();
  return {
    roots: sorted.filter(isRoot),
    others: sorted.filter((pem) => !isRoot(pem)),
  };
}

const certificates = async (day = new Date()) => sort(await trustedRoot(), day);

module.exports = { certificates, sort };
