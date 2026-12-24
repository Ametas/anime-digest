-- Включён ли у бота главный миниапп (docs/miniapp.md): бот узнаёт это от Telegram при старте. Пока выключен, ссылки канала ведут на сайт.
alter table hub.bots add column if not exists mini_app boolean not null default false;
