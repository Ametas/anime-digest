-- Друзья (docs/friends-design.md): связи между пользователями экосистемы, приглашения, блокировки, уровни видимости, отправка тайтла, очередь уведомлений.
-- Здесь только данные и целостность; правила (лимиты, права доступа, антиспам) — в сервисном слое API (`services/friends`).
-- Всё каскадно удаляется вместе с пользователем; ссылка на каталог — RESTRICT. Идемпотентно.
create schema if not exists friends;

-- Дружба симметрична: одна строка на пару, user_a < user_b (встречные приглашения и гонки не создают дублей). id — единственный публичный идентификатор друга.
create table if not exists friends.links (
    id         bigint generated always as identity primary key,
    user_a     bigint      not null references hub.users (id) on delete cascade,
    user_b     bigint      not null references hub.users (id) on delete cascade,
    created_at timestamptz not null default now(),
    constraint links_order check (user_a < user_b),
    constraint links_pair_key unique (user_a, user_b)
);
create index if not exists links_user_b_idx on friends.links (user_b);

-- Приглашение: код (80 бит) в БД только в виде sha256; срок, число использований, отзыв.
create table if not exists friends.invites (
    id         bigint generated always as identity primary key,
    owner_id   bigint      not null references hub.users (id) on delete cascade,
    code_hash  text        not null constraint invites_code_hash_key unique,
    expires_at timestamptz not null,
    max_uses   int         not null constraint invites_max_uses_check check (max_uses between 1 and 10),
    uses       int         not null default 0,
    revoked_at timestamptz,
    created_at timestamptz not null default now(),
    constraint invites_uses_check check (uses >= 0 and uses <= max_uses)
);
create index if not exists invites_owner_idx on friends.invites (owner_id);

-- Кто воспользовался приглашением (один человек — один раз).
create table if not exists friends.invite_uses (
    invite_id bigint      not null references friends.invites (id) on delete cascade,
    user_id   bigint      not null references hub.users (id) on delete cascade,
    used_at   timestamptz not null default now(),
    primary key (invite_id, user_id)
);
create index if not exists invite_uses_user_idx on friends.invite_uses (user_id);

-- Блокировка односторонняя: blocker не видит и не принимает blocked, о блокировке blocked не уведомляют.
create table if not exists friends.blocks (
    id         bigint generated always as identity primary key,
    blocker_id bigint      not null references hub.users (id) on delete cascade,
    blocked_id bigint      not null references hub.users (id) on delete cascade,
    created_at timestamptz not null default now(),
    constraint blocks_pair_key unique (blocker_id, blocked_id),
    constraint blocks_not_self check (blocker_id <> blocked_id)
);
create index if not exists blocks_blocked_idx on friends.blocks (blocked_id);

-- Что владелец показывает другу (level) и принимает ли от него рекомендации. По умолчанию закрыто. Заметки не показываются никогда (не уровень).
create table if not exists friends.grants (
    owner_id      bigint      not null references hub.users (id) on delete cascade,
    friend_id     bigint      not null references hub.users (id) on delete cascade,
    level         text        not null default 'none' constraint grants_level_check check (level in ('none', 'list', 'ratings', 'history')),
    accept_shares boolean     not null default true,
    updated_at    timestamptz not null default now(),
    primary key (owner_id, friend_id),
    constraint grants_not_self check (owner_id <> friend_id)
);
create index if not exists grants_friend_idx on friends.grants (friend_id);

-- Как человек называется у друзей и общий выключатель приёма рекомендаций. Нет alias — показывается hub.users.display_name.
create table if not exists friends.settings (
    user_id       bigint      primary key references hub.users (id) on delete cascade,
    alias         text        constraint settings_alias_check check (alias is null or char_length(alias) between 1 and 32),
    accept_shares boolean     not null default true,
    updated_at    timestamptz not null default now()
);

-- Отправленный тайтл (рекомендация). Текста нет. Состояния: pending → accepted | declined | expired | withdrawn.
create table if not exists friends.shares (
    id           bigint generated always as identity primary key,
    sender_id    bigint      not null references hub.users (id) on delete cascade,
    recipient_id bigint      not null references hub.users (id) on delete cascade,
    title_id     bigint      not null references catalog.titles (id) on delete restrict,
    state        text        not null default 'pending' constraint shares_state_check check (state in ('pending', 'accepted', 'declined', 'expired', 'withdrawn')),
    created_at   timestamptz not null default now(),
    expires_at   timestamptz not null,
    resolved_at  timestamptz,
    constraint shares_not_self check (sender_id <> recipient_id)
);
-- не больше одной ожидающей рекомендации одного тайтла на пару
create unique index if not exists shares_pending_key on friends.shares (sender_id, recipient_id, title_id) where state = 'pending';
create index if not exists shares_recipient_idx on friends.shares (recipient_id, state);
create index if not exists shares_sender_idx on friends.shares (sender_id, created_at);
create index if not exists shares_title_idx on friends.shares (title_id);
create index if not exists shares_expire_idx on friends.shares (expires_at) where state = 'pending';

-- Очередь уведомлений: идемпотентность по (получатель, вид, предмет); отправляет воркер с учётом настроек хаба (выключатель, тихие часы, статус бота).
create table if not exists friends.notices (
    id         bigint generated always as identity primary key,
    user_id    bigint      not null references hub.users (id) on delete cascade,
    kind       text        not null constraint notices_kind_check check (kind in ('invite_accepted', 'share_received')),
    ref_id     bigint      not null,
    state      text        not null default 'pending' constraint notices_state_check check (state in ('pending', 'sent', 'skipped')),
    skip_reason text,
    created_at timestamptz not null default now(),
    sent_at    timestamptz,
    constraint notices_key unique (user_id, kind, ref_id)
);
create index if not exists notices_pending_idx on friends.notices (state) where state = 'pending';

-- Лимиты тарифа (значения-заглушки: решить до запуска). Общесистемные фичи (bot_code is null).
insert into billing.features (key, bot_code, kind, description, period) values
    ('friends.max_friends', null, 'limit', 'Число друзей', 'none'),
    ('friends.invites_day', null, 'limit', 'Приглашений в друзья в сутки', 'day'),
    ('friends.shares_day', null, 'limit', 'Отправок тайтла друзьям в сутки', 'day')
on conflict (key) do nothing;
insert into billing.plan_features (plan_code, feature_key, enabled, int_limit) values
    ('free', 'friends.max_friends', true, 10), ('pro', 'friends.max_friends', true, 100),
    ('free', 'friends.invites_day', true, 5), ('pro', 'friends.invites_day', true, 30),
    ('free', 'friends.shares_day', true, 10), ('pro', 'friends.shares_day', true, 50)
on conflict (plan_code, feature_key) do nothing;
