-- Вход через Google и Discord (docs/logins.md): у человека один аккаунт и несколько способов войти.
alter table hub.identities drop constraint if exists identities_provider_check;
alter table hub.identities add constraint identities_provider_check
    check (provider in ('telegram', 'google', 'discord'));

-- Не больше одного аккаунта каждого сервиса у человека: иначе «отвязать Google» неоднозначно. Индекс заменяет прежний по user_id.
create unique index if not exists identities_user_provider_key on hub.identities (user_id, provider);
drop index if exists hub.identities_user_id_idx;
