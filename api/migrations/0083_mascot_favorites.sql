-- Награды «Любимец маскота»: кто из маскотов посоветовал тайтл, который человек потом посмотрел.
-- Советы канала уже лежат в `hub.editorial_items` (тайтлы поста) и `hub.editorial_versions.author`; здесь — личные советы из чата.
create table if not exists diary.mascot_picks (
    user_id        bigint      not null references hub.users (id) on delete cascade,
    title_id       bigint      not null references catalog.titles (id) on delete cascade,
    mascot         text        not null constraint mascot_picks_mascot_check check (mascot in ('aya', 'rei', 'yuki', 'kai')),
    -- повторный совет обновляет дату: засчитывается последний перед началом просмотра
    recommended_at timestamptz not null default now(),
    primary key (user_id, title_id, mascot)
);
create index if not exists mascot_picks_title_idx on diary.mascot_picks (title_id);
create index if not exists editorial_items_title_idx on hub.editorial_items (title_id);

alter table diary.achievement_rules drop constraint if exists achievement_rules_kind_check;
alter table diary.achievement_rules add constraint achievement_rules_kind_check
    check (kind in ('titles', 'genre_completed', 'dropped_early', 'returned', 'planned_pile', 'franchise_complete', 'mascot_favorite'));

-- Три ступени у каждого маскота и одна общая. Иконки временные, свои загружаются в конструкторе; пороги и тексты правятся там же.
insert into diary.achievement_rules (code, position, kind, params, goal, rarity, icon, title, condition)
select r.code, (select coalesce(max(position), 0) from diary.achievement_rules) + r.n, 'mascot_favorite', r.params::jsonb, r.goal, r.rarity, r.icon, r.title, r.condition
from (values
    (1,  'favorite_aya_1',  '{"mascot": "aya"}',  3,  'uncommon',  'heart', 'Ая присмотрелась',   'Досмотреть 3 аниме, которые посоветовала Ая'),
    (2,  'favorite_aya_2',  '{"mascot": "aya"}',  10, 'epic',      'heart', 'Любимец Аи',         'Досмотреть 10 аниме, которые посоветовала Ая'),
    (3,  'favorite_aya_3',  '{"mascot": "aya"}',  25, 'legendary', 'heart', 'Слабость Аи',        'Досмотреть 25 аниме, которые посоветовала Ая'),
    (4,  'favorite_rei_1',  '{"mascot": "rei"}',  3,  'uncommon',  'heart', 'Рэй не возражает',   'Досмотреть 3 аниме, которые посоветовала Рэй'),
    (5,  'favorite_rei_2',  '{"mascot": "rei"}',  10, 'epic',      'heart', 'Любимец Рэй',        'Досмотреть 10 аниме, которые посоветовала Рэй'),
    (6,  'favorite_rei_3',  '{"mascot": "rei"}',  25, 'legendary', 'heart', 'Исключение для Рэй', 'Досмотреть 25 аниме, которые посоветовала Рэй'),
    (7,  'favorite_yuki_1', '{"mascot": "yuki"}', 3,  'uncommon',  'heart', 'Юки запомнила',      'Досмотреть 3 аниме, которые посоветовала Юки'),
    (8,  'favorite_yuki_2', '{"mascot": "yuki"}', 10, 'epic',      'heart', 'Любимец Юки',        'Досмотреть 10 аниме, которые посоветовала Юки'),
    (9,  'favorite_yuki_3', '{"mascot": "yuki"}', 25, 'legendary', 'heart', 'Вечность с Юки',     'Досмотреть 25 аниме, которые посоветовала Юки'),
    (10, 'favorite_kai_1',  '{"mascot": "kai"}',  3,  'uncommon',  'heart', 'Кай зовёт с собой',  'Досмотреть 3 аниме, которые посоветовал Кай'),
    (11, 'favorite_kai_2',  '{"mascot": "kai"}',  10, 'epic',      'heart', 'Любимец Кая',        'Досмотреть 10 аниме, которые посоветовал Кай'),
    (12, 'favorite_kai_3',  '{"mascot": "kai"}',  25, 'legendary', 'heart', 'Напарник Кая',       'Досмотреть 25 аниме, которые посоветовал Кай'),
    (13, 'favorite_all',    '{"mascot": null}',   5,  'mythic',    'star',  'Свой в редакции',    'Досмотреть по 5 аниме по совету каждого маскота')
) as r(n, code, params, goal, rarity, icon, title, condition)
on conflict (code) do nothing;
