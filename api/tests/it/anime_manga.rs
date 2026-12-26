//! Связь аниме с мангой (`docs/manga/anime-link.md`): первоисточник приходит в каталог сам, карточка говорит, до какой главы дошло аниме.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::{
    chapters::{Shared, source, start},
    common::{
        TOK_DIARY, TestApp,
        shiki::{Fixture, MockShiki},
    },
    manga::manga,
};
use anime_api::jobs::{
    catalog::{CatalogConfig, sync_linked_manga},
    chapters,
};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

pub(crate) const USER: i64 = 7995;
/// `/series/pb8uwds`: «Ван-Пис».
const SERIES: i64 = 55_099_564_912;
const LINK: &str = "https://www.mangaupdates.com/series/pb8uwds";

/// Аниме в двух сезонах, манга выходит; каталог ещё не знает манги.
pub(crate) struct Scene {
    pub(crate) app: TestApp,
    shiki: MockShiki,
    mu: Shared,
    pub(crate) first: i64,
    pub(crate) second: i64,
}

pub(crate) async fn scene(pool: PgPool) -> Scene {
    let shiki = MockShiki::start().await;
    let (mu, url) = source().await;
    let app = start(&pool, &shiki, &url).await;
    let mut frieren = manga(300, "Sousou no Frieren", "Фрирен");
    frieren["externalLinks"] = json!([{"kind": "mangaupdates", "url": LINK}]);
    shiki.state.lock().unwrap().mangas.insert(300, frieren);
    mu.lock().unwrap().notes.insert(
        SERIES,
        json!({"latest_chapter": 147, "anime": {"start": "Vol 1, Chap 1 (S1) / Vol 7, Chap 61 (S2)", "end": "Vol 7, Chap 60 (S1) / Vol 9, Chap 80 (S2)"}}),
    );
    let first = Fixture::new(200, "Sousou no Frieren", "Фрирен", "released").based_on(&[300], 2023);
    let second = Fixture::new(201, "Sousou no Frieren 2nd Season", "Фрирен 2", "released")
        .based_on(&[300], 2026);
    let (first, second) = (app.seed(&first).await, app.seed(&second).await);
    Scene {
        app,
        shiki,
        mu,
        first,
        second,
    }
}

impl Scene {
    pub(crate) async fn fetch(&self) -> usize {
        let cfg = CatalogConfig::default();
        sync_linked_manga(&self.app.pool, &self.app.providers, &cfg)
            .await
            .unwrap()
    }
    pub(crate) async fn notes(&self) -> usize {
        chapters::load_coverage(&self.app.pool, &self.app.providers)
            .await
            .unwrap()
    }
    pub(crate) async fn sources(&self, id: i64) -> Value {
        let path = format!("/v1/catalog/titles/{id}");
        let r = self.app.get(&path, TOK_DIARY, USER).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.body["title"]["adapted_from"].clone()
    }
}

#[sqlx::test]
async fn the_card_of_a_season_tells_where_to_read_on(pool: PgPool) {
    let s = scene(pool).await;
    assert_eq!(
        s.sources(s.first).await,
        Value::Null,
        "манги в каталоге ещё нет"
    );
    assert_eq!(s.fetch().await, 1);
    assert_eq!(s.fetch().await, 0, "второй раз не просим");
    let known = s.sources(s.second).await;
    assert_eq!(
        (&known[0]["title"]["name"], &known[0]["coverage"]),
        (&json!("Фрирен"), &Value::Null)
    );

    assert_eq!(
        (s.notes().await, s.notes().await),
        (1, 0),
        "заметка нужна раз в месяц"
    );
    let coverage = |from: f64, to: f64, volume: i32| json!({"from": from, "to": to, "volume": volume, "next": to + 1.0, "total": 147, "differs": false, "in_season": null, "url": LINK});
    assert_eq!(
        s.sources(s.first).await[0]["coverage"],
        coverage(1.0, 60.0, 7)
    );
    assert_eq!(
        s.sources(s.second).await[0]["coverage"],
        coverage(61.0, 80.0, 9)
    );

    // манга в дневнике — карточка это видит; гость получает то же, но без дневника
    let manga_id = known[0]["title"]["id"].clone();
    s.app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            USER,
            json!({"title_id": manga_id}),
        )
        .await;
    assert_eq!(s.sources(s.second).await[0]["in_diary"], true);
    let path = format!("/v1/public/titles/{}", s.second);
    let guest = s.app.call(Method::GET, &path, None, None, None).await.body;
    let shown = &guest["title"]["adapted_from"][0];
    assert_eq!(
        (&shown["in_diary"], &shown["coverage"]["next"]),
        (&json!(false), &json!(81.0)),
        "{guest}"
    );

    // раздел «Манга» выключили — о ней ни слова
    s.app.providers.config().manga.set(false);
    assert_eq!(s.sources(s.second).await, Value::Null);
}

#[sqlx::test]
async fn an_original_anime_does_not_send_people_to_its_manga(pool: PgPool) {
    let s = scene(pool).await;
    let mut geass = Fixture::new(202, "Code Geass", "Код Гиас", "released").based_on(&[300], 2006);
    geass.origin = "original".into();
    let geass = s.app.seed(&geass).await;
    s.fetch().await;
    s.notes().await;
    let shown = s.sources(geass).await;
    assert_eq!(
        (shown.as_array().unwrap().len(), &shown[0]["coverage"]),
        (1, &Value::Null)
    );
}

#[sqlx::test]
async fn hidden_manga_is_not_shown_and_a_failed_request_is_repeated(pool: PgPool) {
    let s = scene(pool).await;
    let mut hidden = manga(301, "Frieren Doujin", "Додзинси");
    hidden["genres"] =
        json!([{"id": "59", "name": "Hentai", "russian": "Хентай", "kind": "genre"}]);
    s.shiki.state.lock().unwrap().mangas.insert(301, hidden);
    let both =
        Fixture::new(200, "Sousou no Frieren", "Фрирен", "released").based_on(&[300, 301], 2023);
    s.app.seed(&both).await;

    s.shiki.fail_next(5, 500, None);
    assert_eq!(s.fetch().await, 0);
    s.shiki.fail_next(0, 500, None);
    assert_eq!(
        s.fetch().await,
        2,
        "взрослая принимается, но остаётся скрытой"
    );
    assert_eq!(s.sources(s.first).await.as_array().unwrap().len(), 1);
    assert_eq!(
        s.mu.lock().unwrap().requests.len(),
        0,
        "без связи с серией источник глав не трогаем"
    );
}

/// Манхва вроде «Башни Бога»: главы считают внутри сезонов. Полоса и прогресс берут общий счёт, а место называется сезоном.
#[sqlx::test]
async fn chapters_counted_within_seasons_still_give_a_bar(pool: PgPool) {
    let s = scene(pool).await;
    assert_eq!(s.fetch().await, 1);
    s.mu.lock().unwrap().notes.insert(
        SERIES,
        json!({"latest_chapter": 235,
            "status": "652 Chapters (Ongoing)  \n20 Volumes (Ongoing)\n\nS1: 78 Chapters + Prologue  \nS2: 337 Chapters + Prologue  \nS3: 235 Chapters",
            "anime": {"start": "S1, Chap 0 (S1) / S2, Chap 1 (S2)", "end": "S1, Chap 78 (S1) / S2, Chap 110 (S2)"}}),
    );
    assert_eq!(s.notes().await, 1);
    let place = |season: i32, chapter: f64| json!({"season": season, "chapter": chapter});
    let first = s.sources(s.first).await[0]["coverage"].clone();
    assert_eq!(
        (
            &first["from"],
            &first["to"],
            &first["next"],
            &first["total"]
        ),
        (&json!(1.0), &json!(79.0), &json!(80.0), &json!(652))
    );
    assert_eq!(
        first["in_season"],
        json!({"from": place(1, 0.0), "to": place(1, 78.0), "next": place(2, 0.0)})
    );
    let second = s.sources(s.second).await[0]["coverage"].clone();
    assert_eq!(second["in_season"]["next"], place(2, 111.0));

    // приглашение не называет общих номеров, а в дневнике отмечены все рассказанные главы
    let card = format!("/v1/catalog/titles/{}", s.second);
    let entry = json!({"title_id": s.second, "status": "completed"});
    s.app
        .post("/v1/me/diary/entries", TOK_DIARY, USER, entry)
        .await;
    let invite = s.app.get(&card, TOK_DIARY, USER).await.body["invite"].clone();
    let line = invite["line"].as_str().unwrap();
    assert!(!line.contains(|c: char| c.is_ascii_digit()), "{line}");
    let path = format!("/v1/me/diary/manga-invites/{}", s.second);
    let r = s
        .app
        .post(&path, TOK_DIARY, USER, json!({"answer": "continue"}))
        .await;
    assert_eq!(r.body["entry"]["progress"], 190, "{:?}", r.body);
    let line = r.body["line"].as_str().unwrap();
    assert!(!line.contains(|c: char| c.is_ascii_digit()), "{line}");
}
