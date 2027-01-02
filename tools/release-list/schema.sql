-- The list of signed releases, in its own Neon project and read through
-- Neon's Data API (docs/releases.md, "The list of signed releases").
-- tools/release-list adds to it. Run this in an empty database whose Data API
-- takes tokens from Neon Auth and from GitHub Actions.

create table releases (
  tag text primary key check (tag ~ '^[a-z]+-[0-9]{8}T[0-9]{4}$'),
  channel text not null generated always as (split_part(tag, '-', 1)) stored,
  version text not null check (version ~ '^[0-9]{8}\.[0-9]{6}$'),
  published_at timestamptz not null,
  -- [{"name": ..., "size": ..., "addresses": [...]}], a split file's parts in
  -- order. Without the release key's signature it is no signed release.
  files jsonb not null check (
    jsonb_typeof(files) = 'array'
    and jsonb_path_query_array(files, '$[*].name') ?& array['SHA256SUMS', 'SHA256SUMS.gpg', 'SHA256SUMS.sig']
  )
);

create index releases_newest on releases (channel, version desc);

-- Neon creates the role. A request with Neon Auth's anonymous token runs as
-- it, and so does one with a GitHub token, which names no role of its own.
-- Nobody is granted an update or a removal: a release is never edited.
grant usage on schema public to anonymous;
grant select, insert on releases to anonymous;
alter table releases enable row level security;

create policy "anyone reads" on releases for select to anonymous using (true);

-- Only a run of publish.yml adds, on main or a nightly's tag. GitHub signs who
-- asks, so no password is kept anywhere. The id is losos-project/desktop's and
-- stays when a repository is renamed.
create policy "the publish job adds" on releases for insert to anonymous with check (
  (select auth.session() ->> 'iss') = 'https://token.actions.githubusercontent.com'
  and (select auth.session() ->> 'repository_id') = '1375977113'
  and (select auth.session() ->> 'ref') ~ '^refs/(heads/main|tags/nightly-[0-9]{8}T[0-9]{4})$'
  and (select auth.session() ->> 'job_workflow_ref') like '%/.github/workflows/publish.yml@refs/%'
);
