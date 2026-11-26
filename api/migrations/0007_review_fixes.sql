-- Правки по итогам ревью схемы (db/REVIEW.md). Применённые миграции не правим: только новая.

-- referral_code: 10 hex-символов — это 40 бит, и по парадоксу дней рождения при миллионе пользователей
-- ожидается около 0,45 коллизии (при 10 млн — десятки). UNIQUE не даст сохранить дубль, но INSERT нового
-- пользователя (в том числе внутри hub.ensure_user) упадёт ошибкой. Теперь генератор пробует до 5 раз и
-- берёт код, которого ещё нет. Гонка «проверили — вставили» остаётся, но для неё нужны два одновременных
-- одинаковых кода из 2^40, а UNIQUE по-прежнему страхует.
-- Формат кода и «короткий» не меняются.
create or replace function hub.gen_referral_code() returns text
language plpgsql volatile as $$
declare
    v_code text;
    v_try  integer := 0;
begin
    loop
        v_code := substr(replace(gen_random_uuid()::text, '-', ''), 1, 10);
        v_try := v_try + 1;
        exit when v_try >= 5 or not exists (select 1 from hub.users where referral_code = v_code);
    end loop;
    return v_code;
end;
$$;
