//! Главные герои и сэйю (`docs/characters.md`): что собирает воркер и что отдают открытые ручки. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.
use anime_api::jobs::{
    catalog::{sync_cast, sync_characters},
    index_now::IndexNow,
};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use super::public_pages::{get, sitemap};
use crate::common::{
    TestApp,
    mock::{Mock, Reply},
};
use crate::providers::{prefix, registry};

const IP: &str = "198.51.100.61";
const GRAPHQL: &str = "POST /api/graphql";

fn reply(v: Value) -> Reply {
    Reply::json(&v.to_string())
}

/// Популярный сериал, его фильм с тем же героем, чужое аниме и хентай.
async fn titles(db: &PgPool) {
    for sql in [
        "insert into catalog.titles (shikimori_id, name_orig, name_ru, release_status, members, is_adult, synced_at)
         values (1, 'Hero', 'Герой', 'released', 900, false, now()),
                (2, 'Hero Movie', 'Герой: фильм', 'released', 100, false, now()),
                (3, 'Other', 'Другое', 'released', 500, false, now()),
                (4, 'Adult', 'Взрослое', 'released', 9000, true, now())",
        "insert into catalog.title_external_ids (title_id, provider, external_id) select id, 'shikimori', shikimori_id::text from catalog.titles on conflict do nothing",
    ] {
        sqlx::query(sql).execute(db).await.unwrap();
    }
}

fn role(id: &str, role: &str) -> Value {
    json!({"rolesEn": [role], "character": {"id": id}})
}

fn hero(id: &str, name: &str, ru: &str) -> Value {
    json!({"id": id, "name": name, "russian": ru, "japanese": "名前", "poster": {"mainUrl": format!("https://img.example/{id}.webp")}})
}

fn person(id: &str, name: &str, ru: &str, ja: &str) -> Value {
    json!({"id": id, "name": name, "russian": ru, "japanese": ja, "poster": null})
}

async fn title(db: &PgPool, shikimori: i64) -> i64 {
    sqlx::query_scalar("select id from catalog.titles where shikimori_id = $1")
        .bind(shikimori)
        .fetch_one(db)
        .await
        .unwrap()
}

async fn read(app: &TestApp, path: &str) -> Value {
    let (status, _, body) = get(app, &format!("/v1/public/{path}"), IP).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    serde_json::from_str(&body).unwrap()
}

#[sqlx::test]
async fn heroes_and_voices_are_collected_once_and_survive_a_dead_source(db: PgPool) {
    titles(&db).await;
    let mock = Mock::start().await;
    mock.on(
        GRAPHQL,
        vec![
            // весь пакет не поместился в предел ответа, по частям помещается
            reply(json!({"errors": [{"message": "Query result budget exceeded. Reduce limit or select fewer nested fields."}]})),
            reply(json!({"data": {"animes": [
                {"id": "2", "characterRoles": [role("10", "Main")]},
                {"id": "3", "characterRoles": [role("30", "Main")]},
            ]}})),
            reply(json!({"data": {"animes": [{"id": "1", "characterRoles": [role("10", "Main"), role("11", "Supporting")]}]}})),
            reply(json!({"data": {"characters": [hero("30", "Mia", "Миа"), hero("10", "Ken Hero", "Кэн")]}})),
            // исполнители первого героя, потом второго
            reply(json!({"data": {"people": [
                person("102", "John Smith", "Джон Смит", "ジョン・スミス"),
                person("100", "Yuuki Kaji", "Юки Кадзи", "梶 裕貴"),
            ]}})),
            reply(json!({"data": {"people": [person("100", "Yuuki Kaji", "Юки Кадзи", "梶 裕貴")]}})),
            Reply::status(500),
        ],
    )
    .on(
        "GET /api/characters/10",
        vec![reply(json!({"description": "Всё скрывал [character=1]от друга[/character].", "seyu": [{"id": 100}, {"id": 102}]}))],
    )
    .on(
        "GET /api/characters/30",
        vec![reply(json!({"description": null, "seyu": [{"id": 100}]}))],
    );
    let reg = registry(&mock, "shikimori", &[], &prefix()).await;
    assert_eq!(sync_characters(&db, &reg).await.unwrap(), 5);
    let asked = &mock.seen()[0].body;
    assert!(
        asked.contains("1,3,2") && !asked.contains('4'),
        "популярные первыми, хентай не спрашиваем: {asked}"
    );
    // всё известно: запросов больше нет
    let before = mock.seen().len();
    assert_eq!(sync_characters(&db, &reg).await.unwrap(), 0);
    assert_eq!(mock.seen().len(), before);

    // пора обновить, а источник лежит: данные остаются, проверенными их не считаем
    for sql in [
        "update catalog.title_characters_state set checked_at = now() - interval '200 days'",
        "update catalog.characters set checked_at = now() - interval '200 days'",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }
    sync_characters(&db, &reg).await.unwrap();
    let stale: i64 = sqlx::query_scalar("select count(*) from catalog.title_characters_state where checked_at < now() - interval '100 days'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(stale, 3);

    let (first, other) = (title(&db, 1).await, title(&db, 3).await);
    let app = TestApp::with_vars(db, &[("SHIKIMORI_IMAGES", "hotlink")]).await;
    let heroes = read(&app, &format!("titles/{first}/characters")).await;
    let items = heroes["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "второстепенных не берём: {heroes}");
    assert_eq!(items[0]["name"], "Кэн");
    assert_eq!(items[0]["image_url"], "https://img.example/10.webp");
    assert_eq!(items[0]["voices"].as_array().unwrap().len(), 1);
    assert_eq!(items[0]["voices"][0]["name"], "Юки Кадзи");

    let id = items[0]["id"].as_i64().unwrap();
    let card = read(&app, &format!("characters/{id}")).await;
    assert_eq!(card["description"], "Всё скрывал от друга.");
    assert_eq!(card["name_orig"], "Ken Hero");
    let roles = card["voices"][0]["roles"].as_array().unwrap();
    assert_eq!(
        roles.len(),
        1,
        "сам герой и его фильм — не другая роль: {card}"
    );
    assert_eq!(roles[0]["name"], "Миа");
    assert_eq!(roles[0]["title"]["id"], other);
}

#[sqlx::test]
async fn english_names_have_no_russian_and_hidden_titles_hide_their_heroes(db: PgPool) {
    titles(&db).await;
    for sql in [
        "insert into catalog.characters (provider, external_id, name, name_ru, name_ja, description)
         values ('shikimori', '10', 'Ken Hero', 'Кэн', '名前', 'Описание'), ('shikimori', '40', 'Secret', 'Тайна', null, null)",
        "insert into catalog.people (provider, external_id, name, name_ru) values ('shikimori', '100', 'Yuuki Kaji', 'Юки Кадзи')",
        "insert into catalog.title_characters (title_id, character_id, rank)
         select t.id, c.id, 0 from catalog.titles t join catalog.characters c on (t.shikimori_id, c.external_id) in ((1, '10'), (4, '40'))",
        "insert into catalog.character_voices (character_id, person_id, rank) select c.id, p.id, 0 from catalog.characters c, catalog.people p",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }
    let ids: Vec<i64> =
        sqlx::query_scalar("select id from catalog.characters order by external_id")
            .fetch_all(&db)
            .await
            .unwrap();
    let (open, adult) = (title(&db, 1).await, title(&db, 4).await);
    let app = TestApp::with_vars(db, &[]).await;
    let list = read(&app, &format!("titles/{open}/characters?lang=en")).await;
    assert_eq!(list["items"][0]["name"], "Ken Hero");
    assert_eq!(list["items"][0]["voices"][0]["name"], "Yuuki Kaji");
    let card = read(&app, &format!("characters/{}?lang=en", ids[0])).await;
    assert!(card.get("description").is_none(), "{card}");
    assert_eq!(
        card["voices"][0]["roles"],
        json!([]),
        "роль в хентае не показываем"
    );

    let hidden = read(&app, &format!("titles/{adult}/characters")).await;
    assert_eq!(hidden["items"], json!([]));
    let (status, _, _) = get(&app, &format!("/v1/public/characters/{}", ids[1]), IP).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn a_character_has_its_own_page_linked_from_the_title_and_the_sitemap(db: PgPool) {
    titles(&db).await;
    for sql in [
        "insert into catalog.characters (provider, external_id, name, name_ru, name_ja, description)
         values ('shikimori', '10', 'Ken Hero', 'Кэн {{x}}', '名前', 'Он и есть злодей.'), ('shikimori', '11', 'Mute', 'Немой', null, null),
                ('shikimori', '40', 'Secret', 'Тайна', null, null)",
        "insert into catalog.people (provider, external_id, name, name_ru) values ('shikimori', '100', 'Yuuki Kaji', 'Юки Кадзи')",
        "insert into catalog.title_characters (title_id, character_id, rank)
         select t.id, c.id, 0 from catalog.titles t join catalog.characters c on (t.shikimori_id, c.external_id) in ((1, '10'), (2, '10'), (4, '40'))",
        "insert into catalog.title_characters (title_id, character_id, rank)
         select t.id, c.id, 1 from catalog.titles t join catalog.characters c on (t.shikimori_id, c.external_id) in ((1, '11'))",
        "insert into catalog.character_voices (character_id, person_id, rank)
         select c.id, p.id, 0 from catalog.characters c, catalog.people p where c.external_id <> '11'",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }
    let ids: Vec<i64> =
        sqlx::query_scalar("select id from catalog.characters order by external_id")
            .fetch_all(&db)
            .await
            .unwrap();
    let (ken, mute, secret) = (ids[0], ids[1], ids[2]);
    let (open, movie) = (title(&db, 1).await, title(&db, 2).await);
    let site = "https://neksa.example";
    let app = TestApp::with_vars(db, &[("SITE_PUBLIC_URL", site)]).await;
    let html = async |path: String| {
        let (status, _, body) = get(&app, &format!("/v1/public/{path}"), IP).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    };

    let page = html(format!("pages/character/{ken}")).await;
    for part in [
        "<title>Кэн &#123;&#123;x&#125;&#125; из аниме «Герой»: кто озвучивает</title>".to_owned(),
        format!(r#"<link rel="canonical" href="{site}/character/{ken}-ken-hero">"#),
        format!(r#"hreflang="en" href="{site}/en/character/{ken}-ken-hero""#),
        "<p>Главный персонаж аниме «Герой». Озвучка на японском: Юки Кадзи.</p>".into(),
        "<summary>Описание, возможны спойлеры</summary><p>Он и есть злодей.</p>".into(),
        format!(r#"<a href="/anime/{movie}-hero-movie">Герой: фильм</a>"#),
        "https://schema.org/BreadcrumbList".into(),
    ] {
        assert!(page.contains(&part), "{part}: {page}");
    }
    let (head, _) = page.split_once("<!--body-->").unwrap();
    assert!(!head.contains("злодей"), "спойлер в превью: {head}");
    assert!(!head.contains("noindex"), "{head}");

    let english = html(format!("pages/character/{ken}?lang=en")).await;
    assert!(
        english.contains("<title>Ken Hero from Hero: voice actor and roles</title>")
            && english.contains("A main character of Hero. Voiced in Japanese by Yuuki Kaji.")
            && !english.contains(|c: char| matches!(c, 'а'..='я' | 'А'..='Я')),
        "{english}"
    );
    // без озвучки сказать нечего: страница есть, поисковикам её не предлагаем
    let thin = html(format!("pages/character/{mute}")).await;
    assert!(thin.contains(r#"content="noindex, follow""#), "{thin}");
    assert!(!thin.contains("hreflang"), "{thin}");
    for lost in [secret, 999_999] {
        assert_eq!(html(format!("pages/character/{lost}")).await, "");
    }

    let anime = html(format!("pages/anime/{open}")).await;
    assert!(
        anime.contains(&format!(
            r#"<h2>Главные герои</h2><ul><li><a href="/character/{ken}-ken-hero">Кэн &#123;&#123;x&#125;&#125;</a>. Озвучка на японском: Юки Кадзи</li>"#
        )),
        "{anime}"
    );
    let map = sitemap(&app, IP).await;
    for path in ["/character/", "/en/character/"] {
        assert!(
            map.contains(&format!("<loc>{site}{path}{ken}-ken-hero</loc>")),
            "{map}"
        );
    }
    assert!(
        !map.contains(&format!("/character/{mute}"))
            && !map.contains(&format!("/character/{secret}")),
        "{map}"
    );

    // о персонаже сообщаем поисковикам, а когда узнали новое — ещё раз
    let mock = Mock::start().await;
    mock.on("/indexnow", vec![Reply::status(200)]);
    let job = IndexNow {
        site: site.into(),
        endpoint: format!("{}/indexnow", mock.url),
    };
    job.run(&app.pool, true).await.unwrap();
    assert_eq!(job.run(&app.pool, true).await.unwrap(), 0, "уже сообщили");
    sqlx::query("update catalog.characters set description = 'Другое.' where id = $1")
        .bind(ken)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(job.run(&app.pool, true).await.unwrap(), 1);
    for seen in mock.seen() {
        assert!(
            seen.body
                .contains(&format!("{site}/en/character/{ken}-ken-hero")),
            "{}",
            seen.body
        );
    }
}

/// Герой сериала 1 и его старой версии 2 с двумя голосами, у чужого героя голос один.
async fn two_voices(db: &PgPool) -> Vec<i64> {
    titles(db).await;
    for sql in [
        "insert into catalog.title_names (title_id, name, lang, kind) select id, 'ヒーロー', 'ja', 'synonym' from catalog.titles where shikimori_id = 1",
        "insert into catalog.characters (provider, external_id, name, name_ja, checked_at) values ('shikimori', '10', 'Ken Hero', 'ケン・ヒーロー', now()), ('shikimori', '30', 'Mia', 'ミア', now())",
        "insert into catalog.people (provider, external_id, name, name_ja)
         values ('shikimori', '100', 'Old Voice', '古川 登志夫'), ('shikimori', '101', 'New Voice', '梶 裕貴')",
        "insert into catalog.title_characters (title_id, character_id, rank)
         select t.id, c.id, 0 from catalog.titles t join catalog.characters c on (t.shikimori_id, c.external_id) in ((1, '10'), (2, '10'), (3, '30'))",
        "insert into catalog.character_voices (character_id, person_id, rank)
         select c.id, p.id, 0 from catalog.characters c join catalog.people p on (c.external_id, p.external_id) in (('10', '100'), ('10', '101'), ('30', '100'))",
    ] {
        sqlx::query(sql).execute(db).await.unwrap();
    }
    sqlx::query_scalar("select id from catalog.characters order by external_id")
        .fetch_all(db)
        .await
        .unwrap()
}

fn voices(list: &Value) -> Vec<&str> {
    let voices = list["items"][0]["voices"].as_array().unwrap();
    voices.iter().map(|v| v["name"].as_str().unwrap()).collect()
}

#[sqlx::test]
async fn a_title_shows_only_the_voice_of_its_own_cast(db: PgPool) {
    let heroes = two_voices(&db).await;
    let (series, movie) = (title(&db, 1).await, title(&db, 2).await);
    let mock = Mock::start().await;
    let works = json!({"works": [
        {"id": 70, "title": "ヒーロー 2期", "mal_anime_id": "777"},
        {"id": 71, "title": "ヒーロー", "mal_anime_id": "1"},
    ], "next_page": null});
    mock.on("GET /v1/works", vec![reply(works), reply(json!({"works": [], "next_page": null}))])
        .on(
            "GET /v1/casts",
            vec![reply(json!({"casts": [
                {"id": 1, "name": "梶裕貴", "character": {"name": "ケン=ヒーロー"}, "person": {"name": "梶裕貴", "name_en": "Kaji, Yuuki"}},
                {"id": 2, "name": "古川登志夫", "character": {"name": "ボス"}, "person": {"name": "古川登志夫", "name_en": ""}},
            ], "next_page": null}))],
        );
    let reg = registry(&mock, "shikimori,annict", &[], &prefix()).await;
    // у героя третьего тайтла голос один: о нём не спрашиваем
    assert_eq!(sync_cast(&db, &reg).await.unwrap(), 2);
    let casts: Vec<_> = mock
        .seen()
        .into_iter()
        .filter(|r| r.path.contains("casts"))
        .collect();
    assert_eq!(casts.len(), 1);
    assert_eq!(sync_cast(&db, &reg).await.unwrap(), 0, "всё проверено");

    let app = TestApp::with_vars(db.clone(), &[]).await;
    let own = read(&app, &format!("titles/{series}/characters")).await;
    assert_eq!(voices(&own), ["New Voice"]);
    // источник тайтла не знает: остаются все голоса
    let unknown = read(&app, &format!("titles/{movie}/characters")).await;
    assert_eq!(voices(&unknown).len(), 2);
    let card = read(&app, &format!("characters/{}", heroes[0])).await;
    let of = |name: &str| {
        let all = card["voices"].as_array().unwrap();
        all.iter().find(|v| v["name"] == name).unwrap().clone()
    };
    assert_eq!(of("New Voice")["title_ids"], json!([series]));
    assert_eq!(of("Old Voice")["title_ids"], json!([]));
    // старый голос озвучил этого героя только в фильме: его роль ведёт туда
    let other = read(&app, &format!("characters/{}", heroes[1])).await;
    assert_eq!(
        other["voices"][0]["roles"][0]["title"]["id"], movie,
        "{other}"
    );
}

#[sqlx::test]
async fn a_dead_cast_source_keeps_what_is_known(db: PgPool) {
    two_voices(&db).await;
    let series = title(&db, 1).await;
    sqlx::query("insert into catalog.title_external_ids (title_id, provider, external_id) values ($1, 'annict', '71')")
        .bind(series)
        .execute(&db)
        .await
        .unwrap();
    let mock = Mock::start().await;
    mock.on(
        "GET /v1/casts",
        vec![
            reply(json!({"casts": [{"id": 1, "character": {"name": "ケン・ヒーロー"}, "person": {"name": "梶 裕貴"}}], "next_page": null})),
            Reply::status(500),
        ],
    )
    .on("GET /v1/works", vec![reply(json!({"works": [], "next_page": null}))]);
    let reg = registry(&mock, "shikimori,annict", &[], &prefix()).await;
    sync_cast(&db, &reg).await.unwrap();
    sqlx::query("update catalog.title_cast_state set checked_at = now() - interval '200 days'")
        .execute(&db)
        .await
        .unwrap();
    sync_cast(&db, &reg).await.unwrap();
    let app = TestApp::with_vars(db.clone(), &[]).await;
    let list = read(&app, &format!("titles/{series}/characters")).await;
    assert_eq!(voices(&list), ["New Voice"]);
    // без Annict задача ничего не делает
    let off = registry(&mock, "shikimori", &[], &prefix()).await;
    assert_eq!(sync_cast(&db, &off).await.unwrap(), 0);
}
