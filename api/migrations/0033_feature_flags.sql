-- Переключатели функций из админки: заменяют флаги `.env` вроде `DUB_SUBSCRIPTIONS_ENABLED`. Строка есть, только если функцию переключали
-- (или значение один раз перенесено из `.env` при первом запуске); нет строки — действует значение из `.env`. Допустимые ключи знает API.
-- API и воркер подхватывают изменение за секунды. Идемпотентно.
create table if not exists hub.feature_flags (
    key        text        primary key,
    enabled    boolean     not null,
    updated_at timestamptz not null default now(),
    updated_by text
);
