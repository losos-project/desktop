// GHCR as the proxy's clients see it: a pull token for one repository,
// and the digest of a manifest's bytes as served.
import type { Env } from "./env.ts";
import type { Fetch } from "./handler.ts";

export const REGISTRY = "https://ghcr.io";
export const MANIFEST = "application/vnd.oci.image.manifest.v1+json";
// The media types a Flatpak OCI image's manifest can come in: what
// `flatpak build-bundle --oci` writes, and what a copy to GHCR may turn
// it into.
export const MANIFESTS = [MANIFEST, "application/vnd.docker.distribution.manifest.v2+json"].join(", ");

// A pull token for one repository. Anonymous for a public package; with
// GHCR_TOKEN (a token with read:packages) for a private one. GHCR pairs a
// personal access token with its owner's login, so GHCR_USERNAME names it.
// `token` serves for a GitHub Actions token, and is the default.
export async function token(fetchImpl: Fetch, repository: string, env: Env): Promise<string> {
  const url = `${REGISTRY}/token?service=ghcr.io&scope=repository:${repository}:pull`;
  const headers: Record<string, string> = {};
  if (env.GHCR_TOKEN) {
    const user = env.GHCR_USERNAME || "token";
    headers.authorization = `Basic ${btoa(`${user}:${env.GHCR_TOKEN}`)}`;
  }
  const response = await fetchImpl(url, { headers });
  if (!response.ok) throw new Error(`token: ${response.status}`);
  return ((await response.json()) as { token: string }).token;
}

export async function sha256(bytes: ArrayBuffer): Promise<string> {
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return `sha256:${Array.from(hash, (b) => b.toString(16).padStart(2, "0")).join("")}`;
}
