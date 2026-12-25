-- Связь аниме с мангой (`docs/manga/anime-link.md`): по какой манге, манхве или ранобэ оно снято и до какой главы её рассказало.
-- Хранится номер у Shikimori, а не тайтл: первоисточника может ещё не быть в каталоге, тогда воркер его запросит. `asked_at` — когда запрашивал.
create table if not exists catalog.anime_sources (
    title_id           bigint      not null references catalog.titles (id) on delete cascade,
    source_external_id text        not null,
    asked_at           timestamptz,
    primary key (title_id, source_external_id)
);
create index if not exists anime_sources_source_idx on catalog.anime_sources (source_external_id);

create or replace view catalog.v_anime_sources as
select s.title_id as anime_id, x.title_id as manga_id
from catalog.anime_sources s
join catalog.title_external_ids x
  on x.provider = 'shikimori' and x.media_type = 'manga' and x.external_id = s.source_external_id;

-- Откуда сюжет аниме, как у Shikimori (`manga`, `light_novel`, `original`, ...): у оригинального аниме манга вторична, и «читать дальше» не о чем.
alter table catalog.titles add column if not exists origin text;

-- Заметки MangaUpdates о главах, которые рассказало аниме, дословно: сезоны по тайтлам разбирает API при показе, правило можно менять без новых запросов.
create table if not exists catalog.anime_coverage (
    title_id       bigint      primary key references catalog.titles (id) on delete cascade,
    starts         text        not null default '',
    ends           text        not null default '',
    latest_chapter integer     check (latest_chapter > 0),
    checked_at     timestamptz not null default now()
);
