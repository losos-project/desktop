// The proxy's settings, from the environment it runs in.

// The settings the handler reads: GHCR_REPOSITORY (owner/name, the
// namespace every artifact lives under) and optionally GHCR_TOKEN and
// GHCR_USERNAME. For /ping, DATABASE_URL, the postgresql:// address of the
// Neon database the counts stay in, and REDIS_URL, the redis:// address of the
// cache in front of it; without either, a restart loses the counts.
// CHOICE_SCREENS (on, off or auto), CHOICE_SCREENS_AT (monthly active EU users) and
// CHOICE_SCREENS_DAILY_AT (daily EU pings, by distinct user) are read by
// src/lib.rs's `policy`.
export interface Env {
  GHCR_REPOSITORY?: string;
  GHCR_TOKEN?: string;
  GHCR_USERNAME?: string;
  DATABASE_URL?: string;
  REDIS_URL?: string;
  CHOICE_SCREENS?: string;
  CHOICE_SCREENS_AT?: string;
  CHOICE_SCREENS_DAILY_AT?: string;
  /** A secret the ids are keyed with before they are counted. */
  PING_KEY?: string;
}

// The type has the compiler refuse a setting that Env has and this leaves out.
export function settings(): Env {
  return {
    GHCR_REPOSITORY: process.env.GHCR_REPOSITORY,
    GHCR_TOKEN: process.env.GHCR_TOKEN,
    GHCR_USERNAME: process.env.GHCR_USERNAME,
    DATABASE_URL: process.env.DATABASE_URL,
    REDIS_URL: process.env.REDIS_URL,
    CHOICE_SCREENS: process.env.CHOICE_SCREENS,
    CHOICE_SCREENS_AT: process.env.CHOICE_SCREENS_AT,
    CHOICE_SCREENS_DAILY_AT: process.env.CHOICE_SCREENS_DAILY_AT,
    PING_KEY: process.env.PING_KEY,
  } satisfies Record<keyof Env, string | undefined>;
}
