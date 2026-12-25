-- Манга в каталоге и дневнике (docs/manga/README.md, решения владельца от 25.12.2026). Манхва, маньхуа и ранобэ хранятся как media_type = 'manga'
-- с разным kind: у источника (Shikimori) это один список с общей нумерацией.

-- Главы и тома: сколько их всего. У выходящих источник числа не знает, тогда пусто. Серии (episodes_*) у манги не заполняются.
alter table catalog.titles
    add column if not exists chapters_total integer constraint titles_chapters_total_check check (chapters_total > 0),
    add column if not exists volumes_total  integer constraint titles_volumes_total_check check (volumes_total > 0);

-- У манги ещё два состояния: «приостановлена» и «прекращена».
alter table catalog.titles drop constraint if exists titles_release_status_check;
alter table catalog.titles add constraint titles_release_status_check
    check (release_status in ('anons', 'ongoing', 'released', 'paused', 'discontinued'));

-- progress у манги считает главы, тома отмечаются отдельно: точного соответствия «том — главы» источники не дают.
alter table diary.entries
    add column if not exists progress_volumes integer not null default 0
        constraint entries_progress_volumes_check check (progress_volumes >= 0);

alter table diary.events drop constraint if exists events_kind_check;
alter table diary.events add constraint events_kind_check
    check (kind in ('added', 'status', 'progress', 'volumes', 'rating', 'note', 'removed'));

-- Свой лимит записей: манга не занимает место аниме (решение владельца: 500 на Free).
insert into billing.features (key, bot_code, kind, description) values
    ('diary.max_manga_entries', 'diary', 'limit', 'Максимум записей манги в дневнике')
on conflict (key) do nothing;
insert into billing.plan_features (plan_code, feature_key, enabled, int_limit) values
    ('free', 'diary.max_manga_entries', true, 500),
    ('pro',  'diary.max_manga_entries', true, null)
on conflict (plan_code, feature_key) do nothing;
