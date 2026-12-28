-- Ключ IndexNow: им сайт подтверждает поисковикам, что адреса присылает он сам. Не секрет: ключ открыто лежит на /indexnow.txt.
create table if not exists catalog.index_now_key (
    id smallint primary key default 1 constraint index_now_key_single_check check (id = 1),
    key text not null default replace(gen_random_uuid()::text, '-', '')
);
insert into catalog.index_now_key (id) values (1) on conflict do nothing;

-- О каких страницах тайтлов поисковикам уже сообщили; fingerprint — отпечаток видимого содержимого страницы. Изменился — сообщаем снова.
create table if not exists catalog.index_now_pages (
    title_id bigint primary key references catalog.titles (id) on delete cascade,
    fingerprint text not null,
    sent_at timestamptz not null default now()
);
