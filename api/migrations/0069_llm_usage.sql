-- Расход языковых моделей по дням: подключение и хвост ключа, модель, назначение. Пишет счётчик клиента (services/llm/usage.rs).
create table if not exists arena.llm_usage (
    day date not null,
    connection text not null,
    -- последние четыре знака ключа: после замены ключа расходы старого и нового видны отдельно
    key_tail text not null default '',
    model text not null,
    purpose text not null,
    -- false — цена в момент запроса была неизвестна: стоимость оценивается по нынешней
    priced boolean not null,
    requests bigint not null default 0,
    failures bigint not null default 0,
    input bigint not null default 0,
    output bigint not null default 0,
    cache_read bigint not null default 0,
    cache_write bigint not null default 0,
    cost numeric(14,6) not null default 0,
    primary key (day,connection,key_tail,model,purpose,priced)
);

-- Цены моделей подключения, доллары за миллион токенов: {"модель": {"input": 1, "output": 2, "cache_read": 0.1}}.
alter table arena.llm_connections add column if not exists prices jsonb not null default '{}';

-- Прошлые расходы, которые уже сохранены: ходы арены и разметка тегов. Чат сайта и канал раньше не считались.
insert into arena.llm_usage(day,connection,model,purpose,priced,requests,failures,input,output,cache_read,cache_write,cost)
select (at at time zone 'Europe/Moscow')::date,case when position(':' in model)>0 then split_part(model,':',1) else 'anthropic' end,
    model,purpose,cost is not null,count(*),count(*) filter (where usage is null),
    coalesce(sum((usage->>'input')::bigint),0),coalesce(sum((usage->>'output')::bigint),0),
    coalesce(sum((usage->>'cache_read')::bigint),0),coalesce(sum((usage->>'cache_write')::bigint),0),coalesce(sum(cost),0)
from (
    select t.created_at as at,b.model_a as model,'arena' as purpose,t.usage_a as usage,t.cost_a as cost
    from arena.turns t join arena.battles b on b.id=t.battle_id
    union all
    select t.created_at,b.model_b,'arena',t.usage_b,t.cost_b
    from arena.turns t join arena.battles b on b.id=t.battle_id where b.model_b is not null
    union all
    select r.created_at,g.model,'tags',r.usage,r.cost
    from catalog.tag_run_titles r join catalog.tag_runs g on g.id=r.run_id
) old group by 1,2,3,4,5
on conflict do nothing;
