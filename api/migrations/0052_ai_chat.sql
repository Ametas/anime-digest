-- ИИ-чат маскота на сайте (R16): какая модель отвечает пользователям сайта (выбирает администратор в арене, одна на всех) и дневной лимит
-- ходов по тарифу. Сам разговор не хранится: клиент присылает последние ходы, ответ уходит сразу. Значения лимитов — заглушки до запуска
-- (решение владельца: размеры лимитов и квоту Pro пока не фиксируем). Идемпотентно.
create table if not exists arena.site_model (
    id         smallint    primary key default 1 constraint site_model_single check (id = 1),
    model      text        not null,
    updated_at timestamptz not null default now(),
    updated_by bigint      references hub.users (id) on delete set null
);

insert into billing.features (key, bot_code, kind, description, period) values
    ('recommend.ai_turns_day', null, 'limit', 'Ходов ИИ-подбора в сутки', 'day')
on conflict (key) do nothing;
insert into billing.plan_features (plan_code, feature_key, enabled, int_limit) values
    ('free', 'recommend.ai_turns_day', false, null),
    ('pro', 'recommend.ai_turns_day', true, 30)
on conflict (plan_code, feature_key) do nothing;
