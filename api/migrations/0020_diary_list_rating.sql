-- Фильтр списка дневника по своей оценке (1..10) входит в запоминаемый вид списка: на него переходят из статистики («оценок 9: 4»). null — любые. Идемпотентно.
alter table diary.settings add column if not exists list_rating smallint
    constraint settings_list_rating_check check (list_rating between 1 and 10);
