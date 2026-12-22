-- Вечерние рубрики: «В фокусе недели» (понедельник), «За пределами популярного» (среда), «Что посмотреть на выходных» (пятница).
insert into hub.editorial_rubrics(code,weekdays) values ('focus','{1}'),('hidden','{3}'),('weekend','{5}') on conflict do nothing;
