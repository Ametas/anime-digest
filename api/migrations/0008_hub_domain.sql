-- Схема под hub-домен API (docs/hub-design.md). Только то, без чего хаб не обойдётся; бизнес-логика остаётся в Rust.

-- ---------- hub.bots: ссылка на бота и бот-хаб ----------

-- Telegram username бота без @. Бот сообщает его сам при старте (PUT /v1/bots/self); ссылка = https://t.me/<username>.
alter table hub.bots add column if not exists username text
    constraint bots_username_format check (username ~ '^[A-Za-z][A-Za-z0-9_]{4,31}$');

insert into hub.bots (code, name, description) values
    ('hub', 'Хаб', 'Тариф, оплата, друзья и общие настройки')
on conflict (code) do nothing;

-- ---------- billing: период лимита и запас на продление ----------

-- Как сбрасывается счётчик лимитной фичи: none — не сбрасывается, day / month — по границе периода пользователя.
alter table billing.features add column if not exists period text not null default 'none'
    constraint features_period_check check (period in ('none', 'day', 'month'));

-- Начало текущего периода счётчика в часовом поясе пользователя. Для period = none — фиксированная дата.
-- Это арифметика периода, а не правило лимитов: сами лимиты проверяет API.
create or replace function billing.current_period_start(p_period text, p_tz text) returns date
language sql stable as $$
    select case p_period
               when 'day'   then (now() at time zone p_tz)::date
               when 'month' then date_trunc('month', now() at time zone p_tz)::date
               else date '1970-01-01'
           end
$$;

-- Запас времени для автопродляемых подписок: платёж продления может прийти позже ends_at на минуты.
-- Один источник правды: используют и v_user_plan, и воркер истечения. Менять новой миграцией.
create or replace function billing.renewal_grace() returns interval
language sql immutable as $$ select interval '1 hour' $$;

-- v_user_plan: добавлены колонки подписки-победителя (в конец, прежние колонки не менялись).
-- У автопродляемых подписок доступ держится ещё renewal_grace() после ends_at.
create or replace view billing.v_user_plan as
select u.id                             as user_id,
       coalesce(best.plan_code, 'free') as plan_code,
       best.ends_at                     as plan_ends_at,
       best.id                          as subscription_id,
       best.auto_renew                  as auto_renew,
       best.source                      as source
from hub.users u
left join lateral (
    select s.id, s.plan_code, s.ends_at, s.auto_renew, s.source
    from billing.subscriptions s
    join billing.plans p on p.code = s.plan_code
    where s.user_id = u.id
      and s.status = 'active'
      and s.starts_at <= now()
      and (s.ends_at is null
           or s.ends_at + (case when s.auto_renew then billing.renewal_grace() else interval '0' end) > now())
    order by p.rank desc, s.ends_at desc nulls first, s.id desc
    limit 1
) best on true;

-- v_user_features: добавлена колонка period (в конец).
create or replace view billing.v_user_features as
select up.user_id,
       f.key  as feature_key,
       f.kind,
       coalesce(o.enabled, pf.enabled, false) as enabled,
       case when o.feature_key is not null then o.int_limit else pf.int_limit end as int_limit,
       f.period
from billing.v_user_plan up
cross join billing.features f
left join billing.plan_features pf
       on pf.plan_code = up.plan_code and pf.feature_key = f.key
left join billing.user_feature_overrides o
       on o.user_id = up.user_id and o.feature_key = f.key
      and (o.expires_at is null or o.expires_at > now());

-- Защита целостности (бизнес-правила остаются в API):
--  * у пользователя не бывает двух активных автопродляемых подписок на один тариф (гонка двух оплат);
--  * награда за приглашение выдаётся один раз: ключ идемпотентности лежит в provider_subscription_id.
create unique index if not exists subscriptions_one_auto_renew_per_plan
    on billing.subscriptions (user_id, plan_code) where status = 'active' and auto_renew;
create unique index if not exists subscriptions_referral_once
    on billing.subscriptions (provider_subscription_id) where source = 'referral';

-- Очистка опубликованных записей outbox идёт по published_at.
create index if not exists outbox_published_at_idx on hub.outbox (published_at) where published_at is not null;

-- ---------- hub: события и создание пользователя ----------

-- Единый конверт события. id один и тот же при повторной публикации: по нему консьюмеры дедуплицируют.
create or replace function hub.emit_event(p_topic text, p_user_id bigint, p_data jsonb default '{}'::jsonb) returns uuid
language plpgsql as $$
declare
    v_id uuid := gen_random_uuid();
begin
    insert into hub.outbox (topic, payload) values (
        p_topic,
        jsonb_build_object(
            'id', v_id,
            'v', 1,
            'topic', p_topic,
            'ts', to_char(now() at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'),
            'user_id', p_user_id,
            'data', coalesce(p_data, '{}'::jsonb)
        )
    );
    return v_id;
end;
$$;

-- Найти или создать пользователя; возвращает признак создания. Реферальный код учитывается только в ветке создания
-- (внутри той же блокировки): существующего пользователя перепривязать нельзя, самореферал невозможен —
-- у только что созданного пользователя ещё нет приглашённых и своего кода никто не знает.
-- Создание пишет события user.created и (если реферал принят) referral.attributed в той же транзакции.
-- username: NULL = не менять; display_name — только при создании.
create or replace function hub.ensure_user_ex(
    p_provider      text,
    p_external_id   text,
    p_username      text default null,
    p_display_name  text default null,
    p_referral_code text default null
) returns table (uid bigint, was_created boolean)
language plpgsql as $$
declare
    v_user_id  bigint;
    v_referrer bigint;
begin
    perform pg_advisory_xact_lock(hashtextextended('hub.ensure_user:' || p_provider || ':' || p_external_id, 0));

    select i.user_id into v_user_id
    from hub.identities i
    where i.provider = p_provider and i.external_id = p_external_id;

    if found then
        if p_username is not null then
            update hub.identities
               set username = p_username
             where provider = p_provider and external_id = p_external_id
               and username is distinct from p_username;
        end if;
        return query select v_user_id, false;
        return;
    end if;

    if p_referral_code is not null then
        select u.id into v_referrer
        from hub.users u
        where u.referral_code = p_referral_code and u.status = 'active';
    end if;

    insert into hub.users (display_name, referred_by) values (p_display_name, v_referrer) returning id into v_user_id;
    insert into hub.identities (user_id, provider, external_id, username)
    values (v_user_id, p_provider, p_external_id, p_username);
    insert into hub.user_settings (user_id) values (v_user_id);

    perform hub.emit_event('user.created', v_user_id, jsonb_build_object('provider', p_provider));
    if v_referrer is not null then
        perform hub.emit_event('referral.attributed', v_user_id, jsonb_build_object('referrer_user_id', v_referrer));
    end if;

    return query select v_user_id, true;
end;
$$;

-- Прежняя функция осталась с тем же поведением, теперь через ensure_user_ex.
create or replace function hub.ensure_user(
    p_provider     text,
    p_external_id  text,
    p_username     text default null,
    p_display_name text default null
) returns bigint
language sql as $$
    select uid from hub.ensure_user_ex(p_provider, p_external_id, p_username, p_display_name, null)
$$;
