-- Проверка вопросов в чате маскота: дешёвая модель смотрит вопрос раньше основной. Нет строки — модель выбирается сама (самая дешёвая DeepSeek),
-- `model` пуст — проверка выключена администратором. Подключена ли модель, проверяет API.
create table if not exists arena.site_guard (
    id         smallint    primary key default 1 constraint site_guard_single check (id = 1),
    model      text,
    updated_at timestamptz not null default now(),
    updated_by bigint      references hub.users (id) on delete set null
);
