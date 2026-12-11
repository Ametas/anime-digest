-- Версия системного промпта арены: сводка не должна смешивать прогоны со старым и новым образом. У уже сыгранных диалогов — 'v1'. Идемпотентно.
alter table arena.battles add column if not exists prompt_version text not null default 'v1';
