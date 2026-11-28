-- Происхождение соответствия идентификаторов: тайтл или его идентификатор появился в каталоге, потому что пользователь добавил результат
-- живого поиска в дневник (`diary_add`). Остальные значения прежние. Допустимые значения расширяются; существующие строки не меняются.
--
-- Безопасно на непустой базе и идемпотентно: старое ограничение снимается мгновенно, новое добавляется как `not valid` (без полного
-- сканирования под тяжёлой блокировкой) и затем проверяется отдельно слабой блокировкой, которая не мешает чтению и записи.

alter table catalog.title_external_ids drop constraint if exists title_external_ids_origin_check;
alter table catalog.title_external_ids
    add constraint title_external_ids_origin_check
    check (origin in ('provider', 'crossref', 'manual', 'legacy', 'diary_add')) not valid;
alter table catalog.title_external_ids validate constraint title_external_ids_origin_check;
