-- seed: начальные данные. Идемпотентно (on conflict do nothing): повторный прогон ничего не меняет.
--
-- ВНИМАНИЕ: значения лимитов, цена Pro и доступность импорта на Free — ВРЕМЕННЫЕ ЗАГЛУШКИ.
-- Решить до запуска (список в db/README.md, раздел «Решить до запуска»).

insert into hub.bots (code, name, description) values
    ('diary', 'Дневник просмотра', 'Бот отслеживания просмотренного аниме')
on conflict (code) do nothing;

insert into billing.plans (code, name, rank, price_stars, period_days) values
    ('free', 'Free', 0, 0, null),
    -- ЗАГЛУШКА: цена 299 Stars.
    ('pro', 'Pro', 10, 299, 30)
on conflict (code) do nothing;

insert into billing.features (key, bot_code, kind, description) values
    ('diary.max_entries', 'diary', 'limit', 'Максимум записей в дневнике'),
    ('diary.import', 'diary', 'flag', 'Импорт списка из Shikimori / MyAnimeList')
on conflict (key) do nothing;

insert into billing.plan_features (plan_code, feature_key, enabled, int_limit) values
    -- ЗАГЛУШКА: free — 300 записей, pro — безлимит (int_limit NULL при enabled).
    ('free', 'diary.max_entries', true, 300),
    ('pro',  'diary.max_entries', true, null),
    -- ЗАГЛУШКА: импорт только на Pro. В ТЗ значение не задано.
    ('free', 'diary.import', false, null),
    ('pro',  'diary.import', true, null)
on conflict (plan_code, feature_key) do nothing;
