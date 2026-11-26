-- hub: ядро экосистемы. Владеет пользователем, реестром ботов, outbox и аудитом.
-- Соглашения: bigint identity, статусы text + CHECK, timestamptz, updated_at через hub.touch_updated_at().

-- Заменяем стартовую таблицу из 0001 (она нужна была только для проверки цепочки миграций).
-- Данных в ней нет и не должно быть: пользователь теперь живёт в hub.users.
drop table if exists public.users;

create schema if not exists hub;

create or replace function hub.touch_updated_at() returns trigger
language plpgsql as $$
begin
    new.updated_at := now();
    return new;
end;
$$;

-- Короткий случайный код приглашения: 10 hex-символов (40 бит). Коллизия практически невозможна,
-- а UNIQUE на users.referral_code всё равно не даст сохранить дубль.
create or replace function hub.gen_referral_code() returns text
language sql volatile as $$
    select substr(replace(gen_random_uuid()::text, '-', ''), 1, 10)
$$;

create table if not exists hub.users (
    id             bigint generated always as identity primary key,
    display_name   text,
    language       text        not null default 'ru',
    timezone       text        not null default 'Europe/Moscow',
    status         text        not null default 'active'
                   constraint users_status_check check (status in ('active', 'blocked', 'deleted')),
    referral_code  text        not null default hub.gen_referral_code()
                   constraint users_referral_code_key unique,
    referred_by    bigint
                   constraint users_referred_by_fkey references hub.users (id) on delete set null,
    last_active_at timestamptz,
    created_at     timestamptz not null default now(),
    updated_at     timestamptz not null default now(),
    deleted_at     timestamptz,
    constraint users_not_self_referred check (referred_by is distinct from id)
);
create index if not exists users_referred_by_idx on hub.users (referred_by) where referred_by is not null;

create table if not exists hub.identities (
    id          bigint generated always as identity primary key,
    user_id     bigint      not null references hub.users (id) on delete cascade,
    -- Список провайдеров расширяется миграциями: drop constraint + add constraint.
    provider    text        not null
                constraint identities_provider_check check (provider in ('telegram')),
    external_id text        not null,
    username    text,
    data        jsonb       not null default '{}'::jsonb,
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now(),
    constraint identities_provider_external_id_key unique (provider, external_id)
);
create index if not exists identities_user_id_idx on hub.identities (user_id);

create table if not exists hub.bots (
    code        text primary key,
    name        text        not null,
    description text,
    is_active   boolean     not null default true,
    created_at  timestamptz not null default now()
);

-- Каким пользователям можно писать от имени конкретного бота (рассылки).
create table if not exists hub.user_bots (
    user_id      bigint      not null references hub.users (id) on delete cascade,
    bot_code     text        not null references hub.bots (code) on delete restrict,
    chat_id      bigint,
    status       text        not null default 'active'
                 constraint user_bots_status_check check (status in ('active', 'blocked', 'left')),
    started_at   timestamptz not null default now(),
    last_seen_at timestamptz,
    blocked_at   timestamptz,
    primary key (user_id, bot_code)
);
create index if not exists user_bots_bot_code_idx on hub.user_bots (bot_code, status);

-- Общие настройки. Настройки конкретного бота живут в схеме этого бота.
-- digest_time и quiet_* — время суток в часовом поясе пользователя (users.timezone), поэтому time, а не timestamptz.
create table if not exists hub.user_settings (
    user_id               bigint primary key references hub.users (id) on delete cascade,
    digest_time           time        not null default '09:00',
    notifications_enabled boolean     not null default true,
    quiet_from            time,
    quiet_to              time,
    updated_at            timestamptz not null default now()
);

-- Транзакционный outbox: событие пишется в той же транзакции, что и изменение данных.
-- Публикацию в Redis Streams делает воркер (пока не реализован).
create table if not exists hub.outbox (
    id           bigint generated always as identity primary key,
    topic        text        not null,
    payload      jsonb       not null,
    created_at   timestamptz not null default now(),
    published_at timestamptz
);
create index if not exists outbox_unpublished_idx on hub.outbox (id) where published_at is null;

-- Без внешних ключей: журнал живёт дольше пользователей.
create table if not exists hub.audit_log (
    id          bigint generated always as identity primary key,
    actor_type  text        not null
                constraint audit_log_actor_type_check check (actor_type in ('admin', 'system', 'bot', 'user')),
    actor_id    text,
    action      text        not null,
    entity      text        not null,
    entity_id   text,
    before_data jsonb,
    after_data  jsonb,
    created_at  timestamptz not null default now()
);

drop trigger if exists users_touch on hub.users;
create trigger users_touch before update on hub.users
    for each row execute function hub.touch_updated_at();
drop trigger if exists identities_touch on hub.identities;
create trigger identities_touch before update on hub.identities
    for each row execute function hub.touch_updated_at();
drop trigger if exists user_settings_touch on hub.user_settings;
create trigger user_settings_touch before update on hub.user_settings
    for each row execute function hub.touch_updated_at();

-- Найти или создать пользователя по способу входа.
--  * Параллельные первые заходы одного человека сериализуются advisory-блокировкой на identity:
--    остаётся один users и одна identity, «осиротевших» users без identity не бывает
--    (всё в одной транзакции вызывающего).
--  * username: NULL означает «не менять», непустое значение — обновить.
--  * display_name используется только при создании.
-- Блокировка держится до конца транзакции вызывающего.
create or replace function hub.ensure_user(
    p_provider     text,
    p_external_id  text,
    p_username     text default null,
    p_display_name text default null
) returns bigint
language plpgsql as $$
declare
    v_user_id bigint;
begin
    perform pg_advisory_xact_lock(hashtextextended('hub.ensure_user:' || p_provider || ':' || p_external_id, 0));

    select i.user_id into v_user_id
    from hub.identities i
    where i.provider = p_provider and i.external_id = p_external_id;

    if found then
        if p_username is not null then
            update hub.identities
               set username = p_username
             where provider = p_provider and external_id = p_external_id
               and username is distinct from p_username;
        end if;
        return v_user_id;
    end if;

    insert into hub.users (display_name) values (p_display_name) returning id into v_user_id;
    insert into hub.identities (user_id, provider, external_id, username)
    values (v_user_id, p_provider, p_external_id, p_username);
    insert into hub.user_settings (user_id) values (v_user_id);
    return v_user_id;
end;
$$;
