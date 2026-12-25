-- Продолжения манги (`docs/manga/recommendations.md`): прямые связи «следующая часть» Shikimori. Хранится номер у источника, а не тайтл: продолжения
-- может ещё не быть в каталоге. `asked_at` — когда воркер последний раз запрашивал его, чтобы не просить ненайденное каждую минуту.
create table if not exists catalog.manga_sequels (
    title_id         bigint      not null references catalog.titles (id) on delete cascade,
    next_external_id text        not null,
    asked_at         timestamptz,
    primary key (title_id, next_external_id)
);
create index if not exists manga_sequels_next_idx on catalog.manga_sequels (next_external_id);

-- пары «часть → следующая часть», где обе есть в каталоге
create or replace view catalog.v_manga_sequels as
select s.title_id, x.title_id as next_id
from catalog.manga_sequels s
join catalog.title_external_ids x
  on x.provider = 'shikimori' and x.media_type = 'manga' and x.external_id = s.next_external_id
where x.title_id <> s.title_id;
