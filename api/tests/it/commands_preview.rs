//! Команды дневника: фраза и правки → «было → станет» (`docs/voice-commands.md`, «Контракт черновика»). Каждая строка ответа записана как
//! «r1 101: 12 watching → 14 watching», вопрос — «r1? код варианты {намерение} =число» (`common::commands::shown`).

use axum::http::Method;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{
    TOK_DIARY,
    commands::{SPEAKER, Stand, Talk, draft_of},
    mock::{Mock, Reply},
};

#[track_caller]
fn check(got: Vec<String>, want: &[&str], text: &str) {
    assert_eq!(got, want, "{text}");
}

/// Таблица фраз документа: набор А, сезон один.
#[sqlx::test]
async fn phrases_of_the_document(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    let mut talk = Talk::new(&stand).await;
    for (text, want) in [
        (
            "Ещё две серии Фрирен",
            "r1 101: 12 watching ★8 → 14 watching ★8",
        ),
        (
            "Two more episodes of Frieren",
            "r1 101: 12 watching ★8 → 14 watching ★8",
        ),
        (
            "Посмотрел серию Фрирен",
            "r1 101: 12 watching ★8 → 13 watching ★8",
        ),
        (
            "Посмотрел пять серий Фрирен",
            "r1 101: 12 watching ★8 → 17 watching ★8",
        ),
        (
            "Фрирен на пятнадцатой серии",
            "r1 101: 12 watching ★8 → 15 watching ★8",
        ),
        (
            "Посмотрел пятую серию Фрирен",
            "r1 101: 12 watching ★8 → 5 watching ★8",
        ),
        (
            "Минус одна серия Фрирен",
            "r1 101: 12 watching ★8 → 11 watching ★8",
        ),
        (
            "Досмотрел Фрирен",
            "r1 101: 12 watching ★8 → 28 completed ★8",
        ),
        (
            "Магическую битву до конца, оценка девять",
            "r1 202: 18 watching → 23 completed ★9",
        ),
        ("Верни Фрирен в планы", "r1 101: 12 watching ★8 → 0 planned"),
        (
            "Смотрю Фрирен",
            "r1 101: 12 watching ★8 → 12 watching ★8 (уже так)",
        ),
        ("Отложи Фрирен", "r1 101: 12 watching ★8 → 12 on_hold ★8"),
        ("Бросил Фрирен", "r1 101: 12 watching ★8 → 12 dropped ★8"),
        (
            "Фрирен, девять из десяти",
            "r1 101: 12 watching ★8 → 12 watching ★9",
        ),
        (
            "Убери оценку Фрирен",
            "r1 101: 12 watching ★8 → 12 watching",
        ),
        ("Ковбоя Бибопа в планы", "r1 303: нет → 0 planned"),
        ("Бросил Ковбоя Бибопа", "r1 303: нет → 0 dropped"),
        (
            "Посмотрел пять серий Ковбоя Бибопа",
            "r1 303: нет → 5 watching",
        ),
        (
            "Ещё две серии Ковбоя Бибопа",
            r#"r1? start_from_zero 303 {"delta":2}"#,
        ),
        (
            "Ковбой Бибоп, девять из десяти",
            "r1? rating_needs_status 303 =9",
        ),
        (
            "Досмотрел Тестовый онгоинг",
            r#"r1? ongoing_end 306 {"status":"completed"}"#,
        ),
        ("Моб Психо 100 в планы", "r1 304: нет → 0 planned"),
        ("Ты и я в планы", "r1 305: нет → 0 planned"),
        ("Фрирен 9", "r1? episode_or_rating 101 =9"),
        // пределы и противоречия — ошибка строки, значение не округляем
        (
            "Ещё двадцать серий Фрирен",
            "r1 101: 12 watching ★8 → нет !progress_above_ceiling",
        ),
        (
            "Тестовый онгоинг на восьмой серии",
            "r1 306: 5 watching → нет !progress_above_ceiling",
        ),
        (
            "Минус тринадцать серий Фрирен",
            "r1 101: 12 watching ★8 → нет !progress_negative",
        ),
        (
            "Фрирен одиннадцать баллов",
            "r1 101: 12 watching ★8 → нет !rating_range",
        ),
        (
            "Фрирен в планы, оценка девять",
            "r1 101: 12 watching ★8 → нет !rating_on_planned",
        ),
        (
            "Убери оценку Ковбой Бибоп",
            "r1 303: нет → нет !not_in_diary",
        ),
        ("Поставь девять", "! no_title"),
        ("Фрирен", "! no_action"),
        ("Удали Фрирен из дневника", "! unsupported_delete"),
        ("Убери Фрирен", "! unsupported_delete"),
        ("Не закончил Фрирен", "! negated"),
        ("Записать", "* press_save"),
        ("Фрирен и Ковбой Бибоп, девять из десяти", "! shared_rating"),
    ] {
        check(talk.fresh(text).await, &[want], text);
    }
}

/// Полный набор из документа: пример ответа контракта поле в поле.
#[sqlx::test]
async fn the_answer_of_the_contract(pool: PgPool) {
    let stand = Stand::documented(pool, true).await;
    let mut talk = Talk::new(&stand).await;
    let got = talk
        .say("Ещё две серии Фрирен, второй сезон Магической битвы до конца и поставь девять, и что-нибудь ещё")
        .await;
    check(
        got,
        &[
            "r2 202: 18 watching → 23 completed ★9",
            r#"r1? choose_season 101, 102 {"delta":2}"#,
            "! unclear",
        ],
        "пример",
    );
    let mut body = talk.last.clone();
    let at = body["rows"][0]["updated_at"].take();
    let stored: DateTime<Utc> =
        sqlx::query_scalar("select updated_at from diary.entries where title_id = 202")
            .fetch_one(&stand.db)
            .await
            .unwrap();
    assert_eq!(at.as_str().unwrap().parse(), Ok(stored), "версия точная");
    assert_eq!(
        body["rows"][0],
        json!({
            "id": "r2", "action": "patch", "title_id": 202, "source": null, "external_id": null, "display_name": "Магическая битва 2",
            "year": 2023, "season": 2, "part": null, "image_url": null, "episodes_total": 23, "ceiling": 23,
            "intent": {"status": "completed", "rating": 9}, "before": {"progress": 18, "status": "watching", "rating": null},
            "updated_at": null, "patch": {"status": "completed", "rating": 9},
            "after": {"progress": 23, "status": "completed", "rating": 9}, "changed": ["progress", "status", "rating"],
            "dates_reset": false, "issue": null, "included": true
        })
    );
    assert_eq!(
        body["questions"][0],
        json!({
            "id": "r1", "code": "choose_season", "query": "Фрирен", "intent": {"delta": 2}, "value": null, "choices": [], "rows": [],
            "more": false, "options": [
                {"title_id": 101, "display_name": "Провожающая в последний путь Фрирен", "season": 1, "part": null, "year": 2023,
                 "episodes_total": 28, "in_diary": "watching", "progress": 12, "image_url": null},
                {"title_id": 102, "display_name": "Провожающая в последний путь Фрирен 2", "season": 2, "part": null, "year": 2026,
                 "episodes_total": 10, "in_diary": null, "progress": null, "image_url": null}
            ]
        })
    );
    assert_eq!(
        body["unparsed"],
        json!([{"code": "unclear", "start": 79, "end": 95}])
    );
    // вопрос становится строкой под тем же номером, поправка считается от прежней базы
    check(
        talk.edit(json!({"id": "r1", "select": {"title_id": 101}}))
            .await,
        &[
            "r1 101: 12 watching ★8 → 14 watching ★8",
            "r2 202: 18 watching → 23 completed ★9",
        ],
        "выбор",
    );
    talk.focus = json!("r1");
    talk.field = json!("delta");
    check(
        talk.say("Нет, Фрирен три серии").await,
        &[
            "r1 101: 12 watching ★8 → 15 watching ★8",
            "r2 202: 18 watching → 23 completed ★9",
        ],
        "поправка",
    );
    assert_eq!(talk.last["rows"][0]["intent"], json!({"delta": 3}));
    assert_eq!(talk.last["rows"][0]["patch"], json!({"progress": 15}));
}

/// Вопросы и ответы на них кнопкой: фраза, ответ, результат.
#[sqlx::test]
async fn questions_are_answered_by_a_choice(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    sqlx::query("update diary.entries set progress = 2 where title_id = 202")
        .execute(&stand.db)
        .await
        .unwrap();
    let mut talk = Talk::new(&stand).await;
    for (text, choice, want) in [
        (
            "Ещё две серии Ковбоя Бибопа",
            "start_zero",
            &["r1 303: нет → 2 watching"][..],
        ),
        ("Ещё две серии Ковбоя Бибопа", "skip", &[]),
        (
            "Посмотрел три серии Магической битвы",
            "delta",
            &["r1 202: 2 watching → 5 watching"],
        ),
        (
            "Посмотрел три серии Магической битвы",
            "total",
            &["r1 202: 2 watching → 3 watching"],
        ),
        (
            "Досмотрел Тестовый онгоинг",
            "aired",
            &["r1 306: 5 watching → 7 watching"],
        ),
        (
            "Досмотрел Тестовый онгоинг",
            "complete",
            &["r1 306: 5 watching → 7 completed"],
        ),
        (
            "Фрирен 9",
            "episode",
            &["r1 101: 12 watching ★8 → 9 watching ★8"],
        ),
        (
            "Фрирен 9",
            "rating",
            &["r1 101: 12 watching ★8 → 12 watching ★9"],
        ),
        (
            "Ковбой Бибоп, девять из десяти",
            "complete",
            &["r1 303: нет → 26 completed ★9"],
        ),
        (
            "Ковбой Бибоп, девять из десяти",
            "start_watching",
            &["r1 303: нет → 0 watching ★9"],
        ),
        ("Ковбой Бибоп, девять из десяти", "skip", &[]),
    ] {
        talk.fresh(text).await;
        let offered = talk.last["questions"][0]["choices"].as_array().unwrap();
        assert!(offered.contains(&json!(choice)), "{text}: {offered:?}");
        // пересчёт вопроса не меняет
        let asked = talk.last.clone();
        talk.edit(json!({"refresh": true})).await;
        assert_eq!(talk.last, asked, "{text}");
        let case = format!("{text} → {choice}");
        check(
            talk.edit(json!({"id": "r1", "choice": choice})).await,
            want,
            &case,
        );
        // ответ не переспрашивают
        check(talk.edit(json!({"refresh": true})).await, want, &case);
    }
}

#[sqlx::test]
async fn the_end_of_a_title_of_unknown_length_is_asked_about(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    stand
        .run(
            "update catalog.titles set episodes_total = null, episodes_aired = 0 where id = $1",
            303,
        )
        .await;
    let mut talk = Talk::new(&stand).await;
    talk.say("Досмотрел Ковбоя Бибопа").await;
    let q = &talk.last["questions"][0];
    assert_eq!(
        (&q["code"], &q["choices"]),
        (&json!("ongoing_end"), &json!(["complete"]))
    );
    check(
        talk.edit(json!({"id": "r1", "choice": "complete"})).await,
        &["r1 303: нет → 0 completed"],
        "количество серий не выдумываем",
    );
    let aired = json!({"id": "r1", "choice": "aired"});
    talk.fresh("Досмотрел Ковбоя Бибопа").await;
    let body = json!({"lang": "ru", "edit": aired, "draft": draft_of(&talk.last)});
    assert_eq!(talk.send(body).await.status, 400);
}

/// Ответы словами на открытый черновик.
#[sqlx::test]
async fn replies_change_the_open_draft(pool: PgPool) {
    let stand = Stand::documented(pool, true).await;
    let mut talk = Talk::new(&stand).await;
    let frieren = |n: i32| format!("r1 101: 12 watching ★8 → {n} watching ★8");
    for (start, reply, want) in [
        (
            "Ещё две серии Фрирен",
            "первый",
            &[frieren(14).as_str()][..],
        ),
        ("Ещё две серии Фрирен", "первый сезон", &[&frieren(14)]),
        ("Ещё две серии Фрирен", "2023 год", &[&frieren(14)]),
        (
            "Ещё две серии Фрирен",
            "2026 год",
            &[r#"r1? start_from_zero 102 {"delta":2}"#],
        ),
        ("Посмотрел пять серий Фрирен", "первый", &[&frieren(17)]),
        (
            "первый сезон Фрирен ещё две серии",
            "Нет, три",
            &[&frieren(15)],
        ),
        (
            "первый сезон Фрирен на 14 серии",
            "Нет, три",
            &[&frieren(3)],
        ),
        (
            "первый сезон Фрирен на 14 серии",
            "минус одна",
            &[&frieren(11)],
        ),
        (
            "первый сезон Фрирен на 14 серии",
            "нет, второй сезон",
            &["r1 102: нет → нет !progress_above_ceiling"],
        ),
        (
            "первый сезон Фрирен в планы",
            "нет, второй сезон Фрирен",
            &["r1 102: нет → 0 planned"],
        ),
        (
            "первый сезон Фрирен ещё две серии",
            "поставь девять",
            &["r1 101: 12 watching ★8 → 14 watching ★9"],
        ),
        (
            "первый сезон Фрирен ещё две серии",
            "Фрирен до конца",
            &["r1 101: 12 watching ★8 → 28 completed ★8"],
        ),
        (
            "первый сезон Фрирен до конца",
            "ещё две серии",
            &[&frieren(14)],
        ),
        (
            "первый сезон Фрирен ещё две серии, оценка девять",
            "Нет, три",
            &[r#"r1? episode_or_rating 101 {"delta":2,"rating":9} =3"#],
        ),
        (
            "первый сезон Фрирен ещё две серии",
            "Убери Фрирен",
            &[&format!("{} (исключена)", frieren(14))],
        ),
        (
            "первый сезон Фрирен ещё две серии",
            "Ковбоя Бибопа в планы",
            &[&frieren(14), "r2 303: нет → 0 planned"],
        ),
        (
            "первый сезон Фрирен ещё две серии",
            "записать",
            &[&frieren(14), "* press_save"],
        ),
        (
            "первый сезон Фрирен ещё две серии",
            "нет",
            &[&frieren(14), "* kept"],
        ),
        (
            "первый сезон Фрирен ещё две серии",
            "отмена",
            &["* cancelled"],
        ),
        (
            "Ковбой Бибок в планы",
            "Ковбой Бибоп",
            &["r1 303: нет → 0 planned"],
        ),
    ] {
        talk.fresh(start).await;
        check(talk.say(reply).await, want, &format!("{start} / {reply}"));
    }
    // возврат исключённой
    talk.fresh("первый сезон Фрирен ещё две серии").await;
    talk.say("Убери Фрирен").await;
    check(talk.say("Верни Фрирен").await, &[&frieren(14)], "верни");
}

#[sqlx::test]
async fn several_rows_need_to_know_which_one(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    let mut talk = Talk::new(&stand).await;
    let start = "Ещё две серии Фрирен, Магическую битву до конца";
    let rows = [
        "r1 101: 12 watching ★8 → 14 watching ★8",
        "r2 202: 18 watching → 23 completed",
    ];
    check(talk.say(start).await, &rows, start);
    let rated = ["r1 101: 12 watching ★8 → 14 watching ★9", rows[1]];
    let asked = [rows[0], rows[1], "r3? rating_target r1, r2 =9"];
    check(talk.say("поставь девять").await, &asked, "какой тайтл");
    let question = talk.last.clone();
    check(
        talk.edit(json!({"id": "r1", "set": {"rating": 9}})).await,
        &rated,
        "кнопкой",
    );
    for reply in ["первый", "Фрирен"] {
        talk.last = question.clone();
        check(talk.say(reply).await, &rated, reply);
    }
    talk.last = question.clone();
    check(
        talk.say("Убери Фрирен").await,
        &[
            "r1 101: 12 watching ★8 → 14 watching ★8 (исключена)",
            rows[1],
            "r3? rating_target r1, r2 =9",
        ],
        "исключение вопроса не снимает",
    );
    // не только оценка
    talk.fresh(start).await;
    check(
        talk.say("минус одна").await,
        &[rows[0], rows[1], r#"r3? row_target r1, r2 {"delta":-1}"#],
        "минус одна",
    );
    talk.focus = json!("r1");
    talk.fresh(start).await;
    talk.focus = json!("r1");
    check(
        talk.say("минус одна").await,
        &["r1 101: 12 watching ★8 → 11 watching ★8", rows[1]],
        "строка в фокусе",
    );
    // общая оценка при другом общем намерении
    check(
        talk.fresh("Фрирен и Магическая битва до конца, оценка девять")
            .await,
        &[
            "r1 101: 12 watching ★8 → 28 completed ★8",
            rows[1],
            "r3? rating_target r1, r2 =9",
        ],
        "общая оценка",
    );
}

#[sqlx::test]
async fn cards_are_edited_by_value_and_by_name(pool: PgPool) {
    let stand = Stand::documented(pool, true).await;
    let mut talk = Talk::new(&stand).await;
    talk.say("первый сезон Фрирен ещё две серии, Ковбой Бибок в планы")
        .await;
    for (edit, want) in [
        (
            json!({"id": "r1", "set": {"progress": 15}}),
            "r1 101: 12 watching ★8 → 15 watching ★8",
        ),
        (
            json!({"id": "r1", "set": {"rating": null}}),
            "r1 101: 12 watching ★8 → 15 watching",
        ),
        (
            json!({"id": "r1", "set": {"status": "completed"}}),
            "r1 101: 12 watching ★8 → 28 completed",
        ),
        (
            json!({"id": "r1", "set": {"status": "planned"}}),
            "r1 101: 12 watching ★8 → 0 planned",
        ),
        (
            json!({"id": "r1", "select": {"title_id": 102}}),
            "r1 102: нет → 0 planned",
        ),
        (
            json!({"id": "r2", "query": "Ковбой Бибоп", "year": 1998}),
            "r2 303: нет → 0 planned",
        ),
    ] {
        let got = talk.edit(edit.clone()).await;
        assert!(got.contains(&want.to_string()), "{edit}: {got:?}");
    }
    // возврат в планы стирает дату начала
    sqlx::query("update diary.entries set started_at = now() where title_id = 101")
        .execute(&stand.db)
        .await
        .unwrap();
    talk.fresh("первый сезон Фрирен в планы").await;
    assert_eq!(talk.last["rows"][0]["dates_reset"], json!(true));
    // второй выбор того же тайтла не заводит вторую карточку
    talk.fresh("первый сезон Фрирен ещё две серии, Агент 007 до конца")
        .await;
    check(
        talk.edit(json!({"id": "r2", "select": {"title_id": 101}}))
            .await,
        &["r1 101: 12 watching ★8 → 28 completed ★8"],
        "одна карточка на тайтл",
    );
}

#[sqlx::test]
async fn the_sixth_title_asks_to_split_the_command(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    let mut talk = Talk::new(&stand).await;
    let got = talk
        .say("Фрирен в планы, Магическую битву в планы, Ковбой Бибоп в планы, Моб Психо 100 в планы, Ты и я в планы, Тестовый онгоинг в планы")
        .await;
    assert_eq!(got.len(), 6, "{got:?}");
    assert_eq!(got[5], "! too_many");
    // номера уже сохранённых строк не повторяются
    let body = json!({"lang": "ru", "text": "Ковбой Бибоп в планы", "draft": {"last_id": 5}});
    assert_eq!(talk.send(body).await.body["rows"][0]["id"], "r6");
}

/// Запись изменили, пока окно было открыто.
#[sqlx::test]
async fn a_changed_entry_is_noticed(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    let mut talk = Talk::new(&stand).await;
    let row = "r1 101: 12 watching ★8 → 14 watching ★8";
    check(talk.say("Ещё две серии Фрирен").await, &[row], "начало");
    let draft = talk.last.clone();
    let run = async |sql: &'static str| {
        sqlx::query(sql).execute(&stand.db).await.unwrap();
    };
    // заметка двигает версию, но не то, что видел человек
    run("update diary.entries set note = 'из бота', updated_at = now() + interval '1 second' where title_id = 101").await;
    check(talk.edit(json!({"refresh": true})).await, &[row], "заметка");
    assert_ne!(
        talk.last["rows"][0]["updated_at"],
        draft["rows"][0]["updated_at"]
    );
    run("update diary.entries set progress = 13, updated_at = now() + interval '2 seconds' where title_id = 101").await;
    check(
        talk.edit(json!({"refresh": true})).await,
        &["r1 101: 13 watching ★8 → 15 watching ★8 !stale_entry"],
        "серия",
    );
    check(
        talk.edit(json!({"refresh": true})).await,
        &["r1 101: 13 watching ★8 → 15 watching ★8"],
        "подтверждение присылает новую версию",
    );
    // запись удалили: намерение «ещё две» снова спрашивает, номер серии предлагает создать
    run("delete from diary.entries where title_id = 101").await;
    talk.last = draft;
    check(
        talk.edit(json!({"refresh": true})).await,
        &[r#"r1? start_from_zero 101 {"delta":2}"#],
        "удалена",
    );
    // тайтл появился в дневнике, пока его собирались создать
    check(
        talk.fresh("Ковбой Бибоп в планы").await,
        &["r1 303: нет → 0 planned"],
        "нет записи",
    );
    stand.watch(303, "watching", 3).await;
    check(
        talk.edit(json!({"refresh": true})).await,
        &["r1 303: 3 watching → 0 planned !stale_entry"],
        "появилась",
    );
}

/// Номера в черновике прав не дают: скрытый, 18+, чужого вида и выдуманный тайтл неотличимы.
#[sqlx::test]
async fn forged_titles_are_not_found(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    for (id, set) in [
        (303, "is_hidden = true"),
        (304, "is_adult = true"),
        (305, "media_type = 'manga'"),
    ] {
        let sql = format!("update catalog.titles set {set} where id = {id}");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&stand.db)
            .await
            .unwrap();
    }
    let mut talk = Talk::new(&stand).await;
    for id in [303, 304, 305, 999_999, -1] {
        talk.last = json!({"questions": [], "rows": [
            {"id": "r1", "title_id": id, "source": null, "external_id": null, "intent": {"progress": 3}, "before": null, "updated_at": null,
             "included": true}
        ]});
        let got = talk.edit(json!({"refresh": true})).await;
        check(got, &[r#"r1? not_found {"progress":3}"#], &id.to_string());
    }
    // чужая запись в черновике ничего не раскрывает: база всегда своя
    let other = talk.app.user_id(SPEAKER + 1).await;
    sqlx::query("insert into diary.entries (user_id, title_id, status, progress) values ($1, 101, 'dropped', 3)")
        .bind(other)
        .execute(&stand.db)
        .await
        .unwrap();
    check(
        talk.fresh("Ещё две серии Фрирен").await,
        &["r1 101: 12 watching ★8 → 14 watching ★8"],
        "своя запись",
    );
}

/// Предпросмотр обещает ровно то, что сделают обычные ручки записи.
#[sqlx::test]
async fn saving_gives_what_the_preview_promised(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    let mut talk = Talk::new(&stand).await;
    for text in [
        "Ещё две серии Фрирен",
        "Фрирен, девять из десяти",
        "Отложи Фрирен",
        "Досмотрел Фрирен",
        "Минус одна серия Фрирен",
        "Убери оценку Фрирен",
        "Верни Фрирен в планы",
        "Фрирен на 28 серии, оценка семь",
        "Ковбоя Бибопа в планы",
        "Посмотрел пять серий Ковбоя Бибопа",
        "Посмотрел двенадцать серий Моб Психо 100",
        "Начал смотреть Ты и я",
    ] {
        talk.fresh(text).await;
        let row = talk.last["rows"][0].clone();
        let mut body: Value = row["patch"].clone();
        let saved = if row["action"] == "patch" {
            let path = format!("/v1/me/diary/entries/{}", row["title_id"]);
            let r = talk
                .app
                .call(
                    Method::PATCH,
                    &path,
                    Some(TOK_DIARY),
                    Some(SPEAKER),
                    Some(body),
                )
                .await;
            assert_eq!(r.status, 200, "{text}: {}", r.body);
            r.body
        } else {
            body["title_id"] = row["title_id"].clone();
            let r = talk
                .app
                .post("/v1/me/diary/entries", TOK_DIARY, SPEAKER, body)
                .await;
            assert_eq!(r.status, 201, "{text}: {}", r.body);
            r.body["entry"].clone()
        };
        for field in ["progress", "status", "rating"] {
            assert_eq!(saved[field], row["after"][field], "{text}: {field}");
        }
    }
}

/// Тайтла нет в каталоге, человек нашёл его у источника: команда добавляет только в планы и ничего не импортирует заранее.
#[sqlx::test]
async fn a_title_of_a_source_goes_only_to_the_plan(pool: PgPool) {
    const FOUND: &str = include_str!("../fixtures/providers/shikimori_search.json");
    let source = Mock::start().await;
    source.on("POST /api/graphql", vec![Reply::json(FOUND)]);
    let stand = Stand::documented(pool, false).await;
    let vars = [("SHIKIMORI_BASE_URL", source.url.as_str())];
    let mut talk = Talk::with_vars(&stand, &vars).await;
    let titles = talk.app.count("select count(*) from catalog.titles").await;
    check(
        talk.say("Ещё две серии Поднятие уровня").await,
        &[r#"r1? not_found {"delta":2}"#],
        "нет в каталоге",
    );
    assert!(source.seen().is_empty(), "сам разбор наружу не ходит");
    let select = json!({"id": "r1", "select": {"source": "shikimori", "external_id": "52299"}});
    check(
        talk.edit(select).await,
        &["r1 shikimori:52299: нет → нет !source_planned_only"],
        "прогресс не угадываем",
    );
    check(
        talk.edit(json!({"id": "r1", "set": {"status": "planned"}}))
            .await,
        &["r1 shikimori:52299: нет → 0 planned"],
        "в планы",
    );
    assert_eq!(talk.last["rows"][0]["action"], "create_from_source");
    assert_eq!(
        talk.app.count("select count(*) from catalog.titles").await,
        titles
    );
    let body = json!({"source": "shikimori", "external_id": "52299", "media": "anime", "status": "planned"});
    let added = talk
        .app
        .post("/v1/me/diary/entries/from-source", TOK_DIARY, SPEAKER, body)
        .await;
    assert_eq!(added.status, 201, "{}", added.body);
    // тайтл уже в каталоге и в дневнике: черновик видит это сам
    let id = &added.body["entry"]["title"]["id"];
    check(
        talk.edit(json!({"refresh": true})).await,
        &[&format!("r1 {id}: 0 planned → 0 planned !stale_entry")],
        "сопоставлен",
    );
}

/// Версия из черновика закрывает гонку: между предпросмотром и сохранением запись изменили.
#[sqlx::test]
async fn an_old_version_saves_nothing(pool: PgPool) {
    let stand = Stand::documented(pool, false).await;
    let mut talk = Talk::new(&stand).await;
    talk.say("Ещё две серии Фрирен").await;
    let version = talk.last["rows"][0]["updated_at"].clone();
    let save = async |body: Value| {
        let path = "/v1/me/diary/entries/101";
        talk.app
            .call(
                Method::PATCH,
                path,
                Some(TOK_DIARY),
                Some(SPEAKER),
                Some(body),
            )
            .await
    };
    let first = save(json!({"progress": 14, "expected_updated_at": version})).await;
    assert_eq!(
        (first.status.as_u16(), &first.body["progress"]),
        (200, &json!(14))
    );
    let events = talk.app.events("diary.entry_updated").await;
    let late = save(json!({"progress": 15, "expected_updated_at": version})).await;
    assert_eq!((late.status.as_u16(), late.code()), (409, "conflict"));
    // и тот же запрос повторно: ответ могли потерять, решает сверка
    let again = save(json!({"progress": 14, "expected_updated_at": version})).await;
    assert_eq!(again.status, 409);
    assert_eq!(talk.app.events("diary.entry_updated").await, events);
    let kept: i32 = sqlx::query_scalar("select progress from diary.entries where title_id = 101")
        .fetch_one(&stand.db)
        .await
        .unwrap();
    assert_eq!(kept, 14);
    let next = &first.body["updated_at"];
    assert_eq!(
        save(json!({"progress": 15, "expected_updated_at": next}))
            .await
            .status,
        200
    );
    assert_eq!(
        save(json!({"progress": 16})).await.status,
        200,
        "прежние клиенты версию не шлют"
    );
}
