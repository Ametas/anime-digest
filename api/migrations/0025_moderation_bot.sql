-- Бот модерации в реестре: без строки в hub.bots бот не может зарегистрировать username (PUT /v1/bots/self) и записать состояние
-- пары «пользователь × бот» (внешний ключ). Идемпотентно.
insert into hub.bots (code, name, description) values
    ('moderation', 'Модерация', 'Проверка сайтов из ссылок «где смотрел» админами чата')
on conflict (code) do nothing;
