-- «Любимец маскота»: секретность становится настройкой правила. Ступени за 3 и 10 аниме открыты, «Любимец» (25) секретный,
-- и новая секретная награда — за «Любимца» каждого из четырёх (вид `awards`: собрать другие награды).
alter table diary.achievement_rules add column if not exists secret boolean not null default true;
alter table diary.achievement_rules drop constraint if exists achievement_rules_kind_check;
alter table diary.achievement_rules add constraint achievement_rules_kind_check
    check (kind in ('titles', 'genre_completed', 'dropped_early', 'returned', 'planned_pile', 'franchise_complete', 'mascot_favorite', 'awards'));

update diary.achievement_rules set secret = false
 where code in ('favorite_aya_1', 'favorite_aya_2', 'favorite_rei_1', 'favorite_rei_2', 'favorite_yuki_1', 'favorite_yuki_2', 'favorite_kai_1', 'favorite_kai_2', 'favorite_all');

-- «Любимец» теперь верхняя ступень. Названия, намёки и реплики меняем только там, где их ещё не правил администратор.
update diary.achievement_rules r set title = n.new
  from (values
    ('favorite_aya_2',  'Любимец Аи',         'Слабость Аи'),
    ('favorite_aya_3',  'Слабость Аи',        'Любимец Аи'),
    ('favorite_rei_2',  'Любимец Рэй',        'Исключение для Рэй'),
    ('favorite_rei_3',  'Исключение для Рэй', 'Любимец Рэй'),
    ('favorite_yuki_2', 'Любимец Юки',        'В летописи Юки'),
    ('favorite_yuki_3', 'Вечность с Юки',     'Любимец Юки'),
    ('favorite_kai_2',  'Любимец Кая',        'Напарник Кая'),
    ('favorite_kai_3',  'Напарник Кая',       'Любимец Кая')
  ) as n(code, old, new)
 where r.code = n.code and r.title = n.old;
update diary.achievement_rules r set hint = coalesce(r.hint, n.hint), replies = case when r.replies = '{}'::jsonb then n.replies::jsonb else r.replies end
  from (values
    ('favorite_aya_3',  'Ая умеет привязываться. Продолжай её слушаться',  '{"aya": "Двадцать пять моих советов, и ни одного побега. Ладно, признаю, у меня есть любимчик. Остальным ни слова, пусть ревнуют молча."}'),
    ('favorite_rei_3',  'Рэй не заводит любимцев. Почти',                  '{"rei": "Двадцать пять. Я проверила список и не нашла, к чему придраться. Любимцев у меня не бывает, так что никому об этом не говорите."}'),
    ('favorite_yuki_3', 'Юки хорошо помнит тех, кто остался надолго',      '{"yuki": "Двадцать пять. Для меня это один вечер, но из тех, которые помнят. Любимцев за все эти годы у меня было немного."}'),
    ('favorite_kai_3',  'Кай ищет того, кто не отстанет на полпути',       '{"kai": "Двадцать пять! Я уже всем рассказал, что у меня есть любимчик, а Рэй сделала вид, что ей всё равно!"}')
  ) as n(code, hint, replies)
 where r.code = n.code;

insert into diary.achievement_rules (code, position, kind, params, goal, rarity, icon, title, condition, hint, replies, secret)
select 'favorite_everyone', (select coalesce(max(position), 0) + 1 from diary.achievement_rules), 'awards',
       '{"codes": ["favorite_aya_3", "favorite_rei_3", "favorite_yuki_3", "favorite_kai_3"]}'::jsonb, 4, 'mythic', 'star',
       'Любимец редакции', 'Стать любимцем Аи, Рэй, Юки и Кая', 'Четверо редко в чём-то сходятся',
       '{"aya": "Очаровать всех четверых, это уже наглость. Мне нравится.",
         "rei": "Редакция впервые пришла к единому мнению. Протокол я сохранила.",
         "yuki": "Мы четверо редко в чём-то сходимся. Я запомню этот день, а запоминаю я надолго.",
         "kai": "Вся редакция за тебя! Мы даже спорить перестали, а такое, поверь, впервые!"}'::jsonb, true
on conflict (code) do nothing;
-- по пять у каждого теперь не вершина: мифической остаётся награда за всех четырёх «Любимцев»
update diary.achievement_rules set rarity = 'legendary' where code = 'favorite_all' and rarity = 'mythic';
