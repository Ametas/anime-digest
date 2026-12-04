-- Импорт из файла: «источник» задач, чей список загружен пользователем (MyAnimeList XML и совместимые). Реестр источников расширяется
-- строкой: на неё ссылается diary.import_jobs.source. Идемпотентно и мгновенно.
insert into catalog.providers (code, name) values ('file', 'Файл') on conflict (code) do nothing;
