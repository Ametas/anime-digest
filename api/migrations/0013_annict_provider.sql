-- Annict — пятый источник метаданных каталога (японская база с английскими названиями и id MyAnimeList). Реестр источников расширяется строкой;
-- остальное (соответствия id, записи источников, карантин) к этому коду уже готово. Идемпотентно и мгновенно.
insert into catalog.providers (code, name) values ('annict', 'Annict') on conflict (code) do nothing;
