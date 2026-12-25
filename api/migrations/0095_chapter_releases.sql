-- Вышедшие главы манги (MangaUpdates, `docs/manga/chapters.md`). Глава — такое же событие выхода, как серия: вид `chapter_en`, `episode` — номер главы.
insert into catalog.providers (code, name) values ('mangaupdates', 'MangaUpdates') on conflict (code) do nothing;

alter table catalog.schedule_events drop constraint if exists schedule_events_kind_check;
alter table catalog.schedule_events
    add constraint schedule_events_kind_check check (kind in ('air_jp', 'dub_ru', 'sub_ru', 'chapter_en')) not valid;
alter table catalog.schedule_events validate constraint schedule_events_kind_check;

-- Когда искали серию источника по названию и когда загружали прошлые главы: чтобы не повторять то и другое каждый прогон.
create table if not exists catalog.chapter_lookups (
    title_id    bigint      primary key references catalog.titles (id) on delete cascade,
    searched_at timestamptz,
    history_at  timestamptz
);
