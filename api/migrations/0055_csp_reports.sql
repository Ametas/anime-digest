-- Отчёты браузеров о нарушениях политики CSP сайта (S1, docs/web-design.md §6.5а).
-- Одна строка — одна сигнатура (директива, что заблокировано, раздел сайта): сырой поток отчётов не храним, только счётчик и время.
-- Ограничения (размер, число строк, частота уведомлений) — в API, не здесь.
create table if not exists hub.csp_reports (
    id bigint generated always as identity primary key,
    signature text not null unique check (length(signature) <= 600),
    directive text not null check (length(directive) <= 64),
    -- Заблокированный ресурс: `inline`, `eval`, `data`, `blob` или только origin чужого адреса (без пути и запроса).
    blocked text not null check (length(blocked) <= 200),
    -- Раздел сайта: первый сегмент пути документа (`/anime`, `/diary`, `/admin`), без идентификаторов и запроса.
    section text not null check (length(section) <= 64),
    -- Откуда сработало: origin файла скрипта, если браузер его сообщил.
    source text not null default '' check (length(source) <= 200),
    -- Начало кода, который браузер не дал исполнить (`script-sample`), до 80 знаков.
    sample text not null default '' check (length(sample) <= 80),
    count bigint not null default 1 check (count > 0),
    first_seen timestamptz not null default now(),
    last_seen timestamptz not null default now()
);

create index if not exists csp_reports_last_seen on hub.csp_reports (last_seen desc);
