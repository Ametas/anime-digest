-- Поза маскота на обложке (код из `Mascot::poses`): чтобы соседние выпуски автора не повторялись, а переписанный выходил с той же картинкой.
alter table hub.editorial_versions add column if not exists pose text;
alter table hub.channel_digest add column if not exists pose text;
