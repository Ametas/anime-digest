//! Английские тексты каталога из Kitsu: один щадящий запрос за проход, популярные первыми, найденное не теряется. Нужны DATABASE_URL и TEST_REDIS_URL.
use anime_api::jobs::catalog::sync_title_texts;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::mock::{Mock, Reply};
use crate::providers::{prefix, registry};

const PATH: &str = "GET /api/edge/mappings";

fn answer(rows: &[(&str, &str, Value)]) -> Reply {
    let data: Vec<Value> = rows
        .iter()
        .map(|(mal, _, _)| json!({"attributes": {"externalId": mal}, "relationships": {"item": {"data": {"type": "anime", "id": mal}}}}))
        .collect();
    let included: Vec<Value> = rows
        .iter()
        .map(|(mal, en, text)| json!({"type": "anime", "id": mal, "attributes": {"titles": {"en": en}, "synopsis": text}}))
        .collect();
    Reply::json(&json!({"data": data, "included": included}).to_string())
}

type Text = (i64, Option<String>, Option<String>, Option<String>);

async fn texts(db: &PgPool) -> Vec<Text> {
    sqlx::query_as(
        "select t.shikimori_id, x.name, x.description, x.credit from catalog.title_texts x join catalog.titles t on t.id = x.title_id
         where x.lang = 'en' order by 1",
    )
    .fetch_all(db)
    .await
    .unwrap()
}

#[sqlx::test]
async fn english_texts_come_in_one_small_request_and_are_not_lost(db: PgPool) {
    let mock = Mock::start().await;
    // по порядку: описание есть, потом пропало, потом сбой
    let death_note = |text: Value| answer(&[("1535", "Death Note", text)]);
    mock.on(
        PATH,
        vec![
            death_note(json!("A shinigami.\n(Source: Viz)")),
            death_note(json!(null)),
            Reply::status(500),
        ],
    );
    let reg = registry(&mock, "shikimori,kitsu", &[], &prefix()).await;
    // популярный, неизвестный источнику и хентай, о котором не спрашиваем
    sqlx::query(
        "insert into catalog.titles (shikimori_id, name_orig, name_ru, description, release_status, members, is_adult, synced_at)
         values (1535, 'Death Note', 'Тетрадь смерти', 'Русское', 'released', 900, false, now()),
                (20, 'Naruto', 'Наруто', 'Русское', 'ongoing', 100, false, now()),
                (30, 'X', 'X', '', 'released', 9000, true, now())",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("insert into catalog.title_external_ids (title_id, provider, external_id) select id, 'shikimori', shikimori_id::text from catalog.titles on conflict do nothing")
        .execute(&db)
        .await
        .unwrap();

    assert_eq!(sync_title_texts(&db, &reg).await.unwrap(), 1);
    assert_eq!(mock.count(PATH), 1);
    let query = mock.seen()[0].query.replace("%2C", ",").replace("%2F", "/");
    assert!(
        query.contains("1535,20") && query.contains("myanimelist/anime"),
        "{query}"
    );
    let known = (
        1535,
        Some("Death Note".into()),
        Some("A shinigami.".into()),
        Some("Viz".into()),
    );
    let none = (20, None, None, None);
    assert_eq!(texts(&db).await, [none.clone(), known.clone()]);
    let ru: String =
        sqlx::query_scalar("select description from catalog.titles where shikimori_id = 1535")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(ru, "Русское", "данные каталога не тронуты");

    // всё проверено: запросов больше нет
    assert_eq!(sync_title_texts(&db, &reg).await.unwrap(), 0);
    assert_eq!(mock.count(PATH), 1);
    // пора перепроверить, а у источника описание пропало: прежнее остаётся вместе с автором
    sqlx::query("update catalog.title_texts set checked_at = now() - interval '200 days'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(sync_title_texts(&db, &reg).await.unwrap(), 0);
    assert_eq!(texts(&db).await, [none, known]);

    // источник ответил сбоем — попробуем в следующий раз, проверенным это не считаем
    sqlx::query("update catalog.title_texts set checked_at = now() - interval '200 days'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(sync_title_texts(&db, &reg).await.unwrap(), 0);
    let stale: i64 = sqlx::query_scalar(
        "select count(*) from catalog.title_texts where checked_at < now() - interval '100 days'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(stale, 2);
}
