-- The tables lib/neon.ts uses (docs/pings.md). First the counts, a row for each
-- day and month. The proxy's role may not delete from it.
create table counts (
  name text primary key,
  people integer not null,
  -- The HyperLogLog, cleared after `until`; `people` stays.
  sketch text,
  until timestamptz not null,
  saved timestamptz not null default now()
);

-- The key lib/signer.ts signs tokens with, which the proxy makes when there is
-- none. It may read and add a key here, and neither change nor delete one.
create table keys (
  name text primary key,
  secret text not null,
  made timestamptz not null default now()
);
