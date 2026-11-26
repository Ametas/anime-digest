-- billing: единая подписка на всю экосистему.
-- Тариф один на пользователя и действует во всех ботах. Лимиты лежат в данных, а не в коде ботов:
-- новый бот добавляет свои ключи фич миграцией. Лимиты проверяет API; ограничения БД защищают только целостность.

create schema if not exists billing;

create table if not exists billing.plans (
    code        text primary key,
    name        text    not null,
    -- Больше значит выше. Уникален: порядок тарифов однозначен.
    rank        integer not null constraint plans_rank_key unique,
    price_stars integer not null constraint plans_price_stars_check check (price_stars >= 0),
    -- NULL = бессрочный.
    period_days integer constraint plans_period_days_check check (period_days is null or period_days > 0),
    is_active   boolean not null default true
);

create table if not exists billing.features (
    -- Ключ вида '<бот>.<фича>', например 'diary.max_entries'.
    key         text primary key
                constraint features_key_format check (key ~ '^[a-z][a-z0-9_]*\.[a-z][a-z0-9_]*$'),
    -- NULL — общесистемная фича. RESTRICT: бота нельзя удалить, пока у него есть фичи
    -- (иначе молча исчезли бы лимиты тарифов, персональные исключения и счётчики).
    bot_code    text references hub.bots (code) on delete restrict,
    kind        text not null constraint features_kind_check check (kind in ('flag', 'limit')),
    description text,
    constraint features_key_matches_bot check (bot_code is null or starts_with(key, bot_code || '.'))
);
create index if not exists features_bot_code_idx on billing.features (bot_code) where bot_code is not null;

create table if not exists billing.plan_features (
    plan_code   text    not null references billing.plans (code) on delete cascade,
    feature_key text    not null references billing.features (key) on delete cascade,
    enabled     boolean not null default true,
    -- При enabled: NULL = безлимит, иначе предел >= 0.
    int_limit   bigint  constraint plan_features_int_limit_check check (int_limit is null or int_limit >= 0),
    primary key (plan_code, feature_key)
);
create index if not exists plan_features_feature_key_idx on billing.plan_features (feature_key);

-- Персональные исключения (ручная выдача лимита, компенсация). Полностью заменяют значение тарифа.
create table if not exists billing.user_feature_overrides (
    user_id     bigint  not null references hub.users (id) on delete cascade,
    feature_key text    not null references billing.features (key) on delete cascade,
    enabled     boolean not null default true,
    int_limit   bigint  constraint user_feature_overrides_int_limit_check check (int_limit is null or int_limit >= 0),
    expires_at  timestamptz,
    reason      text,
    primary key (user_id, feature_key)
);
create index if not exists user_feature_overrides_feature_key_idx on billing.user_feature_overrides (feature_key);

-- У пользователя может быть несколько строк (платная и подарочная одновременно).
create table if not exists billing.subscriptions (
    id                       bigint generated always as identity primary key,
    user_id                  bigint      not null references hub.users (id) on delete cascade,
    plan_code                text        not null references billing.plans (code) on delete restrict,
    status                   text        not null
                             constraint subscriptions_status_check
                             check (status in ('active', 'expired', 'canceled', 'refunded')),
    source                   text        not null
                             constraint subscriptions_source_check
                             check (source in ('payment', 'grant', 'promo', 'referral')),
    starts_at                timestamptz not null default now(),
    -- NULL = без срока, иначе строго позже starts_at.
    ends_at                  timestamptz,
    auto_renew               boolean     not null default false,
    provider_subscription_id text,
    created_at               timestamptz not null default now(),
    updated_at               timestamptz not null default now(),
    constraint subscriptions_period_check check (ends_at is null or ends_at > starts_at)
);
create index if not exists subscriptions_user_status_idx on billing.subscriptions (user_id, status);
create index if not exists subscriptions_active_ends_at_idx on billing.subscriptions (ends_at) where status = 'active';
create index if not exists subscriptions_plan_code_idx on billing.subscriptions (plan_code);

-- Финансовая история сохраняется обезличенно: при удалении пользователя user_id становится NULL.
create table if not exists billing.payments (
    id                 bigint generated always as identity primary key,
    user_id            bigint references hub.users (id) on delete set null,
    subscription_id    bigint references billing.subscriptions (id) on delete set null,
    bot_code           text        not null references hub.bots (code) on delete restrict,
    provider           text        not null default 'telegram_stars',
    provider_charge_id text        not null,
    amount             bigint      not null constraint payments_amount_check check (amount >= 0),
    currency           text        not null default 'XTR',
    status             text        not null constraint payments_status_check check (status in ('paid', 'refunded', 'failed')),
    payload            jsonb       not null default '{}'::jsonb,
    created_at         timestamptz not null default now(),
    refunded_at        timestamptz,
    constraint payments_provider_charge_id_key unique (provider, provider_charge_id)
);
create index if not exists payments_user_id_idx on billing.payments (user_id) where user_id is not null;
create index if not exists payments_subscription_id_idx on billing.payments (subscription_id) where subscription_id is not null;
create index if not exists payments_bot_code_idx on billing.payments (bot_code);

-- Счётчики суточных и месячных лимитов: period_start — первый день периода.
create table if not exists billing.usage_counters (
    user_id      bigint not null references hub.users (id) on delete cascade,
    feature_key  text   not null references billing.features (key) on delete cascade,
    period_start date   not null,
    used         bigint not null default 0 constraint usage_counters_used_check check (used >= 0),
    primary key (user_id, feature_key, period_start)
);
create index if not exists usage_counters_feature_key_idx on billing.usage_counters (feature_key);

drop trigger if exists subscriptions_touch on billing.subscriptions;
create trigger subscriptions_touch before update on billing.subscriptions
    for each row execute function hub.touch_updated_at();

-- Эффективный тариф пользователя: активная подписка (status = 'active', уже началась, не закончилась)
-- с наивысшим rank; при равных побеждает та, что заканчивается позже (бессрочная выше всех);
-- далее — более новая. Нет активных — 'free'.
-- ПРАВИЛО: view всегда используется с фильтром по user_id (см. db/README.md).
create or replace view billing.v_user_plan as
select u.id as user_id,
       coalesce(best.plan_code, 'free') as plan_code,
       best.ends_at                     as plan_ends_at
from hub.users u
left join lateral (
    select s.plan_code, s.ends_at
    from billing.subscriptions s
    join billing.plans p on p.code = s.plan_code
    where s.user_id = u.id
      and s.status = 'active'
      and s.starts_at <= now()
      and (s.ends_at is null or s.ends_at > now())
    order by p.rank desc, s.ends_at desc nulls first, s.id desc
    limit 1
) best on true;

-- Значения фич по тарифу пользователя и поверх них действующие (не истёкшие) персональные исключения.
-- Строка есть для каждой фичи: если тариф её не описывает и исключения нет, enabled = false.
-- Исключение полностью заменяет значение тарифа (включая int_limit = NULL как безлимит).
-- ПРАВИЛО: view всегда используется с фильтром по user_id (см. db/README.md).
create or replace view billing.v_user_features as
select up.user_id,
       f.key  as feature_key,
       f.kind,
       coalesce(o.enabled, pf.enabled, false) as enabled,
       case when o.feature_key is not null then o.int_limit else pf.int_limit end as int_limit
from billing.v_user_plan up
cross join billing.features f
left join billing.plan_features pf
       on pf.plan_code = up.plan_code and pf.feature_key = f.key
left join billing.user_feature_overrides o
       on o.user_id = up.user_id and o.feature_key = f.key
      and (o.expires_at is null or o.expires_at > now());
