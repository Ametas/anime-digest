//! Награды за поведение и тайтлы: правила из БД, выданное не пропадает, правила правятся из админки с аудитом.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::{Method, StatusCode};
use common::{
    Resp, TOK_ADMIN, TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki},
};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::io::Cursor;

const U: i64 = 9301;

async fn title(app: &TestApp, id: i64) -> i64 {
    app.seed(&Fixture::new(id, &format!("T{id}"), &format!("Т{id}"), "released").episodes(12, 12))
        .await
}

async fn entry(app: &TestApp, user: i64, title: i64, status: &str, progress: i32) {
    sqlx::query(
        "insert into diary.entries (user_id, title_id, status, progress) values ($1, $2, $3, $4)",
    )
    .bind(user)
    .bind(title)
    .bind(status)
    .bind(progress)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn collection(app: &TestApp, user: i64) -> Value {
    app.get("/v1/me/achievements", TOK_DIARY, user).await.body
}

fn find(v: &Value, code: &str) -> Value {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == code)
        .unwrap_or_else(|| panic!("нет {code}: {v}"))
        .clone()
}

async fn admin(app: &TestApp, m: Method, path: &str, body: Option<Value>) -> Resp {
    app.call(m, path, Some(TOK_ADMIN), None, body).await
}

fn rule(goal: i32) -> Value {
    json!({"kind": "planned_pile", "params": {}, "goal": goal, "rarity": "uncommon", "icon": "calendar",
           "title": "Вечный план", "condition": "Накопить тайтлы в планах", "enabled": true, "reason": "Проверка"})
}

#[sqlx::test]
async fn behaviour_awards_follow_visible_titles_and_are_never_taken_back(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let uid = app.user_id(U).await;
    // правило «Вечный план» на двух тайтлах вместо пятидесяти: правка данных, а не кода
    assert_eq!(
        admin(
            &app,
            Method::PUT,
            "/v1/admin/achievements/rules/eternal_plan",
            Some(rule(2))
        )
        .await
        .status,
        StatusCode::OK
    );
    let mut ids = Vec::new();
    for n in 0..2 {
        let id = title(&app, 91000 + n).await;
        entry(&app, uid, id, "planned", 0).await;
        ids.push(id);
    }
    let first = collection(&app, U).await;
    let plan = find(&first, "eternal_plan");
    assert_eq!(
        (
            plan["unlocked"].clone(),
            plan["progress"].clone(),
            plan["goal"].clone()
        ),
        (json!(true), json!(2), json!(2))
    );
    assert_eq!(
        plan["reveal"]["title"], "Вечный план",
        "после получения название и условие видны"
    );
    let at = plan["unlocked_at"].clone();
    assert!(at.is_string());
    sqlx::query("update catalog.titles set is_hidden = true where id = any($1)")
        .bind(&ids)
        .execute(&app.pool)
        .await
        .unwrap();
    let later = find(&collection(&app, U).await, "eternal_plan");
    assert_eq!(later["progress"], 0, "прогресс честный");
    assert_eq!(
        (later["unlocked"].clone(), later["unlocked_at"].clone()),
        (json!(true), at),
        "полученное не пропадает"
    );
    // у другого человека ничего не выдано, секреты закрыты
    let other = find(&collection(&app, U + 1).await, "secret_6");
    assert_eq!(
        (other["hidden"].clone(), other["reveal"].clone()),
        (json!(true), Value::Null)
    );
}

#[sqlx::test]
async fn early_drops_and_comebacks_come_from_statuses_and_events(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let uid = app.user_id(U).await;
    for n in 0..10 {
        let id = title(&app, 92000 + n).await;
        entry(&app, uid, id, "dropped", if n < 9 { 2 } else { 6 }).await; // девять до третьей серии, один позже
    }
    let early = find(&collection(&app, U).await, "secret_4");
    assert_eq!(early["hidden"], true, "девять из десяти: ещё закрыто");
    let ninth = title(&app, 92100).await;
    entry(&app, uid, ninth, "dropped", 3).await;
    assert_eq!(
        find(&collection(&app, U).await, "trial_run")["unlocked"],
        true
    );
    // вернулся: событие о том, что тайтл бросали, и теперь он досмотрен
    let back = title(&app, 92200).await;
    entry(&app, uid, back, "completed", 12).await;
    assert_eq!(find(&collection(&app, U).await, "secret_5")["hidden"], true);
    sqlx::query("insert into diary.events (user_id, title_id, kind, payload) values ($1, $2, 'status', '{\"from\":\"watching\",\"to\":\"dropped\"}')")
        .bind(uid)
        .bind(back)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        find(&collection(&app, U).await, "prodigal")["unlocked"],
        true
    );
}

#[sqlx::test]
async fn rules_are_edited_by_admins_only_validated_and_audited(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let path = "/v1/admin/achievements/rules";
    assert_eq!(
        app.call(Method::GET, path, Some(TOK_DIARY), Some(U), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.call(
            Method::PUT,
            &format!("{path}/eternal_plan"),
            Some(TOK_DIARY),
            Some(U),
            Some(rule(2))
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let list = admin(&app, Method::GET, path, None).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(
        list.body.as_array().unwrap().len(),
        20,
        "шесть правил о поведении и четырнадцать «Любимцев» из миграций"
    );
    let bad = |mut r: Value, key: &str, v: Value| {
        r[key] = v;
        r
    };
    for body in [
        bad(rule(2), "kind", json!("nope")),
        bad(rule(2), "params", json!({"x": 1})),
        bad(rule(2), "icon", json!("rocket")),
        bad(rule(2), "rarity", json!("divine")),
        bad(rule(2), "goal", json!(0)),
        bad(rule(2), "title", json!("  ")),
        bad(rule(2), "reason", json!("ж".repeat(201))),
    ] {
        assert_eq!(
            admin(
                &app,
                Method::PUT,
                &format!("{path}/eternal_plan"),
                Some(body.clone())
            )
            .await
            .status,
            StatusCode::BAD_REQUEST,
            "{body}"
        );
    }
    assert_eq!(
        admin(
            &app,
            Method::PUT,
            &format!("{path}/Bad-Code"),
            Some(rule(2))
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    // новое правило получает следующий номер и сразу появляется закрытым секретом
    let new = json!({"kind": "titles", "params": {"ids": ["1535"]}, "goal": 1, "rarity": "legendary", "icon": "paw",
                     "title": "Тетрадь", "condition": "Досмотреть «Тетрадь смерти»", "enabled": true, "reason": "Новая награда"});
    let made = admin(&app, Method::PUT, &format!("{path}/death_note"), Some(new)).await;
    assert_eq!(
        (made.status, made.body["position"].clone()),
        (StatusCode::OK, json!(21)),
        "{}",
        made.body
    );
    let items = collection(&app, U).await;
    assert_eq!(find(&items, "secret_21")["hidden"], true);
    assert!(
        !items.to_string().contains("death_note") && !items.to_string().contains("Тетрадь"),
        "закрытое не утекает"
    );
    // выключенное правило исчезает из коллекции, но остаётся в списке
    let off = json!({"kind": "returned", "params": {}, "goal": 1, "rarity": "rare", "icon": "heart", "title": "Блудный зритель", "condition": "Вернуться", "enabled": false, "reason": "Пауза"});
    assert_eq!(
        admin(&app, Method::PUT, &format!("{path}/prodigal"), Some(off))
            .await
            .status,
        StatusCode::OK
    );
    assert!(
        !collection(&app, U).await["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == "secret_5")
    );
    let n: i64 = sqlx::query_scalar(
        "select count(*) from hub.audit_log where action = 'achievement_rule.put'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(n, 2, "аудит по каждому изменению");
    // причина собирается сама из того, что поменялось; комментарий дописывается
    let reasons: Vec<String> = sqlx::query_scalar(
        "select after_data->>'reason' from hub.audit_log where action = 'achievement_rule.put' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(reasons[0], "Создана награда «Тетрадь». Новая награда");
    assert!(
        reasons[1].starts_with("Изменено: ")
            && reasons[1].contains("выключена")
            && reasons[1].ends_with(". Пауза"),
        "{reasons:?}"
    );
    // без комментария и без изменений журнал не засоряется; без комментария причина — только автотекст
    let mut same = json!({"kind": "returned", "params": {}, "goal": 1, "rarity": "rare", "icon": "heart", "title": "Блудный зритель", "condition": "Вернуться", "enabled": false});
    assert_eq!(
        admin(
            &app,
            Method::PUT,
            &format!("{path}/prodigal"),
            Some(same.clone())
        )
        .await
        .status,
        StatusCode::OK
    );
    same["enabled"] = json!(true);
    assert_eq!(
        admin(&app, Method::PUT, &format!("{path}/prodigal"), Some(same))
            .await
            .status,
        StatusCode::OK
    );
    let last: String = sqlx::query_scalar(
        "select after_data->>'reason' from hub.audit_log where action = 'achievement_rule.put' order by id desc limit 1",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(last, "Изменено: включена");
    let n: i64 = sqlx::query_scalar(
        "select count(*) from hub.audit_log where action = 'achievement_rule.put'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(n, 3, "повтор без изменений в аудит не идёт");
    // имена тайтлов и франшиз приходят вместе с правилом
    let list = admin(&app, Method::GET, path, None).await;
    let dn = list
        .body
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["code"] == "death_note")
        .unwrap();
    assert!(
        dn["titles"].is_array() && dn["titles"][0]["id"] == "1535",
        "{dn}"
    );
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(w, h, Rgba([180, 40, 120, 255])))
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
    out
}

async fn upload(app: &TestApp, token: &str, user: Option<i64>, body: Vec<u8>) -> Resp {
    let (status, headers, bytes) = app
        .raw(
            Method::PUT,
            "/v1/admin/achievements/icons",
            token,
            user,
            body,
        )
        .await;
    Resp {
        status,
        headers,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

fn custom_rule(icon_id: &str, kind: Value, params: Value, goal: i32) -> Value {
    json!({"kind": kind, "params": params, "goal": goal, "rarity": "epic", "icon": "custom", "icon_id": icon_id,
           "title": "Свой значок", "condition": "Условие своего значка", "hint": "Два сезона и никакой жалости",
           "replies": {"kai": "Хороший мальчик.", "yuki": "Так вершатся легенды."},
           "enabled": true, "reason": "Проверка"})
}

#[sqlx::test]
async fn an_uploaded_icon_is_cut_into_levels_validated_and_served_inside_the_frame(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert_eq!(
        upload(&app, TOK_DIARY, Some(U), png(1024, 1024))
            .await
            .status,
        StatusCode::FORBIDDEN,
        "только админ"
    );
    for bad in [
        png(1024, 512),
        png(256, 256),
        b"not an image".to_vec(),
        b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
    ] {
        assert_eq!(
            upload(&app, TOK_ADMIN, None, bad).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    let ok = upload(&app, TOK_ADMIN, None, png(1024, 1024)).await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
    assert_eq!(
        (ok.body["levels"].clone(), ok.body["width"].clone()),
        (json!(4), json!(1024))
    );
    let id = ok.body["id"].as_str().unwrap().to_string();

    // иконка, не привязанная к включённому правилу, не отдаётся
    let art = format!("/v1/achievements/art/{id}/epic");
    assert_eq!(
        app.get(&art, TOK_DIARY, U).await.status,
        StatusCode::NOT_FOUND
    );
    // custom требует icon_id и наоборот
    let rule = custom_rule(&id, json!("planned_pile"), json!({}), 1);
    let mut no_id = rule.clone();
    no_id["icon_id"] = Value::Null;
    let mut stray = rule.clone();
    stray["icon"] = json!("star");
    for body in [no_id, stray] {
        assert_eq!(
            admin(
                &app,
                Method::PUT,
                "/v1/admin/achievements/rules/eternal_plan",
                Some(body)
            )
            .await
            .status,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        admin(
            &app,
            Method::PUT,
            "/v1/admin/achievements/rules/eternal_plan",
            Some(rule)
        )
        .await
        .status,
        StatusCode::OK
    );
    let (status, headers, bytes) = app
        .raw(
            Method::GET,
            &format!("{art}?size=512"),
            TOK_DIARY,
            Some(U),
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "image/svg+xml");
    assert!(
        headers["cache-control"]
            .to_str()
            .unwrap()
            .contains("immutable")
    );
    let svg = String::from_utf8(bytes).unwrap();
    assert!(
        svg.contains("data:image/png;base64,") && svg.contains("<svg"),
        "иконка встроена в рамку: {svg:.120}"
    );
    assert_eq!(
        app.get(
            "/v1/achievements/art/00000000-0000-0000-0000-000000000000/epic",
            TOK_DIARY,
            U
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(&format!("/v1/achievements/art/{id}/divine"), TOK_DIARY, U)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let frames = admin(&app, Method::GET, "/v1/admin/achievements/frames", None).await;
    assert_eq!(frames.body.as_array().unwrap().len(), 6);
}

#[sqlx::test]
async fn hint_is_shown_while_closed_and_replies_and_art_only_after_receiving(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let uid = app.user_id(U).await;
    let id = upload(&app, TOK_ADMIN, None, png(1024, 1024)).await.body["id"]
        .as_str()
        .unwrap()
        .to_string();
    let put = admin(
        &app,
        Method::PUT,
        "/v1/admin/achievements/rules/eternal_plan",
        Some(custom_rule(&id, json!("planned_pile"), json!({}), 1)),
    )
    .await;
    assert_eq!(put.status, StatusCode::OK, "{}", put.body);
    let closed = find(&collection(&app, U).await, "secret_6");
    assert_eq!(closed["hint"], "Два сезона и никакой жалости");
    assert!(
        closed["reveal"].is_null() && closed["artwork_url"].is_null(),
        "закрытое не раскрывает ни реплик, ни картинки: {closed}"
    );
    entry(&app, uid, title(&app, 93000).await, "planned", 0).await;
    let open = find(&collection(&app, U).await, "eternal_plan");
    assert_eq!(open["reveal"]["replies"]["kai"], "Хороший мальчик.");
    assert!(open["reveal"]["replies"]["aya"].is_null());
    // реплики, сохранённые до маскотов (голоса witty/warm/dramatic), миграция 0059 переносит на маскотов; повторный запуск безвреден
    sqlx::query("update diary.achievement_rules set replies = $1 where code = 'eternal_plan'")
        .bind(json!({"witty": "Игриво.", "warm": "Тепло.", "dramatic": "Драматично."}))
        .execute(&app.pool)
        .await
        .unwrap();
    let sql = include_str!("../../migrations/0059_achievement_mascot_replies.sql");
    sqlx::raw_sql(sql).execute(&app.pool).await.unwrap();
    sqlx::raw_sql(sql).execute(&app.pool).await.unwrap();
    let moved = find(&collection(&app, U).await, "eternal_plan");
    assert_eq!(
        moved["reveal"]["replies"],
        json!({"kai": "Игриво.", "aya": "Тепло.", "yuki": "Драматично.", "rei": null}),
        "{moved}"
    );
    assert!(open["hint"].is_null());
    assert_eq!(
        open["artwork_url"],
        format!("/api/v1/achievements/art/{id}/epic?v=2")
    );
    let bad = custom_rule(&id, json!("planned_pile"), json!({}), 1);
    let mut long = bad.clone();
    long["replies"] = json!({"rei": "я".repeat(301)});
    assert_eq!(
        admin(
            &app,
            Method::PUT,
            "/v1/admin/achievements/rules/eternal_plan",
            Some(long)
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
}

#[sqlx::test]
async fn a_franchise_rule_counts_main_story_titles_only_and_the_picker_finds_titles(pool: PgPool) {
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let uid = app.user_id(U).await;
    let mut ids = Vec::new();
    for (n, name) in [
        (94001, "Zeta Saga"),
        (94002, "Zeta Saga 2"),
        (94003, "Zeta Saga Special"),
    ] {
        ids.push(
            app.seed(&Fixture::new(n, name, name, "released").episodes(12, 12))
                .await,
        );
    }
    let franchise: i64 =
        sqlx::query_scalar("insert into catalog.franchises default values returning id")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    for (i, id) in ids.iter().enumerate() {
        sqlx::query("insert into catalog.franchise_titles (title_id, franchise_id, side_story) values ($1, $2, $3)")
            .bind(id)
            .bind(franchise)
            .bind(i == 2)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    let rule = json!({"kind": "franchise_complete", "params": {"franchise_id": franchise, "all": true}, "goal": 1, "rarity": "legendary",
                      "icon": "paw", "title": "Сага", "condition": "Досмотреть основную историю саги", "enabled": true, "reason": "Проверка"});
    assert_eq!(
        admin(
            &app,
            Method::PUT,
            "/v1/admin/achievements/rules/zeta_saga",
            Some(rule)
        )
        .await
        .status,
        StatusCode::OK
    );
    let listed = admin(&app, Method::GET, "/v1/admin/achievements/rules", None).await;
    let saga = listed
        .body
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["code"] == "zeta_saga")
        .unwrap()
        .clone();
    assert_eq!(
        saga["franchise"]["name"], "Zeta Saga",
        "название франшизы — первого видимого тайтла: {saga}"
    );
    entry(&app, uid, ids[0], "completed", 12).await;
    let half = find(&collection(&app, U).await, "secret_21");
    assert_eq!(half["hidden"], true, "одна из двух частей основной истории");
    entry(&app, uid, ids[1], "completed", 12).await;
    assert_eq!(
        find(&collection(&app, U).await, "zeta_saga")["unlocked"],
        true,
        "спешл не нужен"
    );
    // подбор: название, внешний id Shikimori и франшиза
    let hits = admin(
        &app,
        Method::GET,
        "/v1/admin/achievements/titles?q=Zeta%20Saga",
        None,
    )
    .await;
    assert_eq!(hits.status, StatusCode::OK, "{}", hits.body);
    let first = &hits.body.as_array().unwrap()[0];
    assert!(
        first["shikimori_id"].is_string() && first["franchise_id"] == json!(franchise),
        "{first}"
    );
    assert_eq!(
        admin(&app, Method::GET, "/v1/admin/achievements/titles?q=z", None)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        app.call(
            Method::GET,
            "/v1/admin/achievements/titles?q=Zeta",
            Some(TOK_DIARY),
            Some(U),
            None
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn mascot_portraits_are_installed_once_and_leave_the_choice_of_an_admin_alone(pool: PgPool) {
    use anime_api::services::diary::achievements::portraits;
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool, &mock).await;
    let icon = async |code: &str| -> (String, Option<uuid::Uuid>) {
        sqlx::query_as("select icon, icon_id from diary.achievement_rules where code = $1")
            .bind(code)
            .fetch_one(&app.pool)
            .await
            .unwrap()
    };
    // администратор уже выбрал свою иконку одной награде
    sqlx::query("update diary.achievement_rules set icon = 'paw' where code = 'favorite_kai_1'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(portraits::install(&app.pool).await.unwrap(), 12);
    assert_eq!(icon("favorite_kai_1").await, ("paw".into(), None));
    let (kind, id) = icon("favorite_aya_2").await;
    assert_eq!(kind, "custom");

    // открытая награда показывает портрет, секретная до получения — только рамку
    let items = collection(&app, U).await;
    let open = find(&items, "favorite_aya_2");
    assert_eq!(
        open["artwork_url"],
        format!("/api/v1/achievements/art/{}/epic?v=2", id.unwrap())
    );
    let hidden = items["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["hidden"] == true);
    assert!(hidden.clone().count() > 0);
    assert!(
        hidden
            .clone()
            .all(|a| a["artwork_url"].is_null() && a["mascot"].is_null())
    );
    let art = app
        .get(
            &format!("/v1/achievements/art/{}/epic?v=2&size=512", id.unwrap()),
            TOK_DIARY,
            U,
        )
        .await;
    assert_eq!(art.status, StatusCode::OK);

    // администратор вернул встроенную иконку: следующий запуск её не меняет
    sqlx::query("update diary.achievement_rules set icon = 'heart', icon_id = null where code = 'favorite_aya_2'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(portraits::install(&app.pool).await.unwrap(), 0);
    assert_eq!(icon("favorite_aya_2").await, ("heart".into(), None));
}
