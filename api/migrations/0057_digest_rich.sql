-- NULL сохраняет старый формат уже опубликованных фотографий.
alter table hub.channel_digest add column if not exists markdown text;
alter table hub.channel_digest add column if not exists remark text;
alter table hub.digest_settings add column if not exists last_tick timestamptz;
-- Снимок для подводки удаляем после доставки черновика.
alter table hub.channel_digest add column if not exists draft_rows jsonb;
