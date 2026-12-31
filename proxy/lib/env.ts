// The proxy's settings, from the environment it runs in.

// The settings the handler reads: GHCR_REPOSITORY (owner/name, the
// namespace every artifact lives under) and optionally GHCR_TOKEN and
// GHCR_USERNAME. For /ping, DATABASE_URL, the postgresql:// address of the
// Neon database the counts stay in, and REDIS_URL, the redis:// address of the
// cache in front of it; without either, a restart loses the counts. The key
// that tokens are signed with is in the database too, so without one nothing
// is counted at all.
export interface Env {
  GHCR_REPOSITORY?: string;
  GHCR_TOKEN?: string;
  GHCR_USERNAME?: string;
  DATABASE_URL?: string;
  REDIS_URL?: string;
}

// The type has the compiler refuse a setting that Env has and this leaves out.
export function settings(): Env {
  return {
    GHCR_REPOSITORY: process.env.GHCR_REPOSITORY,
    GHCR_TOKEN: process.env.GHCR_TOKEN,
    GHCR_USERNAME: process.env.GHCR_USERNAME,
    DATABASE_URL: process.env.DATABASE_URL,
    REDIS_URL: process.env.REDIS_URL,
  } satisfies Record<keyof Env, string | undefined>;
}
