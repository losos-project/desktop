// Writes each channel's newest GitHub release into the published site, as
// updates/<channel>/x86_64/index: one line per file sysupdate asks for, its
// size in bytes, and the release asset URLs that make it up, in order.
//
//   SHA256SUMS 1096 https://github.com/<repo>/releases/download/<tag>/SHA256SUMS-x86_64
//   losos-desktop_..._usr-x86-64_<uuid>.raw.xz 2621440000 https://...part-00 https://...part-01
//
// GitHub Pages can only serve files, and sysupdate wants one URL with a
// SHA256SUMS and whole files under it, which a release is not: its manifest
// is SHA256SUMS-x86_64, and a file of 2 GiB or more is split into .part-NN
// assets (ci.yml, publish). So the image runs
// losos-update-source on 127.0.0.1 (nixos/modules/update-source.nix), which
// reads this index and streams the assets to sysupdate as the files it asked
// for. Nothing here is trusted: SHA256SUMS's signatures and every file's hash
// are checked as they always are.
//
// The index is written when the site is built, from GitHub's API: by docs.yml
// on a change to the docs, and by ci.yml's publish job, which starts docs.yml
// once a release is up. Without GITHUB_REPOSITORY (a local `bun run build`),
// or for the offline copy, nothing is written.
//
// Beside each index goes `newest`, which says with today's date which version
// is the channel's newest, and its signature: docs.yml's `newest` job signs
// them (tools/sign-newest.ts) and names their folder in RELEASES_NEWEST.

const fs = require('node:fs/promises');
const path = require('node:path');

const ARCH = 'x86_64';

// The channel a release belongs to: its cadence, which ci.yml's publish job
// puts in front of the version stamp of its tag. A nightly is a
// prerelease tagged nightly-<YYYYMMDD>T<HHMM>, and a weekly, monthly or
// yearly release is a full one tagged weekly-, monthly- or yearly- the same
// way (cadence.yml). Anything else, such as a release made by hand, is in
// no channel.
const CHANNELS = ['nightly', 'weekly', 'monthly', 'yearly'];

function channel(release) {
  if (release.draft) return null;
  const match = release.tag_name.match(/^([a-z]+)-[0-9]{8}T[0-9]{4}$/);
  return match && CHANNELS.includes(match[1]) ? match[1] : null;
}

// Code point order, as `sort` would give strings, whatever the locale.
const byText = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

// A release's index, or null when it has no signed manifest. tools/release-list
// keeps the same files in the list of signed releases. A release from
// before ARM support was dropped also carries aarch64's files. Mirrors
// src/losos-installer/src/github.rs's `files`, which serves a release to the
// installer the same way.
function index(release) {
  const manifest = `SHA256SUMS-${ARCH}`;
  const files = new Map();
  for (const asset of release.assets) {
    let name = asset.name;
    if (name === manifest) name = 'SHA256SUMS';
    else if (name === `${manifest}.gpg`) name = 'SHA256SUMS.gpg';
    // The release key's signature, which releases from before it lack.
    else if (name === `${manifest}.sig`) name = 'SHA256SUMS.sig';
    // aarch64's manifest, in an older release.
    else if (name.startsWith('SHA256SUMS')) continue;
    else {
      const part = name.match(/^(.+)\.part-[0-9]+$/);
      if (part) name = part[1];
    }
    if (!files.has(name)) files.set(name, []);
    files.get(name).push(asset);
  }
  if (!files.has('SHA256SUMS') || !files.has('SHA256SUMS.gpg')) return null;
  const lines = [...files].sort(([a], [b]) => byText(a, b)).map(([name, assets]) => {
    // .part-00 before .part-01: same width, so text order is number order.
    assets.sort((a, b) => byText(a.name, b.name));
    const size = assets.reduce((sum, a) => sum + a.size, 0);
    return [name, size, ...assets.map((a) => a.browser_download_url)].join(' ');
  });
  return `${lines.join('\n')}\n`;
}

// The hash GitHub has of each asset, by its URL (release-attestation.js).
const digests = (release) =>
  Object.fromEntries(release.assets.map((a) => [a.browser_download_url, a.digest]));

// Each channel's newest release with an index, newest first as the API lists
// them.
function pick(releases) {
  const out = {};
  for (const release of releases) {
    const name = channel(release);
    if (!name) continue;
    const key = `${name}/${ARCH}`;
    if (out[key]) continue;
    const text = index(release);
    if (text) out[key] = { tag: release.tag_name, text, digests: digests(release) };
  }
  return out;
}

// Each channel's pick; empty without GITHUB_REPOSITORY.
async function picked() {
  const repository = process.env.GITHUB_REPOSITORY;
  if (!repository || process.env.DOCS_OFFLINE) return {};
  return pick(await releases(repository));
}

// GitHub's API, and what a question to it carries.
function github() {
  const headers = { accept: 'application/vnd.github+json' };
  if (process.env.GITHUB_TOKEN) headers.authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  return { api: process.env.GITHUB_API_URL || 'https://api.github.com', headers };
}

// Every release, newest first, a page at a time. Nightlies come several a
// day, so a yearly release is soon hundreds of releases down the list; the
// pages stop once every channel has its pick.
async function releases(repository) {
  const { api, headers } = github();
  const all = [];
  for (let page = 1; ; page++) {
    const url = `${api}/repos/${repository}/releases?per_page=100&page=${page}`;
    const response = await fetch(url, { headers });
    if (!response.ok) throw new Error(`release-index: ${repository}'s releases: ${response.status}`);
    const batch = await response.json();
    all.push(...batch);
    if (batch.length < 100) return all;
    if (Object.keys(pick(all)).length === CHANNELS.length) return all;
  }
}

module.exports = () => ({
  name: 'release-index',
  async postBuild({ outDir }) {
    for (const [key, { tag, text }] of Object.entries(await picked())) {
      const dir = path.join(outDir, 'updates', key);
      await fs.mkdir(dir, { recursive: true });
      await fs.writeFile(path.join(dir, 'index'), text);
      console.log(`release-index: ${key} is ${tag}`);
    }
    const newest = process.env.RELEASES_NEWEST;
    if (newest) await fs.cp(newest, path.join(outDir, 'updates'), { recursive: true });
  },
});

module.exports.pick = pick;
module.exports.index = index;
module.exports.picked = picked;
module.exports.github = github;
module.exports.channel = channel;
module.exports.CHANNELS = CHANNELS;
