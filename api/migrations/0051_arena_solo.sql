-- Одиночный режим арены (R6): когда подключена одна модель (например, только DeepSeek), диалог идёт с одной стороной «A» без слепого сравнения,
-- а оценка — «хорошо» или «плохо» ответа этой модели. У такого диалога нет второй модели (`model_b is null`), и у его ходов нет стороны «B».
-- Правила режима (когда он включается, какие оценки допустимы) — в API; здесь только целостность. Идемпотентно.
alter table arena.battles alter column model_b drop not null;

alter table arena.battles drop constraint if exists battles_models_check;
alter table arena.battles
    add constraint battles_models_check check (model_b is null or model_a <> model_b);

alter table arena.battles drop constraint if exists battles_vote_check;
alter table arena.battles
    add constraint battles_vote_check check (
        vote is null
        or (model_b is not null and vote in ('a', 'b', 'tie', 'bad'))
        or (model_b is null and vote in ('good', 'bad'))
    );

-- у стороны «B» одиночного диалога нет ни ответа, ни ошибки
alter table arena.turns drop constraint if exists turns_b_check;
alter table arena.turns
    add constraint turns_b_check check (reply_b is null or error_b is null);
