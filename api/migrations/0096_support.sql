-- Поддержка через бота хаба (docs/support.md). Обращение — разговор одного человека с командой; переписка идёт в Telegram, её текст в базе не хранится.
-- Когда обращение считается законченным и сколько сообщений можно прислать, решает API (`services::support`).
create table if not exists hub.support_tickets (
    id              bigint      generated always as identity primary key,
    user_id         bigint      not null references hub.users (id) on delete cascade,
    topic           text        not null default 'general' check (topic in ('general', 'payment')),
    status          text        not null default 'open' check (status in ('open', 'closed')),
    created_at      timestamptz not null default now(),
    last_message_at timestamptz not null default now(),
    closed_at       timestamptz,
    constraint support_tickets_closed_at check ((status = 'closed') = (closed_at is not null))
);
-- открытое обращение у человека одно: несколько сообщений подряд (альбом) не заведут несколько
create unique index if not exists support_tickets_one_open on hub.support_tickets (user_id) where status = 'open';
create index if not exists support_tickets_user on hub.support_tickets (user_id);

-- Посты канала поддержки: по посту, на который ответила команда, находим человека и его сообщение.
create table if not exists hub.support_posts (
    chat_id         bigint      not null,
    message_id      bigint      not null,
    ticket_id       bigint      not null references hub.support_tickets (id) on delete cascade,
    -- сообщение человека в личке с ботом; пусто — это шапка обращения
    user_message_id bigint,
    created_at      timestamptz not null default now(),
    primary key (chat_id, message_id)
);
create index if not exists support_posts_ticket on hub.support_posts (ticket_id, created_at);
