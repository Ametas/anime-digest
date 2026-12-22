-- Что сейчас есть в канале. Событий об удалении Telegram ботам не присылает, поэтому бот сверяет последние посты сам, а память маскотов,
-- «Итоги», история и лента сайта смотрят сюда: удалённый пост пропадает отовсюду сразу.
create table if not exists hub.channel_posts (
    channel bigint not null check (channel < 0),
    message_id integer not null check (message_id > 0),
    -- выпуск рубрики или утренний дайджест; пусто — пост человек написал в канале сам
    post_id bigint references hub.editorial_posts(id),
    digest_id bigint references hub.channel_digest(id),
    -- текст поста, написанного человеком; у выпусков он в своих таблицах
    text text not null default '',
    posted_at timestamptz not null default now(),
    -- можно ли проверить пост незаметно: чужую клавиатуру проверка стёрла бы
    checkable boolean not null default true,
    checked_at timestamptz,
    -- удаление из админки: asked — ждёт бота, refused — Telegram не разрешил
    removal text check (removal in ('asked','refused')),
    deleted_at timestamptz,
    primary key (channel, message_id),
    check (post_id is null or digest_id is null)
);
create index if not exists channel_posts_alive on hub.channel_posts(channel, message_id desc) where deleted_at is null;

create index if not exists channel_posts_post on hub.channel_posts(post_id);
create index if not exists channel_posts_digest on hub.channel_posts(digest_id);

-- Имя публичного канала для ссылок t.me/<имя>/<пост>.
create table if not exists hub.channels (
    id bigint primary key check (id < 0),
    username text,
    updated_at timestamptz not null default now()
);

insert into hub.channel_posts(channel,message_id,post_id,posted_at)
select p.channel,v.message_id,p.id,coalesce(v.started_at,v.created_at)
from hub.editorial_versions v join hub.editorial_posts p using(id)
where p.channel is not null and v.state='published' and v.message_id is not null
on conflict do nothing;
insert into hub.channel_posts(channel,message_id,digest_id,posted_at)
select channel,message_id,id,coalesce(finished_at,checked_at)
from hub.channel_digest where channel is not null and message_id is not null
on conflict do nothing;
