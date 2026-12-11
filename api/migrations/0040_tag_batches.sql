-- Боевая разметка каталога пакетами (Message Batches API Anthropic, −50 % цены): прогон `mode = 'batch'` отправляет тайтлы пакетами, а результаты забирает
-- фоновая задача, когда пакеты закончились. В компактном ответе нет уверенности и источника тега (они нужны только пилоту), поэтому колонки допускают NULL.
-- Идемпотентно.

alter table catalog.tag_runs
    add column if not exists mode text not null default 'pilot' constraint tag_runs_mode_check check (mode in ('pilot', 'batch'));

alter table catalog.title_tags alter column confidence drop not null;
alter table catalog.title_tags alter column source drop not null;

-- Пакеты прогона у поставщика: прогон может состоять из нескольких пакетов (потолок пакета ограничен), состояние каждого опрашивается отдельно.
create table if not exists catalog.tag_run_batches (
    run_id   bigint  not null references catalog.tag_runs (id) on delete cascade,
    batch_id text    not null,
    requests integer not null constraint tag_run_batches_requests_check check (requests > 0),
    state    text    not null default 'in_progress' constraint tag_run_batches_state_check check (state in ('in_progress', 'ended')),
    primary key (run_id, batch_id)
);
