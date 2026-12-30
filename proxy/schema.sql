-- The table lib/neon.ts keeps the counts in, one row for each day and month
-- (docs/choice-screens.md). The proxy's role may not delete from it.
create table counts (
  name text primary key,
  people integer not null,
  -- The HyperLogLog, cleared after `until`; `people` stays.
  sketch text,
  until timestamptz not null,
  saved timestamptz not null default now()
);
