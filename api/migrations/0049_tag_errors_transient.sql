-- Временные сбои поставщика (перегрузка, обрыв связи), записанные до появления метки `transient:`, помечаем ей задним числом: попытками тайтла они не считаются
-- (иначе тайтл, дважды упавший из-за 429/503, молча выпадает из выборки разметки). Повторный запуск ничего не меняет.
update catalog.tag_run_titles
   set error = 'transient: ' || error
 where error ~ '^(anthropic|gemini|deepseek) (answered (408|425|429|5[0-9][0-9]):|request failed:)'
   and error not like 'transient:%';
