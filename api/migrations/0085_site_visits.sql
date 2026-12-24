-- Своя аналитика посещений сайта (docs/analytics.md, решение владельца 24.12.2026).
-- Визит принадлежит либо пользователю, либо гостю со случайным номером из cookie: оба сразу запрещены, гостя с аккаунтом не связываем.
-- IP-адрес и строку браузера не храним, только страну и семейство программ. Срок хранения и правила — в API (`services::visits`).
create table if not exists hub.site_visits (
    id         bigint      generated always as identity primary key,
    user_id    bigint      references hub.users (id) on delete cascade,
    guest      uuid,
    started_at timestamptz not null default now(),
    last_at    timestamptz not null default now(),
    -- до этого визита уже были другие (в пределах срока хранения)
    repeated   boolean     not null default false,
    source     text        not null check (source in ('direct', 'search', 'ai', 'social', 'telegram', 'channel', 'bot', 'campaign', 'login', 'site')),
    -- только имя сайта, без пути и запроса
    referrer   text        not null default '' check (length(referrer) <= 100),
    tag        text        not null default '' check (length(tag) <= 40),
    country    text        check (country ~ '^[A-Z]{2}$'),
    device     text        not null check (device in ('phone', 'tablet', 'desktop')),
    browser    text        not null check (length(browser) <= 20),
    os         text        not null check (length(os) <= 20),
    entry_page text        not null check (length(entry_page) <= 40),
    exit_page  text        not null check (length(exit_page) <= 40),
    views      integer     not null default 0 check (views >= 0),
    actions    integer     not null default 0 check (actions >= 0),
    seconds    integer     not null default 0 check (seconds >= 0),
    constraint site_visits_one_owner check ((user_id is null) <> (guest is null))
);
create index if not exists site_visits_started on hub.site_visits (started_at);
create index if not exists site_visits_last on hub.site_visits (last_at desc);
create index if not exists site_visits_user on hub.site_visits (user_id, last_at desc) where user_id is not null;
create index if not exists site_visits_guest on hub.site_visits (guest, last_at desc) where guest is not null;

-- Что было внутри визита: просмотр страницы или действие. Поисковые запросы и переписку сюда не пишем.
create table if not exists hub.site_hits (
    id       bigint      generated always as identity primary key,
    visit_id bigint      not null references hub.site_visits (id) on delete cascade,
    at       timestamptz not null default now(),
    kind     text        not null check (kind in ('view', 'action')),
    -- шаблон страницы (`/anime/:id`) или код действия (`add`)
    name     text        not null check (length(name) <= 40),
    title_id bigint      references catalog.titles (id) on delete set null,
    seconds  integer     not null default 0 check (seconds >= 0)
);
create index if not exists site_hits_visit on hub.site_hits (visit_id, id);
create index if not exists site_hits_title on hub.site_hits (title_id) where title_id is not null;

-- Дневные итоги по московским суткам, хранятся бессрочно: людей в них нет, только счётчики.
create table if not exists hub.site_daily (
    day    date   not null,
    metric text   not null check (length(metric) <= 20),
    key    text   not null check (length(key) <= 100),
    value  bigint not null check (value >= 0),
    primary key (day, metric, key)
);
