-- Внешний вид сайта для всех пользователей: праздничное оформление, сезон и сезонные эффекты. Одна строка (singleton); меняет администратор
-- через `PUT /v1/admin/site/appearance`, сайт читает `GET /v1/site/appearance`. Личные выборы пользователя (тема, свой сезон, свои эффекты)
-- живут на его устройстве и здесь не хранятся. Допустимые праздники проверяет API (список растёт без миграций), сезон — CHECK.
-- Идемпотентно.
create table if not exists hub.site_appearance (
    singleton  boolean     primary key default true constraint site_appearance_singleton check (singleton),
    holiday    text        not null default 'auto',
    season     text        not null default 'auto'
               constraint site_appearance_season_check check (season in ('auto', 'winter', 'spring', 'summer', 'autumn')),
    fx         boolean     not null default true,
    updated_at timestamptz not null default now(),
    updated_by text
);
insert into hub.site_appearance (singleton) values (true) on conflict do nothing;
