-- Реплики наград переходят с голосов на маскотов сервиса (общий список `anime_mascots`): witty → kai (игривый, мужской род),
-- warm → aya, dramatic → yuki (рассказчик). У Рэй своих реплик пока нет. Повторный запуск ничего не меняет: старых ключей уже нет.
update diary.achievement_rules
set replies = jsonb_strip_nulls(jsonb_build_object(
        'kai', replies -> 'witty',
        'aya', replies -> 'warm',
        'yuki', replies -> 'dramatic'))
where replies ?| array['witty', 'warm', 'dramatic'];
