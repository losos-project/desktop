// The proxy's settings, from the environment it runs in.

// The settings the handler reads: GHCR_REPOSITORY (owner/name, the
// namespace every artifact lives under) and optionally GHCR_TOKEN and
// GHCR_USERNAME. For /ping, a Redis REST endpoint and its token, under the
// names Vercel's Upstash integration sets (KV_* for stores made as Vercel
// KV); without one, pings are answered but not counted. CHOICE_SCREENS
// (on, off or auto), CHOICE_SCREENS_AT (monthly active EU users) and
// CHOICE_SCREENS_DAILY_AT (daily EU pings, by distinct user) are read by
// src/lib.rs's `policy`.
export interface Env {
  GHCR_REPOSITORY?: string;
  GHCR_TOKEN?: string;
  GHCR_USERNAME?: string;
  KV_REST_API_URL?: string;
  KV_REST_API_TOKEN?: string;
  UPSTASH_REDIS_REST_URL?: string;
  UPSTASH_REDIS_REST_TOKEN?: string;
  CHOICE_SCREENS?: string;
  CHOICE_SCREENS_AT?: string;
  CHOICE_SCREENS_DAILY_AT?: string;
  /** A secret the ids are keyed with before they are counted. */
  PING_KEY?: string;
}

// Each is named, as the edge runtime wants; the type has the compiler refuse
// a setting that Env has and this leaves out.
export function settings(): Env {
  return {
    GHCR_REPOSITORY: process.env.GHCR_REPOSITORY,
    GHCR_TOKEN: process.env.GHCR_TOKEN,
    GHCR_USERNAME: process.env.GHCR_USERNAME,
    KV_REST_API_URL: process.env.KV_REST_API_URL,
    KV_REST_API_TOKEN: process.env.KV_REST_API_TOKEN,
    UPSTASH_REDIS_REST_URL: process.env.UPSTASH_REDIS_REST_URL,
    UPSTASH_REDIS_REST_TOKEN: process.env.UPSTASH_REDIS_REST_TOKEN,
    CHOICE_SCREENS: process.env.CHOICE_SCREENS,
    CHOICE_SCREENS_AT: process.env.CHOICE_SCREENS_AT,
    CHOICE_SCREENS_DAILY_AT: process.env.CHOICE_SCREENS_DAILY_AT,
    PING_KEY: process.env.PING_KEY,
  } satisfies Record<keyof Env, string | undefined>;
}
