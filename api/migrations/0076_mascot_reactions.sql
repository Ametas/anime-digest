-- Реакция коллеги под постом: {"author":"rei","text":"…"}. Хранится отдельно от текста, чтобы память маскотов не приписала её автору поста.
alter table hub.editorial_versions add column if not exists reaction jsonb;
alter table hub.channel_digest add column if not exists reaction jsonb;
-- Как часто под постом появляется реакция: никогда, через пост, под каждым.
alter table hub.digest_settings add column if not exists reactions text not null default 'sometimes'
    constraint digest_settings_reactions_check check (reactions in ('never','sometimes','always'));
-- Пост остаётся в канале, но маскоты о нём не вспоминают.
alter table hub.channel_posts add column if not exists forgotten boolean not null default false;
