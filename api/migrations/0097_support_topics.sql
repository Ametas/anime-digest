-- Поддержка в топиках (docs/support.md, решение владельца 25.12.2026): у человека один топик в группе команды, вместо обращений с номерами в канале.
-- Прежние таблицы связывали людей с постами канала, которого больше нет; текста переписки в них не было.
drop table if exists hub.support_posts;
drop table if exists hub.support_tickets;

create table if not exists hub.support_threads (
    user_id         bigint      primary key references hub.users (id) on delete cascade,
    -- группа и топик в ней; пусто — топика ещё нет
    chat_id         bigint,
    topic_id        bigint,
    -- spam: сообщения человека команде не передаются
    status          text        not null default 'open' check (status in ('open', 'closed', 'spam')),
    created_at      timestamptz not null default now(),
    last_message_at timestamptz not null default now(),
    constraint support_threads_topic check ((chat_id is null) = (topic_id is null)),
    constraint support_threads_topic_key unique (chat_id, topic_id)
);

-- Копии сообщений человека в топике: чтобы ответ команды пришёл цитатой нужного сообщения и чтобы считать лимит.
create table if not exists hub.support_posts (
    chat_id         bigint      not null,
    message_id      bigint      not null,
    user_id         bigint      not null references hub.support_threads (user_id) on delete cascade,
    user_message_id bigint      not null,
    created_at      timestamptz not null default now(),
    primary key (chat_id, message_id)
);
create index if not exists support_posts_user on hub.support_posts (user_id, created_at);
