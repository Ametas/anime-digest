-- Ссылка «где смотрел» у записи дневника и проверка сайтов модераторами.
-- `diary.watch_links` — одна ссылка на пару «пользователь × тайтл»; сохраняется сразу, проверка не блокирует сохранение.
-- `diary.watch_sites` — вердикт по сайту (хосту): `pending` → `approved`/`rejected`. Один вердикт действует для всех ссылок на этот хост.
-- Ссылка живёт вместе с записью дневника (каскад). Правила разбора адреса и выдачи ссылки — в слое сервисов API. Идемпотентно.
create table if not exists diary.watch_sites (
    id           bigint generated always as identity primary key,
    host         text        not null,
    status       text        not null default 'pending'
                 constraint watch_sites_status_check check (status in ('pending', 'approved', 'rejected')),
    -- первая ссылка на сайт: что показать модератору
    sample_url   text        not null,
    decided_by   bigint,
    decided_at   timestamptz,
    created_at   timestamptz not null default now(),
    constraint watch_sites_host_key unique (host)
);

create table if not exists diary.watch_links (
    id         bigint generated always as identity primary key,
    user_id    bigint      not null,
    title_id   bigint      not null,
    site_id    bigint      not null references diary.watch_sites (id) on delete restrict,
    url        text        not null constraint watch_links_url_check check (char_length(url) <= 500),
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    constraint watch_links_key unique (user_id, title_id),
    constraint watch_links_entry_fk foreign key (user_id, title_id)
        references diary.entries (user_id, title_id) on delete cascade
);
create index if not exists watch_links_site_idx on diary.watch_links (site_id);
