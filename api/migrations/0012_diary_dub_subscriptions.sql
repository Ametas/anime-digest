-- Подписка на выход русской озвучки (модуль «Дневник», схема diary). Пользовательские таблицы удаляются каскадом с пользователем,
-- ссылка на каталог RESTRICT (тайтл, на который есть подписка, удалить нельзя), как у записей дневника.
-- Функция включается флагом DUB_SUBSCRIPTIONS_ENABLED и работает только при допущенном источнике расписания озвучки (AniLiberty);
-- сама схема от флага не зависит. Лимиты и правила — в сервисном слое API (не в триггерах); здесь только данные и ограничения целостности.

create table if not exists diary.dub_subscriptions (
    id         bigint generated always as identity primary key,
    user_id    bigint      not null references hub.users (id) on delete cascade,
    title_id   bigint      not null references catalog.titles (id) on delete restrict,
    created_at timestamptz not null default now(),
    constraint dub_subscriptions_key unique (user_id, title_id)
);
create index if not exists dub_subscriptions_title_idx on diary.dub_subscriptions (title_id);

-- Журнал уведомлений: одна строка на пару «подписка × серия» — по ней уведомление идемпотентно (повторный прогон воркера второй раз не пишет).
-- pending — ждёт времени (тихие часы пользователя), sent — событие записано в outbox, skipped — не отправлялось (причина в skip_reason).
create table if not exists diary.dub_notifications (
    subscription_id   bigint      not null references diary.dub_subscriptions (id) on delete cascade,
    schedule_event_id bigint      not null references catalog.schedule_events (id) on delete cascade,
    state             text        not null default 'pending'
                      constraint dub_notifications_state_check check (state in ('pending', 'sent', 'skipped')),
    skip_reason       text,
    deliver_after     timestamptz not null default now(),
    created_at        timestamptz not null default now(),
    sent_at           timestamptz,
    primary key (subscription_id, schedule_event_id)
);
create index if not exists dub_notifications_event_idx on diary.dub_notifications (schedule_event_id);
create index if not exists dub_notifications_due_idx on diary.dub_notifications (deliver_after) where state = 'pending';

-- Лимит числа подписок задаётся тарифом через механизм хаба.
insert into billing.features (key, bot_code, kind, description) values
    ('diary.dub_subscriptions', 'diary', 'limit', 'Подписки на выход русской озвучки')
on conflict (key) do nothing;

insert into billing.plan_features (plan_code, feature_key, enabled, int_limit) values
    -- ЗАГЛУШКА: значения не заданы в ТЗ, решить до запуска. free — 3 подписки, pro — 50.
    ('free', 'diary.dub_subscriptions', true, 3),
    ('pro',  'diary.dub_subscriptions', true, 50)
on conflict (plan_code, feature_key) do nothing;
