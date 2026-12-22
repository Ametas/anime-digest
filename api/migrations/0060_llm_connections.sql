-- Секреты зашифрованы в API. Пустая строка подключения (secret IS NULL)
-- отключает и одноимённый источник из окружения после удаления ключа.
create table if not exists arena.llm_connections (
    id text primary key,
    protocol text not null check (protocol in ('openai','messages','messages_bearer','anthropic','gemini')),
    endpoint text not null,
    models text[] not null,
    secret bytea
);
alter table hub.digest_settings add column if not exists model text;
