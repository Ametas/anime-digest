-- Passkey (WebAuthn) администраторов сайта: второй замок при входе в админку (docs/web-design.md, §6.4б).
-- Хранятся только ключи: роль администратора по-прежнему определяется членством в чате модерации, не таблицей.
-- Публичный ключ не секрет (приватный остаётся у пользователя); alg один — ES256, поэтому ключ — 65 байт SEC1 (0x04 || X || Y).
-- Потерян ключ — строки удаляет владелец в БД (docs/web-design.md): без ключей админ снова может открыть сессию подтверждением входа на сайт.
-- Идемпотентно.
create table if not exists hub.admin_passkeys (
    id            bigint      generated always as identity primary key,
    telegram_id   bigint      not null,
    credential_id bytea       not null,
    public_key    bytea       not null,
    sign_count    bigint      not null default 0,
    name          text        not null,
    created_at    timestamptz not null default now(),
    last_used_at  timestamptz,
    constraint admin_passkeys_credential_unique unique (credential_id),
    constraint admin_passkeys_key_len check (octet_length(public_key) = 65),
    constraint admin_passkeys_name_len check (char_length(name) between 1 and 64),
    constraint admin_passkeys_count_check check (sign_count >= 0)
);
create index if not exists admin_passkeys_telegram_idx on hub.admin_passkeys (telegram_id);
