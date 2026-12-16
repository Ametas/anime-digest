//! Добор признака «побочная история» воркером: по связям Shikimori (настоящие данные Solo Leveling), раз в сутки на франшизу.
//! Нужны DATABASE_URL и TEST_REDIS_URL.

use crate::common;

use anime_api::{jobs::franchise_flags, services::catalog::franchise_link};
use common::{
    TestApp,
    mock::{Mock, Reply},
    shiki::Fixture,
};
use sqlx::PgPool;

const SHIKI: &str = include_str!("../fixtures/providers/shikimori_search.json");
const SHIKI_STORY: &str = include_str!("../fixtures/providers/shikimori_story.json");
const FRANCHISE_JSON: &str = include_str!("../fixtures/providers/shikimori_franchise.json");

async fn app(pool: PgPool, m: &Mock) -> TestApp {
    TestApp::with_vars(
        pool,
        &[
            ("CATALOG_PROVIDERS", "shikimori"),
            ("CATALOG_ALLOW_UNCONFIRMED", "true"),
            ("SHIKIMORI_BASE_URL", m.url.as_str()),
            ("SHIKIMORI_RPS", "5"),
            ("SHIKIMORI_RPM_API", "90"),
        ],
    )
    .await
}

/// Три тайтла Solo Leveling каталога: сезон 1 (52299), фильм-пересказ (59841), фильм-продолжение (64546).
async fn seed(app: &TestApp) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for shiki in [52299_i64, 59841, 64546] {
        let id = app
            .seed(&Fixture::new(shiki, "Solo", "Соло", "released"))
            .await;
        out.push((shiki, id));
    }
    let ids: Vec<i64> = out.iter().map(|o| o.1).collect();
    let mut tx = app.pool.begin().await.unwrap();
    franchise_link::link(&mut tx, "shikimori", "solo-leveling", &ids)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    out
}

async fn flags(app: &TestApp, titles: &[(i64, i64)]) -> Vec<Option<bool>> {
    let mut out = Vec::new();
    for (_, id) in titles {
        out.push(
            sqlx::query_scalar(
                "select side_story from catalog.franchise_titles where title_id = $1",
            )
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        );
    }
    out
}

#[sqlx::test]
async fn the_worker_fills_the_side_story_flags_from_the_relations_once_a_day(pool: PgPool) {
    let m = Mock::start().await;
    m.on(
        "POST /api/graphql",
        vec![Reply::json(SHIKI_STORY), Reply::json(SHIKI)],
    )
    .on(
        "GET /api/animes/52299/franchise",
        vec![Reply::json(FRANCHISE_JSON)],
    );
    let app = app(pool, &m).await;
    let titles = seed(&app).await;
    assert_eq!(flags(&app, &titles).await, [None, None, None]);

    let written = franchise_flags::run(&app.pool, &app.providers, 10)
        .await
        .unwrap();
    assert_eq!(written, 3);
    // 59841 — фильм-пересказ (ReAwakening): побочный; сезон 1 и фильм-продолжение — основные
    assert_eq!(
        flags(&app, &titles).await,
        [Some(false), Some(true), Some(false)]
    );
    let seen = m.seen().len();

    // франшиза проверена: повторный прогон к источнику не ходит
    assert_eq!(
        franchise_flags::run(&app.pool, &app.providers, 10)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        m.seen().len(),
        seen,
        "проверенная франшиза не запрашивается"
    );
    // через сутки признак неизвестен только у тех, у кого он снова стал null: известные франшизу в работу не возвращают
    sqlx::query("update catalog.franchises set side_checked_at = now() - interval '2 days'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        franchise_flags::run(&app.pool, &app.providers, 10)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        m.seen().len(),
        seen,
        "признак известен у всех: спрашивать нечего"
    );
}

#[sqlx::test]
async fn a_franchise_without_a_shikimori_title_is_only_marked_checked(pool: PgPool) {
    let m = Mock::start().await;
    let app = app(pool, &m).await;
    let titles = seed(&app).await;
    sqlx::query("delete from catalog.title_external_ids where provider = 'shikimori'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        franchise_flags::run(&app.pool, &app.providers, 10)
            .await
            .unwrap(),
        0
    );
    assert_eq!(flags(&app, &titles).await, [None, None, None]);
    assert!(m.seen().is_empty());
    let checked: i64 = sqlx::query_scalar(
        "select count(*) from catalog.franchises where side_checked_at is not null",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(checked, 1);
}
