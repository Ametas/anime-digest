//! Проверка моделей на кадрах через HTTP под админской сессией: набор из источника, отметки, опрос обеих моделей с картинками, итоги.
//! Источник кадров и поставщики моделей заменены серверами-заглушками. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use std::time::Duration;

use crate::common;

use axum::http::{Method, StatusCode};
use common::TOK_ADMIN;
use common::admin_rig::{self, GEMINI, Rig, SONNET, anthropic, gemini};
use common::mock::{Mock, Reply};
use serde_json::{Value, json};
use sqlx::PgPool;

const PATH: &str = "/v1/admin/arena/frames";

fn picture() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(320, 180)
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .unwrap();
    out.into_inner()
}

/// Каталог из шести тайтлов: два самых неизвестных в набор не попадают, у одного из остальных мало кадров.
async fn stand(pool: PgPool) -> (Rig, Mock) {
    let source = Mock::start().await;
    let shots = |title: i64, n: i64| -> Value {
        let one = |i: i64| {
            let file = format!("{}/system/{title}-{i}", source.url);
            json!({"id": format!("{title}{i:02}"), "originalUrl": format!("{file}.jpg"), "x332Url": format!("{file}-s.jpg")})
        };
        json!({"id": title.to_string(), "screenshots": (0..n).map(one).collect::<Vec<_>>()})
    };
    let list = json!({"data": {"animes": [shots(9103, 12), shots(9104, 3), shots(9105, 24), shots(9106, 40)]}});
    source.on("/api/graphql", vec![Reply::json(&list.to_string())]);
    source.on("/system/", vec![Reply::jpeg(picture())]);
    let rig = admin_rig::rig(pool, &[("SHIKIMORI_BASE_URL", source.url.as_str())]).await;
    for (n, id) in (9101..=9106).enumerate() {
        rig.catalog_title(id, 1000 * (n as i32 + 1)).await;
    }
    sqlx::query("update catalog.titles set score = 8")
        .execute(&rig.app.pool)
        .await
        .unwrap();
    (rig, source)
}

fn frames(test: &Value) -> Vec<Value> {
    let titles = test["titles"].as_array().unwrap();
    titles
        .iter()
        .flat_map(|t| t["frames"].as_array().unwrap().clone())
        .collect()
}

async fn finished(rig: &Rig) -> Value {
    for _ in 0..200 {
        let test = rig.get(PATH).await.body["test"].clone();
        if test["running"] == false {
            return test;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the models are still answering");
}

#[sqlx::test]
async fn the_owner_marks_first_and_only_then_the_models_choose(pool: PgPool) {
    let (rig, source) = stand(pool).await;
    let empty = json!({"main": null, "second": null, "chosen": false});
    assert_eq!(
        rig.get(PATH).await.body,
        json!({"test": null, "pickers": &empty})
    );
    let made = rig.post(PATH, json!({})).await;
    assert_eq!(made.status, StatusCode::CREATED, "{:?}", made.body);
    let test = made.body;
    let id = test["id"].as_i64().unwrap();
    let all = frames(&test);
    assert_eq!(all.len(), 36, "три тайтла по двенадцать кадров: {test}");
    assert_eq!(test["asked"], false);

    // картинка идёт через нас, а не с чужого хоста
    let first = all[0]["id"].as_str().unwrap().to_string();
    let pic = rig.get(&format!("{PATH}/{id}/pictures/{first}")).await;
    assert_eq!(pic.status, StatusCode::OK);
    assert_eq!(pic.headers["content-type"], "image/jpeg");
    let none = rig.get(&format!("{PATH}/{id}/pictures/0")).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);

    let ask = json!({"models": [SONNET, GEMINI]});
    let url = format!("{PATH}/{id}/ask");
    let early = rig.post(&url, ask.clone()).await;
    assert_eq!(early.status, StatusCode::CONFLICT, "отметок ещё нет");
    let mark = async |frame: &Value, mark: Value| {
        let frame = frame["id"].as_str().unwrap();
        rig.put(&format!("{PATH}/{id}/marks/{frame}"), json!({"mark": mark}))
            .await
    };
    // первый тайтл целиком удачный, у второго один запретный; снятая отметка исчезает
    for f in &all[..12] {
        assert_eq!(mark(f, json!("good")).await.status, StatusCode::OK);
    }
    mark(&all[12], json!("never")).await;
    mark(&all[13], json!("bad")).await;
    let cleared = mark(&all[13], Value::Null).await;
    assert_eq!(frames(&cleared.body)[13]["mark"], Value::Null);
    assert_eq!(cleared.body["ready"], true);
    assert_eq!(cleared.body["chance"], json!(12.0 / 36.0));

    let answer = r#"{"best": [1, 2, 3], "unfit": [4]}"#;
    rig.script(
        vec![anthropic(
            answer,
            json!({"input_tokens": 1, "output_tokens": 1}),
        )],
        vec![Reply::status(400)],
    );
    let started = rig.post(&url, ask.clone()).await;
    assert_eq!(started.status, StatusCode::ACCEPTED, "{:?}", started.body);
    assert_eq!(started.body["asked"], true);
    let test = finished(&rig).await;
    let result = |test: &Value, model: &str| {
        let list = test["models"].as_array().unwrap().clone();
        list.into_iter().find(|m| m["model"] == model).unwrap()
    };
    let sonnet = result(&test, SONNET);
    assert_eq!((&sonnet["done"], &sonnet["total"]), (&json!(6), &json!(6)));
    assert_eq!(sonnet["picks"], 18, "{sonnet}");
    assert_eq!(sonnet["good"], 6, "всё выбранное из первого тайтла удачно");
    assert_eq!(sonnet["never_shown"], 2);
    let refused = result(&test, GEMINI);
    assert_eq!(refused["errors"].as_array().unwrap().len(), 1, "{refused}");
    let picked = |f: &&Value| f["picked_by"] == json!([SONNET]);
    assert!(frames(&test).iter().filter(picked).count() >= 9);

    // каждый показ — двенадцать картинок с подписями и вопрос
    let bodies = rig.requests("POST /v1/messages");
    assert_eq!(bodies.len(), 6);
    let parts = bodies[0]["messages"][0]["content"].as_array().unwrap();
    assert_eq!(parts.len(), 25);
    assert_eq!(parts[0]["text"], "Кадр 1");
    assert_eq!(parts[1]["source"]["media_type"], "image/jpeg");

    // ответы уже видны, поэтому отметки закрыты
    assert_eq!(
        mark(&all[20], json!("good")).await.status,
        StatusCode::CONFLICT
    );
    // повторный запуск спрашивает только то, что не получилось
    rig.llm.inner.routes.lock().unwrap().clear();
    rig.script(vec![Reply::status(500)], vec![gemini(answer)]);
    rig.post(&url, ask).await;
    let test = finished(&rig).await;
    assert_eq!(rig.requests("POST /v1/messages").len(), 6);
    let retried = result(&test, GEMINI);
    assert_eq!(
        (&retried["picks"], &retried["errors"]),
        (&json!(18), &json!([]))
    );

    // заглушки выбирают наугад, и угадали ровно столько, сколько дал бы случай: сами они кадры для канала не получат
    let pickers = async || rig.get(PATH).await.body["pickers"].clone();
    let auto = pickers().await;
    assert_eq!(auto, empty);
    let put = async |body: Value| rig.put(&format!("{PATH}/pickers"), body).await;
    let own = put(json!({"main": GEMINI, "second": SONNET})).await;
    let want = json!({"main": GEMINI, "second": SONNET, "chosen": true});
    assert_eq!(own.body["pickers"], want, "{:?}", own.body);
    let same = put(json!({"main": GEMINI, "second": GEMINI})).await;
    assert_eq!(same.status, StatusCode::BAD_REQUEST);
    let unknown = put(json!({"main": "no:such", "second": null})).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    put(json!({"main": null, "second": null})).await;
    assert_eq!(pickers().await, auto);

    // эти тайтлы уже были, новых с кадрами нет
    let again = rig.post(PATH, json!({})).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{:?}", again.body);
    assert_eq!(source.count("/api/graphql"), 2);
}

#[sqlx::test]
async fn frames_need_an_admin_session_and_known_models(pool: PgPool) {
    let (rig, _source) = stand(pool).await;
    let r = rig
        .app
        .call(Method::GET, PATH, Some(TOK_ADMIN), None, None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let id = rig.post(PATH, json!({})).await.body["id"].as_i64().unwrap();
    let url = format!("{PATH}/{id}/ask");
    for (models, status) in [
        (json!([]), StatusCode::BAD_REQUEST),
        (json!(["no:such"]), StatusCode::NOT_FOUND),
    ] {
        let r = rig.post(&url, json!({"models": models})).await;
        assert_eq!(r.status, status, "{:?}", r.body);
    }
    let bad = rig
        .put(&format!("{PATH}/{id}/marks/0"), json!({"mark": "good"}))
        .await;
    assert_eq!(bad.status, StatusCode::NOT_FOUND);
}
