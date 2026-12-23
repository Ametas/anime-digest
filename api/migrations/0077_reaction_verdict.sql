-- Реакция под постом больше не идёт по очереди: редактор-модель решает, есть ли коллеге что сказать именно об этом посте.
alter table hub.digest_settings drop constraint if exists digest_settings_reactions_check;
update hub.digest_settings set reactions='apt' where reactions='sometimes';
alter table hub.digest_settings alter column reactions set default 'apt';
alter table hub.digest_settings add constraint digest_settings_reactions_check check (reactions in ('never','apt','always'));
-- Решение редактора: {"who":"kai","score":4,"needed":4,"why":"…"}. Видно модератору и в истории, в канал не идёт.
alter table hub.editorial_versions add column if not exists reaction_verdict jsonb;
alter table hub.channel_digest add column if not exists reaction_verdict jsonb;
