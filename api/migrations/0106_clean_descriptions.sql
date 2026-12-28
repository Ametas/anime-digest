-- Уже сохранённые описания: те же правила, что у новых (`clean_description` в api/crates/providers/src/text.rs). `[[слово]]` → слово; оригинал имени в
-- скобках («Рюк [リューク]», «Леви [Levi]») убираем; неразрывные, невидимые и лишние пробелы приводим в порядок. `[1]` и `[2024]` остаются.
-- Пропавшие из текста имена (`[character=1 имя]`) отсюда не вернуть: их принесёт очередное обновление тайтла из источника.
create or replace function pg_temp.clean_description(raw text) returns text language sql immutable as $$
    select nullif(btrim(
        regexp_replace(regexp_replace(regexp_replace(regexp_replace(regexp_replace(regexp_replace(regexp_replace(regexp_replace(raw,
            '\[\[([^\[\]]*)\]\]', '\1', 'g'),
            '\s*\[[^\[\]а-яёА-ЯЁ]*[\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af][^\[\]а-яёА-ЯЁ]*\]', '', 'g'),
            '(\m[А-ЯЁ][а-яёА-ЯЁ-]*)\s*\[[^\[\]а-яёА-ЯЁ]*[A-Za-z][^\[\]а-яёА-ЯЁ]*\]', '\1', 'g'),
            '«\[([^\[\]]*)\]»', '«\1»', 'g'),
            '[\u200b-\u200f\u00ad\ufeff\r]', '', 'g'),
            '[ \t\u00a0]+', ' ', 'g'),
            ' *\n *', E'\n', 'g'),
            '\n{3,}', E'\n\n', 'g'), E' \n'), '')
$$;

update catalog.titles set description = pg_temp.clean_description(description)
where description is distinct from pg_temp.clean_description(description);

-- Запись источника чистим тоже: из неё тайтл собирается заново, и старый текст вернулся бы.
update catalog.source_records set payload = jsonb_set(payload, '{description}', to_jsonb(pg_temp.clean_description(payload ->> 'description')))
where pg_temp.clean_description(payload ->> 'description') is distinct from payload ->> 'description'
  and pg_temp.clean_description(payload ->> 'description') is not null;
