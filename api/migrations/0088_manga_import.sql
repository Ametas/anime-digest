-- Импорт списка манги (docs/manga/README.md): раздел у задачи и прочитанные тома у строки. Номера аниме и манги у источника пересекаются, поэтому одна
-- задача переносит один раздел; `progress` у манги — главы.
alter table diary.import_jobs add column if not exists media_type text not null default 'anime'
    constraint import_jobs_media_type_check check (media_type in ('anime', 'manga'));
alter table diary.import_items add column if not exists progress_volumes integer not null default 0
    constraint import_items_progress_volumes_check check (progress_volumes >= 0);
