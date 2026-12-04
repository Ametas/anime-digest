-- YummyAnime — источник публичных списков пользователей для импорта (каталог, поиск и расписание сайта не используются).
-- Реестр источников расширяется строкой: на неё ссылается diary.import_jobs.source. Идемпотентно и мгновенно.
insert into catalog.providers (code, name) values ('yummyanime', 'YummyAnime') on conflict (code) do nothing;
