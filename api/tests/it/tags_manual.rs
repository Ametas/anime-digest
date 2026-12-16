//! Ручная разметка пилота (API поставщика недоступен): инструкция и порции карточек уходят в чат, ответ модели вносится обратно строгим разбором по словарю и
//! сохраняется прогоном `manual:<метка>`. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::StatusCode;
use common::admin_rig::SONNET;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn a_pasted_answer_is_stored_by_the_vocabulary_and_the_cards_move_on(pool: PgPool) {
    let rig = common::admin_rig::rig(pool, &[]).await;
    let diary = rig.seed_diary(8201, "D", "Д", 9).await;
    let a = rig.catalog_title(8202, 300).await;
    let b = rig.catalog_title(8203, 200).await;
    common::tags::tagged(&rig.app, diary, "batch", &[("isekai", None)]).await;

    let i = rig
        .get("/v1/admin/tags/manual/instructions?vocab_version=v3")
        .await;
    assert_eq!(i.status, StatusCode::OK, "{:?}", i.body);
    let text = i.body["text"].as_str().unwrap();
    assert!(
        text.contains("level_system:") && text.contains("ФОРМАТ ПОРЦИИ") && !text.contains("pace:")
    );

    let q = "vocab_version=v3&sample_heads=10&limit=40";
    let next = rig.get(&format!("/v1/admin/tags/manual/next?{q}")).await;
    assert_eq!(next.status, StatusCode::OK, "{:?}", next.body);
    assert_eq!(next.body["remaining"], 3, "{:?}", next.body);
    let cards = next.body["text"].as_str().unwrap();
    for id in [diary, a, b] {
        assert!(cards.contains(&format!("### {id}\n")), "{cards}");
    }

    // ответ в блоке кода: два тайтла, чужой ключ, уровень из v2, несуществующий номер, повтор и мусорная строка
    let answer = format!(
        "```json\n{{\"id\": {diary}, \"unknown\": false, \"tags\": [\"level_system\", \"made_up\", \"pace:1\"]}},\n{{\"id\": {a}, \"unknown\": false, \"tags\": [\"monster_hunting\"]}}\n{{\"id\": 999999, \"tags\": [\"journey\"]}}\n{{\"id\": {a}, \"tags\": [\"journey\"]}}\nвот ваш ответ\n```"
    );
    let r = rig
        .post(
            "/v1/admin/tags/manual/import",
            json!({"vocab_version": "v3", "label": "gpt", "text": answer}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(
        (
            r.body["stored"].as_i64(),
            r.body["dropped_tags"].as_i64(),
            r.body["skipped_ids"].as_i64(),
            r.body["bad_lines"].as_i64()
        ),
        (Some(2), Some(2), Some(2), Some(1)),
        "{:?}",
        r.body
    );

    // теги v3 есть рядом с боевыми v2, порция сдвинулась
    let tags: Vec<(String, i64, String)> = sqlx::query_as(
        "select c.vocab_version, c.title_id, c.tag from catalog.current_title_tags c where c.title_id = any($1) order by 1, 2, 3",
    )
    .bind(vec![diary, a])
    .fetch_all(&rig.app.pool)
    .await
    .unwrap();
    assert_eq!(
        tags,
        [
            ("v2".to_string(), diary, "isekai".to_string()),
            ("v3".to_string(), diary, "level_system".to_string()),
            ("v3".to_string(), a, "monster_hunting".to_string()),
        ]
    );
    let after = rig.get(&format!("/v1/admin/tags/manual/next?{q}")).await;
    assert_eq!(after.body["remaining"], 1, "{:?}", after.body);
    assert!(
        after.body["text"]
            .as_str()
            .unwrap()
            .contains(&format!("### {b}\n"))
    );

    // пакет через API те же тайтлы разметит заново: ручной результат — только предварительный
    let p = rig
        .get(&format!(
            "/v1/admin/tags/batch/preview?model={SONNET}&vocab_version=v3&sample_heads=10"
        ))
        .await;
    assert_eq!(p.body["titles"], 3, "{:?}", p.body);

    // ошибки: плохая версия, плохая метка, пустой разбор
    for body in [
        json!({"vocab_version": "v9", "text": "{}"}),
        json!({"vocab_version": "v3", "label": "a b", "text": "{}"}),
        json!({"vocab_version": "v3", "text": "ничего"}),
    ] {
        let bad = rig.post("/v1/admin/tags/manual/import", body).await;
        assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
    }
}
