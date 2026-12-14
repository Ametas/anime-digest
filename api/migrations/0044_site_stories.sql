-- Одна публикация для ленты историй и новостей. Слайды меняются атомарно вместе с обложкой.
create table if not exists hub.site_stories (
    slug text primary key,
    revision bigint not null default 1 check (revision > 0),
    status text not null check (status in ('draft', 'published', 'archived')),
    in_news boolean not null,
    title text not null,
    summary text not null,
    slides jsonb not null check (jsonb_typeof(slides) = 'array'),
    published_at timestamptz,
    updated_at timestamptz not null default now(),
    check ((status = 'published') = (published_at is not null))
);
create index if not exists site_stories_feed on hub.site_stories (published_at desc, slug)
    where status = 'published';
