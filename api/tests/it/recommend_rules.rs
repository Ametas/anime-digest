//! Правила «кандидат × дневник» на настоящей БД: франшиза, порядок выхода, побочные истории, видимость.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::{
    catalog::franchise_link,
    recommend::rules::{self, HideReason, Label, Options, Verdict},
};
use axum::http::StatusCode;
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use serde_json::json;
use sqlx::PgPool;

const USER: i64 = 8802;

/// Три сезона одной франшизы (порядок выхода задаёт дата), спешл между вторым и третьим и отдельный тайтл без франшизы.
struct World {
    s1: i64,
    s2: i64,
    special: i64,
    s3: i64,
    alone: i64,
}

async fn seed_title(app: &TestApp, shiki: i64, name: &str, kind: &str, aired: &str) -> i64 {
    let id = app.seed(&Fixture::new(shiki, name, name, "released")).await;
    sqlx::query("update catalog.titles set kind = $2, aired_on = $3::date where id = $1")
        .bind(id)
        .bind(kind)
        .bind(aired)
        .execute(&app.pool)
        .await
        .unwrap();
    id
}

async fn world(app: &TestApp) -> World {
    let s1 = seed_title(app, 7001, "Season 1", "tv", "2019-04-01").await;
    let s2 = seed_title(app, 7002, "Season 2", "tv", "2020-04-01").await;
    let special = seed_title(app, 7003, "Special", "special", "2020-09-01").await;
    let s3 = seed_title(app, 7004, "Season 3", "tv", "2021-04-01").await;
    let alone = seed_title(app, 7005, "Alone", "tv", "2022-04-01").await;
    let mut tx = app.pool.begin().await.unwrap();
    franchise_link::link(&mut tx, "shikimori", "show", &[s1, s2, special, s3])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    // признак «побочная история» задан каталогом
    sqlx::query(
        "update catalog.franchise_titles set side_story = (title_id = $1) where title_id = any($2)",
    )
    .bind(special)
    .bind([s1, s2, special, s3].to_vec())
    .execute(&app.pool)
    .await
    .unwrap();
    World {
        s1,
        s2,
        special,
        s3,
        alone,
    }
}

async fn watch(app: &TestApp, title: i64, status: &str, rating: Option<i16>) {
    let mut body = json!({"title_id": title, "status": status});
    if let Some(r) = rating {
        body["rating"] = json!(r);
    }
    let r = app
        .post("/v1/me/diary/entries", TOK_DIARY, USER, body)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

async fn verdicts(app: &TestApp, user: i64, ids: &[i64], opts: &Options) -> Vec<Verdict> {
    rules::evaluate(&app.pool, user, ids, opts)
        .await
        .unwrap()
        .into_iter()
        .map(|(_, d)| d.verdict)
        .collect()
}

#[sqlx::test]
async fn a_watched_first_season_makes_the_second_one_a_sequel_and_hides_the_third(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = app.user_id(USER).await;
    let w = world(&app).await;
    watch(&app, w.s1, "completed", Some(9)).await;

    let ids = [w.s1, w.s2, w.special, w.s3, w.alone];
    let v = verdicts(&app, user, &ids, &Options::default()).await;
    assert_eq!(
        v,
        [
            Verdict::Hide(HideReason::InDiary),
            Verdict::Show(Label::Sequel {
                after: w.s1,
                in_progress: false
            }),
            Verdict::Hide(HideReason::SideStory),
            Verdict::Hide(HideReason::NotNext),
            Verdict::Show(Label::Fresh),
        ]
    );
    // переключатель побочных историй показывает спешл
    let with_side = Options {
        include_side: true,
        ..Options::default()
    };
    assert_eq!(
        verdicts(&app, user, &[w.special], &with_side).await,
        [Verdict::Show(Label::SideStory)]
    );
}

#[sqlx::test]
async fn a_dropped_season_and_an_earlier_part_are_judged_by_the_diary(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = app.user_id(USER).await;
    let w = world(&app).await;
    watch(&app, w.s2, "dropped", None).await;
    let v = verdicts(&app, user, &[w.s1, w.s3], &Options::default()).await;
    // первый сезон — приквел к начатому второму; третий после брошенного не предлагаем
    assert_eq!(
        v,
        [
            Verdict::Show(Label::Prequel),
            Verdict::Hide(HideReason::PreviousDisliked)
        ]
    );
}

#[sqlx::test]
async fn hidden_titles_and_empty_input_are_handled(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let user = app.user_id(USER).await;
    let w = world(&app).await;
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(w.alone)
        .execute(&app.pool)
        .await
        .unwrap();
    let v = verdicts(&app, user, &[w.alone, 999_999], &Options::default()).await;
    assert_eq!(v, [Verdict::Hide(HideReason::Unavailable); 2]);
    assert!(
        rules::evaluate(&app.pool, user, &[], &Options::default())
            .await
            .unwrap()
            .is_empty()
    );
}
