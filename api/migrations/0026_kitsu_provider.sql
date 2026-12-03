-- Kitsu — источник публичных списков пользователей для импорта (каталог, поиск и расписание Kitsu не используются).
-- Реестр источников расширяется строкой: на неё ссылается diary.import_jobs.source. Идемпотентно и мгновенно.
insert into catalog.providers (code, name) values ('kitsu', 'Kitsu') on conflict (code) do nothing;
