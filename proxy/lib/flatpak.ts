// The Flatpak remote the proxy serves at /flatpak/: an OCI remote
// (`oci+https://…/flatpak/`) whose index and registry are built from the
// images CI pushes to GHCR — the patched Platform runtime and every app
// (src/flatpak.rs lists them, in the desktop's and derisk's packages).
//
// flatpak asks for /flatpak/index/static?architecture=… and reads a list
// of images, each with the labels `flatpak build-bundle --oci` put in
// its config (`org.flatpak.ref`, the metadata, and so on) and the digest
// to fetch it by from the registry the index names, which is this proxy
// again. A manifest or blob is then asked for by that digest, from
// whichever of the two packages holds it, so a Flatpak install never
// meets GHCR's token exchange.
import type { Env } from "./env.ts";
import { MANIFEST, MANIFESTS, REGISTRY, sha256, token } from "./ghcr.ts";
import type { Fetch } from "./handler.ts";

function text(status: number, body: string | null, cacheControl: string): Response {
  return new Response(body, {
    status,
    headers: { "content-type": "text/plain; charset=utf-8", "cache-control": cacheControl },
  });
}

async function bearer(fetchImpl: Fetch, repository: string, env: Env): Promise<Record<string, string>> {
  return { authorization: `Bearer ${await token(fetchImpl, repository, env)}` };
}

// The index: one Result per ref the labels name (the runtime is its own,
// each app is its own), its images listed under the architecture flatpak
// asked for. An image CI has not pushed yet is simply not listed.
export async function flatpakIndex(
  plan: string,
  url: URL,
  fetchImpl: Fetch,
  env: Env,
  head: boolean,
): Promise<Response> {
  const images = plan.split(" ").slice(2);
  const wanted = url.searchParams.get("architecture");
  const found = new Map<string, Record<string, unknown>[]>();
  for (const image of images) {
    const [repository, tag, architecture] = image.split(":");
    if (wanted && wanted !== architecture) continue;
    let auth: Record<string, string>;
    try {
      auth = await bearer(fetchImpl, repository, env);
    } catch (error) {
      return text(502, head ? null : `${(error as Error).message}\n`, "no-store");
    }
    const manifest = await fetchImpl(`${REGISTRY}/v2/${repository}/manifests/${tag}`, {
      headers: { ...auth, accept: MANIFESTS },
    });
    if (manifest.status === 404) continue;
    if (!manifest.ok) return text(502, head ? null : `manifest: ${manifest.status}\n`, "no-store");
    // The digest of the bytes as served, which is what the registry
    // answers to, rather than any header's word for it.
    const bytes = await manifest.arrayBuffer();
    const digest = await sha256(bytes);
    const stored = JSON.parse(new TextDecoder().decode(bytes)) as {
      mediaType?: string;
      config?: { digest?: string };
    };
    const configDigest = stored.config?.digest || "";
    if (!/^sha256:[0-9a-f]{64}$/.test(configDigest)) {
      return text(502, head ? null : `${tag} has no config\n`, "no-store");
    }
    const config = await fetchImpl(`${REGISTRY}/v2/${repository}/blobs/${configDigest}`, {
      headers: auth,
    });
    if (!config.ok) return text(502, head ? null : `config: ${config.status}\n`, "no-store");
    const labels = ((await config.json()) as { config?: { Labels?: Record<string, string> } })
      .config?.Labels;
    if (!labels || !labels["org.flatpak.ref"]) continue;
    const appName = labels["org.flatpak.ref"].split("/")[1];
    const entry = {
      Tags: ["latest"],
      Digest: digest,
      MediaType: stored.mediaType || MANIFEST,
      OS: "linux",
      Architecture: architecture,
      Labels: labels,
    };
    found.set(appName, [...(found.get(appName) || []), entry]);
  }
  const index = {
    Registry: `${url.origin}/flatpak/`,
    Results: [...found.entries()].map(([n, Images]) => ({ Name: n, Images })),
  };
  return new Response(head ? null : JSON.stringify(index), {
    headers: { "content-type": "application/json", "cache-control": "public, max-age=60" },
  });
}

// A manifest or blob of one of the index's images, by digest: the
// registry half of the remote. A digest names its bytes, so either is
// cached for good; a blob is a redirect to GHCR's storage, as a NAR is.
export async function registryObject(
  plan: string,
  fetchImpl: Fetch,
  env: Env,
  head: boolean,
): Promise<Response> {
  const [, what, digest, repositories] = plan.split(" ");
  for (const repository of repositories.split(",")) {
    let auth: Record<string, string>;
    try {
      auth = await bearer(fetchImpl, repository, env);
    } catch (error) {
      return text(502, head ? null : `${(error as Error).message}\n`, "no-store");
    }
    const objectUrl = `${REGISTRY}/v2/${repository}/${what}/${digest}`;
    if (what === "manifests") {
      const manifest = await fetchImpl(objectUrl, { headers: { ...auth, accept: MANIFESTS } });
      if (manifest.status === 404) continue;
      if (!manifest.ok) return text(502, head ? null : `manifest: ${manifest.status}\n`, "no-store");
      const bytes = await manifest.arrayBuffer();
      if ((await sha256(bytes)) !== digest) {
        return text(502, head ? null : "the manifest does not match its digest\n", "no-store");
      }
      return new Response(head ? null : bytes, {
        headers: {
          "content-type": manifest.headers.get("content-type") || MANIFEST,
          "cache-control": "public, max-age=86400",
        },
      });
    }
    // Blobs: hand GHCR's redirect on, so the bytes never pass through.
    const blob = await fetchImpl(objectUrl, { headers: auth, redirect: "manual" });
    if (blob.status === 404) continue;
    const location = blob.headers.get("location");
    if (blob.status >= 300 && blob.status < 400 && location) {
      return new Response(null, {
        status: 302,
        headers: { location, "cache-control": "no-store" },
      });
    }
    if (blob.ok) {
      return new Response(head ? null : blob.body, {
        headers: { "content-type": "application/octet-stream", "cache-control": "public, max-age=86400" },
      });
    }
    return text(502, head ? null : `blob: ${blob.status}\n`, "no-store");
  }
  return text(404, head ? null : "not in either package\n", "public, max-age=60");
}
