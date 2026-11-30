-- Уведомления о выходе серий (модуль не привязан к дневнику: подписка не требует записи в нём, боты могут быть объединены или разделены).
-- Здесь только данные и целостность; правила (тариф, доступность, лимиты, время) — в сервисном слое API, расписание и рассылка — в воркере.
-- Идемпотентно.
create schema if not exists notify;

-- Подписка пользователя на тайтл. kind — задел под другие виды (сейчас только выход серий).
-- active — следим за расписанием; finishing — тайтл завершён, последнее уведомление отправлено, ждём реакцию (напоминание в remind_at);
-- done — закончено (реакция была, напомнили или реагировать было не на что); cancelled — отписался пользователь.
-- Завершённый тайтл из суточной выборки воркера уходит (выбираются только active), но запись остаётся: по ней видно, что человек не отреагировал.
create table if not exists notify.subscriptions (
    id          bigint generated always as identity primary key,
    user_id     bigint      not null references hub.users (id) on delete cascade,
    title_id    bigint      not null references catalog.titles (id) on delete restrict,
    kind        text        not null default 'release' constraint subscriptions_kind_check check (kind in ('release')),
    state       text        not null default 'active' constraint subscriptions_state_check check (state in ('active', 'finishing', 'done', 'cancelled')),
    -- в уведомление добавляется абзац о русской озвучке, если её время известно (по данным AniLiberty)
    with_dub    boolean     not null default false,
    remind_at   timestamptz,
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now(),
    finished_at timestamptz,
    constraint subscriptions_key unique (user_id, title_id, kind)
);
create index if not exists subscriptions_title_active_idx on notify.subscriptions (title_id) where state = 'active';
create index if not exists subscriptions_remind_idx on notify.subscriptions (remind_at) where state = 'finishing';

-- Одно уведомление на пару «подписка × серия»: по ней рассылка идемпотентна, даже если серию принесли два источника.
-- lead_minutes — за сколько минут до выхода слать (фиксируется при постановке: тариф на тот момент); время выхода берётся из события в момент отправки,
-- поэтому сдвиг расписания не ломает уведомление. acked_at — человек отреагировал (нажал «Перейти в дневник»); ещё реакцией считается прогресс в дневнике
-- (проверяется воркером при напоминании, без привязки к записи дневника).
create table if not exists notify.deliveries (
    id                bigint generated always as identity primary key,
    subscription_id   bigint        not null references notify.subscriptions (id) on delete cascade,
    schedule_event_id bigint        not null references catalog.schedule_events (id) on delete cascade,
    episode           numeric(7, 2) not null constraint deliveries_episode_check check (episode >= 0),
    lead_minutes      int           not null constraint deliveries_lead_check check (lead_minutes between 0 and 180),
    state             text          not null default 'pending' constraint deliveries_state_check check (state in ('pending', 'sent', 'skipped')),
    skip_reason       text,
    created_at        timestamptz   not null default now(),
    sent_at           timestamptz,
    acked_at          timestamptz,
    reminded_at       timestamptz,
    ack_kind          text          constraint deliveries_ack_kind_check check (ack_kind in ('open', 'unsubscribe')),
    constraint deliveries_key unique (subscription_id, episode)
);
create index if not exists deliveries_pending_idx on notify.deliveries (state) where state = 'pending';
create index if not exists deliveries_event_idx on notify.deliveries (schedule_event_id);

-- Время уведомления пользователя: `null` — значение по умолчанию (15 минут). Менять может только тариф с фичей notify.custom_lead.
create table if not exists notify.settings (
    user_id      bigint      primary key references hub.users (id) on delete cascade,
    lead_minutes int         constraint settings_lead_check check (lead_minutes between 0 and 180),
    updated_at   timestamptz not null default now()
);

-- Когда воркер последний раз обновлял тайтл из источника ради подписок (самовосстановление данных без лишних запросов к источникам).
create table if not exists notify.title_checks (
    title_id   bigint      primary key references catalog.titles (id) on delete cascade,
    checked_at timestamptz not null default now()
);

insert into billing.features (key, bot_code, kind, description) values
    ('diary.notify_subscriptions', 'diary', 'limit', 'Подписки на выход серий'),
    ('diary.notify_custom_lead', 'diary', 'flag', 'Свой момент уведомления (от 3 часов до точного времени выхода)')
on conflict (key) do nothing;

insert into billing.plan_features (plan_code, feature_key, enabled, int_limit) values
    -- ЗАГЛУШКА: значения не заданы в ТЗ, решить до запуска. free — 3 подписки, pro — 50.
    ('free', 'diary.notify_subscriptions', true, 3),
    ('pro',  'diary.notify_subscriptions', true, 50),
    ('free', 'diary.notify_custom_lead', false, null),
    ('pro',  'diary.notify_custom_lead', true, null)
on conflict (plan_code, feature_key) do nothing;
