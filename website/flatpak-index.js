// Writes the LosOS Flatpak remote into the published site
// (docs/flatpak-remote.md): flatpak/<channel>/index/static, the list of
// images that an OCI remote's client asks for, for each update channel, and
// flatpak/signatures/, their signatures where the client looks for them. The
// images themselves stay on GHCR, which the list names as the registry, so
// nothing has to be hosted.
//
// Each image's labels are the ones `flatpak build-bundle --oci` gave it. Its
// signature is an image of its own, tagged with the digest it signs
// (nixos/pkgs/flatpak/publish-script.nix). An image without one is left out,
// as installing it would fail. Nothing here is trusted: Flatpak checks the
// signature with the key the remote was added with.
//
// Written when the site is built, and flatpak-index.yml builds the site again
// once GHCR has something newer: `node flatpak-index.js SITE` prints whether
// it does. As release-index.js, not for a local or offline build.

const fs = require('node:fs/promises');
const path = require('node:path');

const { CHANNELS } = require('./release-index.js');

const REGISTRY = 'https://ghcr.io';
// The runtime from this repository, and derisk with its apps.
const REPOSITORIES = ['losos-project/desktop/flatpak', 'losos-project/derisk/flatpak'];
const ARCH = { tag: '-x86_64', oci: 'amd64' };
const TYPES = [
  'application/vnd.oci.image.manifest.v1+json',
  'application/vnd.docker.distribution.manifest.v2+json',
].join(', ');

// One repository of a registry, read as anyone can read it.
class Repository {
  constructor(name, registry) {
    this.name = name;
    this.registry = registry;
  }

  // Null for what is not there, or not public.
  async get(what, headers = {}) {
    this.auth ??= await this.token();
    const url = new URL(what, `${this.registry}/v2/${this.name}/`);
    const response = await fetch(url, { headers: { ...this.auth, ...headers } });
    if ([401, 403, 404].includes(response.status)) return null;
    if (!response.ok) throw new Error(`flatpak-index: ${url}: ${response.status}`);
    return response;
  }

  async token() {
    const url = `${this.registry}/token?scope=repository:${this.name}:pull`;
    const response = await fetch(url);
    return response.ok ? { authorization: `Bearer ${(await response.json()).token}` } : {};
  }

  async tags() {
    const all = [];
    for (let next = 'tags/list?n=1000'; next; ) {
      const response = await this.get(next);
      if (!response) return all;
      all.push(...((await response.json()).tags ?? []));
      next = response.headers.get('link')?.match(/<([^>]+)>; *rel="next"/)?.[1];
    }
    return all;
  }

  async manifest(tag) {
    const response = await this.get(`manifests/${tag}`, { accept: TYPES });
    if (!response) return null;
    const bytes = new Uint8Array(await response.arrayBuffer());
    const hash = Buffer.from(await crypto.subtle.digest('SHA-256', bytes)).toString('hex');
    return { hash, body: JSON.parse(Buffer.from(bytes).toString()) };
  }

  // An image as the index lists it, with its signature, or null.
  async image(tag) {
    const { hash, body } = await this.manifest(tag);
    const config = await (await this.get(`blobs/${body.config.digest}`)).json();
    const labels = config.config?.Labels ?? {};
    const signed = await this.manifest(`sha256-${hash}.sig`);
    if (!labels['org.flatpak.ref'] || !signed) {
      console.warn(`flatpak-index: ${this.name}:${tag} has no ${signed ? 'ref' : 'signature'}`);
      return null;
    }
    const signature = await this.get(`blobs/${signed.body.layers[0].digest}`);
    return {
      signature: {
        path: `${this.name}@sha256=${hash}/signature-1`,
        bytes: Buffer.from(await signature.arrayBuffer()),
      },
      entry: {
        Tags: [tag],
        Digest: `sha256:${hash}`,
        MediaType: body.mediaType ?? 'application/vnd.oci.image.manifest.v1+json',
        OS: 'linux',
        Architecture: ARCH.oci,
        Labels: labels,
      },
    };
  }
}

// Whether a channel has an image. derisk's apps have one for each channel, with
// the channel's name before the app's in the tag. The runtimes are the same in
// all of them, and so is an app whose tag starts with its own ID, as Danube's.
const has = (channel, { Tags, Labels }) => {
  const [kind, id] = Labels['org.flatpak.ref'].split('/');
  return kind === 'runtime' || [channel, id].some((name) => Tags[0].startsWith(`${name}-`));
};

// Each channel's index, and the signatures of the images in them.
async function remote(repositories = REPOSITORIES, registry = REGISTRY) {
  const all = [];
  const signatures = [];
  for (const Name of repositories) {
    const repository = new Repository(Name, registry);
    const tags = (await repository.tags()).filter((tag) => tag.endsWith(ARCH.tag));
    const images = (await Promise.all(tags.map((tag) => repository.image(tag)))).filter(Boolean);
    all.push({ Name, Images: images.map((image) => image.entry) });
    signatures.push(...images.map((image) => image.signature));
  }
  const index = (channel) => ({
    Registry: `${registry}/`,
    Results: all
      .map(({ Name, Images }) => ({ Name, Images: Images.filter((image) => has(channel, image)) }))
      .filter(({ Images }) => Images.length > 0),
  });
  return { indexes: new Map(CHANNELS.map((channel) => [channel, index(channel)])), signatures };
}

async function write(dir, { indexes, signatures }) {
  for (const [channel, index] of indexes) {
    await fs.mkdir(path.join(dir, channel, 'index'), { recursive: true });
    await fs.writeFile(path.join(dir, channel, 'index', 'static'), JSON.stringify(index));
  }
  for (const { path: name, bytes } of signatures) {
    const file = path.join(dir, 'signatures', name);
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, bytes);
  }
  console.log(`flatpak-index: ${signatures.length} images`);
}

// What tells one state of the remote from another.
const digests = (index) =>
  index.Results.flatMap((result) => result.Images.map((image) => image.Digest)).sort().join();

// Whether the site lists other images in a channel than the registry has.
async function outdated(site, { indexes }) {
  const differs = async ([channel, index]) => {
    const response = await fetch(`${site}/flatpak/${channel}/index/static`);
    if (!response.ok && response.status !== 404) throw new Error(`${site}: ${response.status}`);
    return !response.ok || digests(await response.json()) !== digests(index);
  };
  return (await Promise.all([...indexes].map(differs))).includes(true);
}

module.exports = () => ({
  name: 'flatpak-index',
  async postBuild({ outDir }) {
    if (!process.env.GITHUB_REPOSITORY || process.env.DOCS_OFFLINE) return;
    await write(path.join(outDir, 'flatpak'), await remote());
  },
});

module.exports.remote = remote;
module.exports.write = write;
module.exports.outdated = outdated;

if (require.main === module) {
  remote().then((found) => outdated(process.argv[2], found)).then(console.log);
}
