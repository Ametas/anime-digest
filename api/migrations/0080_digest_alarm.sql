-- Пятиминутного таймера дайджеста больше нет: API сам спит до следующего эфира, а новую озвучку и переносы сообщает NOTIFY.
alter table hub.digest_settings drop column if exists last_tick;
