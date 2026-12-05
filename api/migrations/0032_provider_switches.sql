-- Переключатели источников каталога из админки (раздел «Каталог»). Строка есть, только если источник переключали вручную; нет строки — действует
-- значение из `.env` (`CATALOG_PROVIDERS`). Переключатель сильнее `.env`, но не сильнее политики источников и учётных данных: источник, который
-- политика не допускает или которому нет ключа, включить нельзя. API и воркер подхватывают изменение за секунды. Идемпотентно.
create table if not exists catalog.provider_switches (
    code       text        primary key,
    enabled    boolean     not null,
    updated_at timestamptz not null default now(),
    updated_by text
);
