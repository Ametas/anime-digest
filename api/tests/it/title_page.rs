//! Данные страницы тайтла (`/anime/{id}-{slug}` на сайте): слово адреса в карточке, обложки у тайтлов франшизы и «С этим смотрят».
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::catalog::franchise_link;
use axum::http::StatusCode;
use common::{TOK_DIARY, TestApp, shiki::Fixture};
use sqlx::PgPool;

const USER: i64 = 7301;

async fn similar(app: &TestApp, title: i64, other: i64, rank: i16) {
    sqlx::query(
        "insert into catalog.title_similar (title_id, similar_id, rank) values ($1, $2, $3)",
    )
    .bind(title)
    .bind(other)
    .bind(rank)
    .execute(&app.pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn the_title_page_gets_a_slug_franchise_posters_and_visible_similar_titles(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let main = app
        .seed(&Fixture::new(
            9253,
            "Steins;Gate",
            "Врата Штейна",
            "released",
        ))
        .await;
    let zero = app
        .seed(&Fixture::new(
            30484,
            "Steins;Gate 0",
            "Врата Штейна 0",
            "released",
        ))
        .await;
    let monster = app
        .seed(&Fixture::new(19, "Monster", "Монстр", "released"))
        .await;
    let hentai = app
        .seed(&Fixture::new(77, "Hidden One", "Скрытый", "released").genre(12, "Hentai", "Хентай"))
        .await;
    let code = app
        .seed(&Fixture::new(1575, "Code Geass", "Код Гиас", "released"))
        .await;

    // карточка: слово адреса из оригинального названия
    let card = app
        .get(&format!("/v1/catalog/titles/{main}"), TOK_DIARY, USER)
        .await;
    assert_eq!(card.status, StatusCode::OK, "{:?}", card.body);
    assert_eq!(card.body["title"]["slug"], "steins-gate");

    // «С этим смотрят»: порядок списка, хентай не попадает
    similar(&app, main, code, 2).await;
    similar(&app, main, hentai, 0).await;
    similar(&app, main, monster, 1).await;
    let r = app
        .get(
            &format!("/v1/catalog/titles/{main}/similar"),
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let ids: Vec<i64> = r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids, vec![monster, code]);
    assert_eq!(
        r.body["items"][1]["slug"], "code-geass",
        "ссылка из ленты сразу на канонический адрес"
    );
    let empty = app
        .get(
            &format!("/v1/catalog/titles/{zero}/similar"),
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(
        empty.body["items"].as_array().unwrap().len(),
        0,
        "список ещё не загружен"
    );

    // франшиза отдаёт обложки тайтлов
    let mut tx = app.pool.begin().await.unwrap();
    let fid = franchise_link::link(&mut tx, "shikimori", "sg", &[main, zero])
        .await
        .unwrap()
        .expect("франшиза создана");
    tx.commit().await.unwrap();
    let f = app
        .get(
            &format!("/v1/me/diary/franchises/{fid}?main_only=false"),
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(f.status, StatusCode::OK, "{:?}", f.body);
    let posters: Vec<bool> = f.body["titles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["poster_url"].is_string())
        .collect();
    assert_eq!(posters, vec![true, true]);
    assert_eq!(f.body["titles"][1]["slug"], "steins-gate-0");
}
