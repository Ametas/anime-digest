-- Настройки общие для всех воркеров, токен остаётся только в окружении воркера.
create table if not exists catalog.vibix_settings (
    singleton boolean primary key default true check (singleton),
    enabled boolean not null default true,
    page_size integer not null default 100 check (page_size between 1 and 100),
    interval_secs integer not null default 60 check (interval_secs between 30 and 86400)
);
insert into catalog.vibix_settings default values on conflict do nothing;
