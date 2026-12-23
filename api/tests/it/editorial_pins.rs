//! Закреп в теме модерации и судьба одобренного выпуска, который переписали: выходит только то, что одобрено сейчас.
use super::editorial::{CHANNEL, create, poll, prepare, req, seed, send};
use anime_api::services::editorial::*;
use chrono::{Duration, Utc};
use sqlx::PgPool;

/// Что бот должен сделать с закрепом, по порядку: `+49` закрепить, `-49` открепить.
async fn pins(db: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "select case when (payload->'data'->>'pinned')::bool then '+' else '-' end||(payload->'data'->>'message_id')
        from hub.outbox where topic='editorial.pin' order by created_at,id",
    )
    .fetch_all(db)
    .await
    .unwrap()
}

/// Час публикации «Залпом» сегодня уже прошёл.
async fn publish_time(db: &PgPool) {
    let day = (Utc::now() + Duration::hours(3)).date_naive();
    let evening = day.and_hms_opt(20, 30, 0).unwrap().and_utc();
    refresh(db, Some(CHANNEL), evening).await.unwrap();
}

#[sqlx::test]
async fn rewriting_an_approved_edition_drops_the_approval_and_moves_the_pin(db: PgPool) {
    seed(&db, 5001, 3).await;
    create(&db, false).await;
    let id = poll(&db).await.unwrap().id;
    assert!(send(&db, req("reviewing", id, 1, 49)).await);
    assert!(pins(&db).await.is_empty(), "не одобрено — не закреплено");
    assert!(send(&db, req("approve", id, 1, 49)).await);
    assert_eq!(pins(&db).await, ["+49"]);

    // перегенерация: старое превью открепляется, новая версия ждёт решения и сама не выходит
    assert!(send(&db, req("author", id, 1, 49)).await);
    assert_eq!(pins(&db).await, ["+49", "-49"]);
    prepare(&db).await;
    let next = poll(&db).await.unwrap();
    assert_eq!((next.id, next.revision), (id, 2));
    assert!(!next.auto);
    assert!(send(&db, req("reviewing", id, 2, 50)).await);
    publish_time(&db).await;
    assert!(poll(&db).await.is_none(), "без нового одобрения не выходит");
    // кнопки старого превью уже ничего не решают
    for action in ["approve", "publish"] {
        assert!(!send(&db, req(action, id, 1, 49)).await, "{action}");
    }

    // новую одобрили: закреплена она, выходит она, после выхода закреп снят
    assert!(send(&db, req("approve", id, 2, 50)).await);
    publish_time(&db).await;
    let task = poll(&db).await.unwrap();
    assert_eq!((task.state, task.revision), (EditorialState::Publishing, 2));
    assert!(send(&db, req("publishing", id, 2, 900)).await);
    assert_eq!(pins(&db).await, ["+49", "-49", "+50", "-50"]);
}

#[sqlx::test]
async fn the_pin_is_removed_however_the_edition_leaves_the_queue(db: PgPool) {
    seed(&db, 5002, 3).await;
    create(&db, false).await;
    let id = poll(&db).await.unwrap().id;
    assert!(send(&db, req("reviewing", id, 1, 49)).await);
    assert!(send(&db, req("approve", id, 1, 49)).await);
    // убрали из админки, а не кнопкой в чате
    withdraw(&db, "admin", EditorialRubric::Binge, id, 1)
        .await
        .unwrap();
    assert_eq!(pins(&db).await, ["+49", "-49"]);

    // день закончился, выпуск так и не вышел
    create(&db, false).await;
    let id = poll(&db).await.unwrap().id;
    assert!(send(&db, req("reviewing", id, 1, 60)).await);
    assert!(send(&db, req("approve", id, 1, 60)).await);
    sqlx::query("update hub.editorial_posts set day=day-1 where id=$1")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    refresh(&db, Some(CHANNEL), Utc::now()).await.unwrap();
    assert_eq!(pins(&db).await[2..], ["+60", "-60"]);
}
