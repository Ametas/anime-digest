-- Пауза между проверками истории серий относится к конкретной привязке источника.
alter table catalog.title_external_ids add column if not exists dub_history_after timestamptz;
