-- Виден ли бот людям: в списке ботов на сайте и в боте-хабе. По умолчанию скрыт: служебный бот не должен попасть наружу по забывчивости.
alter table hub.bots add column if not exists visible boolean not null default false;
update hub.bots set visible = true where code in ('diary', 'hub');

-- Бот канала работал без строки в реестре, и его регистрация при старте отклонялась. Он служебный: скрыт.
insert into hub.bots (code, name, description) values
    ('announcer', 'Редакция', 'Публикации в канале')
on conflict (code) do nothing;
