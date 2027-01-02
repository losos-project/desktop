// Writes GitHub's attestation of each channel's newest release into the
// published site, as updates/attestations/<SHA-256 of SHA256SUMS>.json. An
// installed system and the installers do not install a release without one
// (docs/releases.md, "Attestations"), and GitHub answers only 60 questions an
// hour from one address. The site saves them from asking it.
//
// The file is GitHub's answer without what is not needed, and with the
// certificates between the signatures and the root that the image carries,
// because GitHub has new ones about twice a year. Nothing here is trusted.

const fs = require('node:fs/promises');
const path = require('node:path');
const { certificates } = require('./github-certificates.js');
const { github, picked } = require('./release-index.js');

// The hash by which GitHub lists the manifest of `release`.
function digest(release) {
  const [, , url] = release.text.split('\n').find((line) => line.startsWith('SHA256SUMS ')).split(' ');
  return release.digests[url];
}

// GitHub's answer about one manifest, or null when it has no attestation.
async function attestation(repository, hash) {
  const { api, headers } = github();
  const url = `${api}/repos/${repository}/attestations/${hash}?predicate_type=release`;
  const answer = await fetch(url, { headers, signal: AbortSignal.timeout(20_000) });
  if (answer.status === 404) return null;
  if (!answer.ok) throw new Error(`${hash}: ${answer.status}`);
  return answer.json();
}

const file = (answer, others) => {
  const attestations = answer.attestations.map(({ bundle }) => ({ bundle }));
  return `${JSON.stringify({ attestations, certificates: others.join('') })}\n`;
};

module.exports = () => ({
  name: 'release-attestation',
  async postBuild({ outDir }) {
    const releases = Object.entries(await picked());
    if (releases.length === 0) return;
    const dir = path.join(outDir, 'updates', 'attestations');
    await fs.mkdir(dir, { recursive: true });
    // Systems ask GitHub themselves for what is missing here, so the site is
    // published without it.
    const known = certificates().then(({ others }) => others);
    await Promise.all(releases.map(async ([key, release]) => {
      try {
        const hash = digest(release);
        const answer = await attestation(process.env.GITHUB_REPOSITORY, hash);
        if (!answer) throw new Error(`GitHub has none of ${release.tag}`);
        await fs.writeFile(path.join(dir, `${hash.replace('sha256:', '')}.json`), file(answer, await known));
        console.log(`release-attestation: ${key} is ${release.tag}`);
      } catch (error) {
        console.log(`::warning::release-attestation: ${key}: ${error.message}`);
      }
    }));
  },
});

module.exports.digest = digest;
module.exports.file = file;
