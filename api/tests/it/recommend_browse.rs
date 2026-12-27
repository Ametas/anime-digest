//! Подбор по каталогу через HTTP: флаг, фильтры, порядок по вкусу, правила дневника и франшиз, размер пула.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_api::services::catalog::franchise_link;
use axum::http::{Method, StatusCode};
use common::{TOK_DIARY, TestApp, shiki::Fixture, tags::tagged};
use serde_json::{Value, json};
use sqlx::PgPool;

const USER: i64 = 8804;
const PATH: &str = "/v1/me/recommendations";

fn show(id: i64, name: &str, genres: &[(i64, &str, &str)]) -> Fixture {
    let mut f = Fixture::new(id, name, name, "released");
    f.genres.clear();
    for g in genres {
        f = f.genre(g.0, g.1, g.2);
    }
    f
}

async fn seed(app: &TestApp, f: Fixture, kind: &str, aired: &str) -> i64 {
    let id = app.seed(&f).await;
    sqlx::query("update catalog.titles set kind = $2, aired_on = $3::date where id = $1")
        .bind(id)
        .bind(kind)
        .bind(aired)
        .execute(&app.pool)
        .await
        .unwrap();
    id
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

fn ids(body: &Value) -> Vec<i64> {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"]["id"].as_i64().unwrap())
        .collect()
}

const DRAMA: (i64, &str, &str) = (11, "Drama", "Драма");
const COMEDY: (i64, &str, &str) = (13, "Comedy", "Комедия");

#[sqlx::test]
async fn the_feature_is_off_until_the_flag_is_on(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.user_id(USER).await;
    for path in [PATH, "/v1/me/recommendations/facets"] {
        let r = app.get(path, TOK_DIARY, USER).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{path}: {:?}", r.body);
    }
}

#[sqlx::test]
async fn facets_list_kinds_years_and_genres_of_the_catalog(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    seed(&app, show(1, "A", &[DRAMA]), "tv", "2015-04-01").await;
    seed(&app, show(2, "B", &[DRAMA, COMEDY]), "movie", "2022-04-01").await;

    let r = app
        .get("/v1/me/recommendations/facets", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["year_min"], 2015);
    assert_eq!(r.body["year_max"], 2022);
    let kinds: Vec<&str> = r.body["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert!(
        kinds.contains(&"tv") && kinds.contains(&"movie"),
        "{kinds:?}"
    );
    let genres: Vec<&str> = r.body["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(genres, ["Драма", "Комедия"], "самые частые первыми");
}

#[sqlx::test]
async fn the_loved_genre_comes_first_and_the_diary_is_not_recommended_back(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let loved = seed(&app, show(10, "Loved", &[DRAMA]), "tv", "2018-04-01").await;
    let drama = seed(&app, show(11, "Drama new", &[DRAMA]), "tv", "2019-04-01").await;
    let comedy = seed(&app, show(12, "Comedy new", &[COMEDY]), "tv", "2019-04-01").await;
    let planned = seed(&app, show(13, "Planned", &[COMEDY]), "tv", "2019-04-01").await;
    watch(&app, loved, "completed", Some(10)).await;
    watch(&app, planned, "planned", None).await;
    // вес жанра — отклонение от вашего среднего: для «любимой драмы» нужен контраст, два нелюбимых тайтла другого жанра дают его
    for (i, name) in ["Bad one", "Bad two"].iter().enumerate() {
        let bad = seed(
            &app,
            show(14 + i as i64, name, &[COMEDY]),
            "tv",
            "2017-04-01",
        )
        .await;
        watch(&app, bad, "completed", Some(3)).await;
    }

    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let got = ids(&r.body);
    assert!(!got.contains(&loved), "просмотренное не предлагается");
    assert_eq!(got[0], drama, "любимый жанр выше: {got:?}");
    assert!(got.contains(&comedy) && got.contains(&planned));
    assert_eq!(r.body["pool"], 3);
    assert_eq!(r.body["profile_ready"], true);

    let top = &r.body["items"][0];
    assert_eq!(top["tag"], "fresh");
    // «почему подходит» говорит только о том, что у вкуса подтверждено: в дневнике из трёх франшиз характерных жанров ещё нет (см. explanation-тест ниже)
    assert_eq!(top["matched_genres"], json!([]));
    let planned_item = r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"]["id"] == planned)
        .unwrap();
    assert_eq!(planned_item["tag"], "in_plans");

    let r = app
        .get(&format!("{PATH}?include_planned=false"), TOK_DIARY, USER)
        .await;
    assert!(!ids(&r.body).contains(&planned), "{:?}", r.body);
    assert_eq!(r.body["pool"], 2);
}

#[sqlx::test]
async fn filters_narrow_the_pool_by_year_kind_and_genres(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let old = seed(&app, show(20, "Old", &[DRAMA, COMEDY]), "tv", "2005-04-01").await;
    let film = seed(&app, show(21, "Film", &[DRAMA]), "movie", "2020-04-01").await;
    let both = seed(&app, show(22, "Both", &[DRAMA, COMEDY]), "tv", "2021-04-01").await;

    let gid = |name: &'static str| {
        let pool = app.pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>("select id from catalog.genres where name_ru = $1")
                .bind(name)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    let (drama_id, comedy_id) = (gid("Драма").await, gid("Комедия").await);
    let q = |s: &str| format!("{PATH}?{s}");
    let r = app.get(&q("year_from=2015"), TOK_DIARY, USER).await;
    let mut got = ids(&r.body);
    got.sort();
    assert_eq!(got, [film, both]);

    let r = app.get(&q("kinds=movie"), TOK_DIARY, USER).await;
    assert_eq!(ids(&r.body), [film]);

    // жанры — «И»: нужны оба
    let r = app
        .get(
            &q(&format!("genres={drama_id},{comedy_id}")),
            TOK_DIARY,
            USER,
        )
        .await;
    let mut got = ids(&r.body);
    got.sort();
    let mut want = vec![old, both];
    want.sort();
    assert_eq!(got, want);

    let r = app
        .get(
            &q(&format!("year_to=2010&kinds=tv,movie&genres={drama_id}")),
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(ids(&r.body), [old]);
    assert_eq!(r.body["pool"], 1);
}

#[sqlx::test]
async fn side_stories_and_prequels_follow_the_toggles(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let s1 = seed(&app, show(30, "S1", &[DRAMA]), "tv", "2019-04-01").await;
    let s2 = seed(&app, show(31, "S2", &[DRAMA]), "tv", "2020-04-01").await;
    let special = seed(&app, show(32, "Special", &[DRAMA]), "special", "2020-09-01").await;
    let mut tx = app.pool.begin().await.unwrap();
    franchise_link::link(&mut tx, "shikimori", "browse1", &[s1, s2, special])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query(
        "update catalog.franchise_titles set side_story = (title_id = $1) where title_id = any($2)",
    )
    .bind(special)
    .bind([s1, s2, special].to_vec())
    .execute(&app.pool)
    .await
    .unwrap();
    watch(&app, s2, "completed", Some(9)).await;

    // по умолчанию — приквел с бейджем, спешл скрыт
    let r = app
        .get(&format!("{PATH}?include_side=false"), TOK_DIARY, USER)
        .await;
    assert_eq!(ids(&r.body), [s1], "{:?}", r.body);
    assert_eq!(r.body["items"][0]["tag"], "prequel");

    let r = app
        .get(&format!("{PATH}?include_side=true"), TOK_DIARY, USER)
        .await;
    let side = r.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"]["id"] == special)
        .unwrap();
    assert_eq!(side["tag"], "side_story");

    let r = app
        .get(
            &format!("{PATH}?include_side=false&include_prequels=false"),
            TOK_DIARY,
            USER,
        )
        .await;
    assert!(ids(&r.body).is_empty(), "{:?}", r.body);
    assert_eq!(r.body["pool"], 0);
}

#[sqlx::test]
async fn the_side_story_default_follows_the_diary_setting(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let s1 = seed(&app, show(40, "S1", &[DRAMA]), "tv", "2019-04-01").await;
    let special = seed(&app, show(41, "Special", &[DRAMA]), "special", "2019-09-01").await;
    let mut tx = app.pool.begin().await.unwrap();
    franchise_link::link(&mut tx, "shikimori", "browse2", &[s1, special])
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::query(
        "update catalog.franchise_titles set side_story = (title_id = $1) where title_id = any($2)",
    )
    .bind(special)
    .bind([s1, special].to_vec())
    .execute(&app.pool)
    .await
    .unwrap();

    let r = app
        .put(
            "/v1/me/diary/settings",
            TOK_DIARY,
            USER,
            json!({"list_public": false, "notify_new_episodes": false, "main_story_only": true}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert!(!ids(&r.body).contains(&special));
    let r = app
        .put(
            "/v1/me/diary/settings",
            TOK_DIARY,
            USER,
            json!({"list_public": false, "notify_new_episodes": false, "main_story_only": false}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert!(ids(&r.body).contains(&special));
}

#[sqlx::test]
async fn pages_and_bad_parameters(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    for i in 0..3 {
        seed(
            &app,
            show(50 + i, &format!("T{i}"), &[DRAMA]),
            "tv",
            "2019-04-01",
        )
        .await;
    }
    let r = app.get(&format!("{PATH}?limit=2"), TOK_DIARY, USER).await;
    assert_eq!(ids(&r.body).len(), 2);
    assert_eq!(r.body["pool"], 3);
    let first = ids(&r.body);
    let r = app
        .get(&format!("{PATH}?limit=2&offset=2"), TOK_DIARY, USER)
        .await;
    assert_eq!(ids(&r.body).len(), 1);
    assert!(!first.contains(&ids(&r.body)[0]));

    for bad in [
        "limit=0",
        "limit=51",
        "offset=501",
        "year_from=2020&year_to=2010",
        "genres=x",
        "kinds=TV",
    ] {
        let r = app.get(&format!("{PATH}?{bad}"), TOK_DIARY, USER).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
    }
}

#[sqlx::test]
async fn adult_titles_never_get_into_recommendations(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let ok = seed(&app, show(60, "Fine", &[DRAMA]), "tv", "2019-04-01").await;
    let hidden = seed(&app, show(61, "Hidden", &[DRAMA]), "tv", "2019-04-01").await;
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(hidden)
        .execute(&app.pool)
        .await
        .unwrap();
    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(ids(&r.body), [ok]);
}

async fn sorted_ids(app: &TestApp, query: &str) -> (Vec<i64>, Value) {
    let r = app.get(&format!("{PATH}?{query}"), TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{query}: {:?}", r.body);
    let mut got = ids(&r.body);
    got.sort_unstable();
    (got, r.body)
}

#[sqlx::test]
async fn tag_filters_pick_by_flags_exclusions_and_level_ranges_and_say_how_many_untagged_titles_are_hidden(
    pool: PgPool,
) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let a = seed(&app, show(21, "A", &[DRAMA]), "tv", "2020-04-01").await;
    let b = seed(&app, show(22, "B", &[DRAMA]), "tv", "2020-04-01").await;
    let untagged = seed(&app, show(23, "C", &[DRAMA]), "tv", "2020-04-01").await;
    let pilot_only = seed(&app, show(24, "D", &[DRAMA]), "tv", "2020-04-01").await;
    tagged(
        &app,
        a,
        "batch",
        &[
            ("isekai", None),
            ("fanservice", Some(3)),
            ("comedy", Some(2)),
        ],
    )
    .await;
    tagged(
        &app,
        b,
        "batch",
        &[("isekai", None), ("harem", None), ("fanservice", Some(0))],
    )
    .await;
    // теги пилота владельца в подбор не попадают: для подбора тайтл не размечен
    tagged(&app, pilot_only, "pilot", &[("isekai", None)]).await;
    let sorted = |mut v: Vec<i64>| {
        v.sort_unstable();
        v
    };

    // без фильтра по тегам все четверо, и числа «скрыто» нет
    let (all, body) = sorted_ids(&app, "").await;
    assert_eq!(all, sorted(vec![a, b, untagged, pilot_only]));
    assert!(body["untagged_hidden"].is_null());

    let (got, body) = sorted_ids(&app, "tags=isekai").await;
    assert_eq!(got, sorted(vec![a, b]), "нужен флаг");
    assert_eq!(body["untagged_hidden"], 2, "неразмеченные скрыты не молча");
    assert_eq!(
        sorted_ids(&app, "tags=isekai&tags_not=harem").await.0,
        [a],
        "флаг исключён"
    );
    assert_eq!(
        sorted_ids(&app, "levels=fanservice:2-3").await.0,
        [a],
        "уровень не ниже 2"
    );
    assert_eq!(
        sorted_ids(&app, "tags=isekai&levels=fanservice:0-1")
            .await
            .0,
        [b]
    );
    assert_eq!(
        sorted_ids(&app, "levels=fanservice:2-3,comedy:2").await.0,
        [a],
        "несколько уровней сразу"
    );
    assert_eq!(
        sorted_ids(&app, "tags=isekai,harem").await.0,
        [b],
        "нужны все флаги"
    );

    // карточка показывает флаги и заметные уровни
    let (_, body) = sorted_ids(&app, "tags=isekai&levels=fanservice:3").await;
    let badges = body["items"][0]["tags"].as_array().unwrap();
    let keys: Vec<&str> = badges.iter().map(|t| t["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["isekai", "fanservice"]);
    assert_eq!(badges[1]["level"], 3);

    // более свежий боевой прогон заменяет теги
    tagged(&app, a, "batch", &[("harem", None)]).await;
    // правки каталога готовый рейтинг увидит через час, поэтому здесь другие рамки (год, который ничего не отсекает)
    assert_eq!(sorted_ids(&app, "tags=isekai&year_from=1950").await.0, [b]);
    assert_eq!(
        sorted_ids(&app, "tags=harem&year_from=1950").await.0,
        sorted(vec![a, b])
    );

    for bad in [
        "tags=made_up",
        "tags=fanservice",
        "levels=isekai:1-2",
        "levels=fanservice:3-1",
        "levels=fanservice",
        "tags=isekai&tags_not=isekai",
    ] {
        let r = app.get(&format!("{PATH}?{bad}"), TOK_DIARY, USER).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
    }
}

#[sqlx::test]
async fn facets_list_the_tags_of_the_catalog_with_counts_and_the_coverage(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let a = seed(&app, show(31, "A", &[DRAMA]), "tv", "2020-04-01").await;
    let b = seed(&app, show(32, "B", &[DRAMA]), "tv", "2020-04-01").await;
    seed(&app, show(33, "C", &[DRAMA]), "tv", "2020-04-01").await;
    tagged(
        &app,
        a,
        "batch",
        &[("isekai", None), ("fanservice", Some(2))],
    )
    .await;
    tagged(&app, b, "batch", &[("isekai", None)]).await;

    let r = app
        .get("/v1/me/recommendations/facets", TOK_DIARY, USER)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (
            r.body["tagged_titles"].as_i64(),
            r.body["visible_titles"].as_i64()
        ),
        (Some(2), Some(3))
    );
    let tags = r.body["tags"].as_array().unwrap();
    let found = |k: &str| tags.iter().find(|t| t["key"] == k).cloned().unwrap();
    assert_eq!(
        (
            found("isekai")["count"].as_i64(),
            found("isekai")["kind"].as_str()
        ),
        (Some(2), Some("flag"))
    );
    assert_eq!(
        (
            found("fanservice")["count"].as_i64(),
            found("fanservice")["kind"].as_str()
        ),
        (Some(1), Some("level"))
    );
    assert!(
        tags.iter().all(|t| t["key"] != "harem"),
        "тегов, которых нет в каталоге, в списке нет"
    );
}

#[sqlx::test]
async fn tags_you_loved_lift_a_title_and_explain_why_while_untagged_titles_keep_their_place(
    pool: PgPool,
) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    // в дневнике три любимых тайтла с «исекаем» и три нелюбимых со «школой»; жанр у всех один, поэтому разницу дают только теги
    for i in 0..3 {
        let loved = seed(
            &app,
            show(40 + i, &format!("L{i}"), &[DRAMA]),
            "tv",
            "2018-04-01",
        )
        .await;
        tagged(
            &app,
            loved,
            "batch",
            &[("isekai", None), ("fanservice", Some(3))],
        )
        .await;
        watch(&app, loved, "completed", Some(10)).await;
        let disliked = seed(
            &app,
            show(50 + i, &format!("D{i}"), &[DRAMA]),
            "tv",
            "2018-04-01",
        )
        .await;
        tagged(
            &app,
            disliked,
            "batch",
            &[("school", None), ("fanservice", Some(3))],
        )
        .await;
        watch(&app, disliked, "completed", Some(4)).await;
    }
    // у кандидатов только свой тег: общий для всей истории уровень фансервиса был бы признаком «похож на всё, что вы смотрите» и поднимал бы любой размеченный тайтл
    let isekai = seed(&app, show(60, "X", &[DRAMA]), "tv", "2020-04-01").await;
    let school = seed(&app, show(61, "Y", &[DRAMA]), "tv", "2020-04-01").await;
    let untagged = seed(&app, show(62, "Z", &[DRAMA]), "tv", "2020-04-01").await;
    tagged(&app, isekai, "batch", &[("isekai", None)]).await;
    tagged(&app, school, "batch", &[("school", None)]).await;

    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        ids(&r.body),
        [isekai, untagged, school],
        "любимый тег выше, неразмеченный в середине, нелюбимый ниже"
    );

    // в каталоге из восьми тайтлов ничто не «встречается заметно чаще, чем в каталоге»: объяснять по тегам нечем, и выдача этого не выдумывает
    for i in r.body["items"].as_array().unwrap() {
        assert_eq!(i["matched_tags"], json!([]), "{i:?}");
    }
}

#[sqlx::test]
async fn titles_like_your_loved_ones_beat_a_catalog_legend_and_are_explained_by_them(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    // дневник: шесть любимых тайтлов про игровой мир и турниры и шесть нелюбимых романтики; «взрослые герои» есть у всех
    for i in 0..6 {
        let loved = seed(
            &app,
            show(70 + i, &format!("Sword Game {i}"), &[DRAMA]),
            "tv",
            "2016-04-01",
        )
        .await;
        tagged(
            &app,
            loved,
            "batch",
            &[
                ("game_world", None),
                ("tournament_battles", None),
                ("adult_cast", None),
            ],
        )
        .await;
        watch(&app, loved, "completed", Some(10)).await;
        let disliked = seed(
            &app,
            show(80 + i, &format!("Love Story {i}"), &[DRAMA]),
            "tv",
            "2016-04-01",
        )
        .await;
        tagged(
            &app,
            disliked,
            "batch",
            &[("romance_main", None), ("adult_cast", None)],
        )
        .await;
        watch(&app, disliked, "completed", Some(3)).await;
    }
    let rpg = seed(&app, show(90, "New RPG", &[DRAMA]), "tv", "2024-04-01").await;
    let romance = seed(&app, show(91, "New Romance", &[DRAMA]), "tv", "2024-04-01").await;
    let legend = seed(&app, show(92, "Legend", &[DRAMA]), "tv", "2024-04-01").await;
    tagged(
        &app,
        rpg,
        "batch",
        &[("game_world", None), ("adult_cast", None)],
    )
    .await;
    tagged(
        &app,
        romance,
        "batch",
        &[("romance_main", None), ("adult_cast", None)],
    )
    .await;
    tagged(&app, legend, "batch", &[("sports", None)]).await;
    for (id, score, members) in [
        (rpg, 7.4_f64, 20_000),
        (romance, 8.6, 200_000),
        (legend, 9.3, 900_000),
    ] {
        sqlx::query("update catalog.titles set score = $2, members = $3 where id = $1")
            .bind(id)
            .bind(score)
            .bind(members)
            .execute(&app.pool)
            .await
            .unwrap();
    }

    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        ids(&r.body),
        [rpg, romance, legend],
        "похожее на любимое выше всего; легенда вне ниши уходит вниз, а похожее на нелюбимое идёт после любимого"
    );
    let top = &r.body["items"][0];
    let similar: Vec<&str> = top["similar_to"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert!(
        !similar.is_empty() && similar.iter().all(|n| n.starts_with("Sword Game")),
        "{similar:?}"
    );
    assert_eq!(
        r.body["items"][1]["similar_to"],
        json!([]),
        "на нелюбимое «похоже на» не пишем"
    );

    // сводка: характерное для истории названо, проверка оценок по франшизам посчитана
    let t = app
        .get("/v1/me/recommendations/taste", TOK_DIARY, USER)
        .await;
    assert_eq!(t.status, StatusCode::OK, "{:?}", t.body);
    assert_eq!(t.body["franchises"], 12);
    assert!(
        t.body["fit"]["validation"].is_number(),
        "{:?}",
        t.body["fit"]
    );
}

#[sqlx::test]
async fn the_explanation_names_only_what_stands_out_of_the_catalog(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    // каталог: тридцать фильмов-комедий (фон), в дневнике три сериала про игровой мир и драму
    for i in 0..30 {
        seed(
            &app,
            show(300 + i, &format!("Filler {i}"), &[COMEDY]),
            "movie",
            "2015-04-01",
        )
        .await;
    }
    for i in 0..3 {
        let t = seed(
            &app,
            show(100 + i, &format!("Mine {i}"), &[DRAMA]),
            "tv",
            "2018-04-01",
        )
        .await;
        tagged(
            &app,
            t,
            "batch",
            &[("game_world", None), ("adult_cast", None)],
        )
        .await;
        watch(&app, t, "completed", Some(9)).await;
    }
    let near = seed(&app, show(200, "Near", &[DRAMA]), "tv", "2022-04-01").await;
    tagged(
        &app,
        near,
        "batch",
        &[("game_world", None), ("adult_cast", None)],
    )
    .await;

    let r = app.get(&format!("{PATH}?kinds=tv"), TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(ids(&r.body), [near]);
    let top = &r.body["items"][0];
    assert_eq!(top["matched_genres"], json!(["Драма"]));
    let keys: Vec<&str> = top["matched_tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap())
        .collect();
    assert!(keys.contains(&"game_world"), "{keys:?}");

    let t = app
        .get("/v1/me/recommendations/taste", TOK_DIARY, USER)
        .await;
    assert_eq!(t.status, StatusCode::OK, "{:?}", t.body);
    assert_eq!(t.body["franchises"], 3);
    let genres: Vec<&str> = t.body["typical_genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(genres, ["Драма"], "{:?}", t.body);
    let tags: Vec<&str> = t.body["typical_tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["key"].as_str().unwrap())
        .collect();
    assert!(tags.contains(&"game_world"), "{tags:?}");
}

#[sqlx::test]
async fn a_neighbouring_level_is_closer_to_your_history_than_a_distant_one(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    // в дневнике три тайтла с мрачностью 1; кандидаты отличаются только уровнем: 2 (рядом, хотя корзина другая) и 3 (далеко)
    for i in 0..3 {
        let mine = seed(
            &app,
            show(80 + i, &format!("M{i}"), &[DRAMA]),
            "tv",
            "2018-04-01",
        )
        .await;
        tagged(
            &app,
            mine,
            "batch",
            &[("sports", None), ("darkness", Some(1))],
        )
        .await;
        watch(&app, mine, "completed", Some(9)).await;
    }
    let far = seed(&app, show(90, "Far", &[DRAMA]), "tv", "2022-04-01").await;
    let near = seed(&app, show(91, "Near", &[DRAMA]), "tv", "2022-04-01").await;
    tagged(
        &app,
        far,
        "batch",
        &[("sports", None), ("darkness", Some(3))],
    )
    .await;
    tagged(
        &app,
        near,
        "batch",
        &[("sports", None), ("darkness", Some(2))],
    )
    .await;

    let r = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(ids(&r.body), [near, far], "{:?}", r.body);
}

/// «С этим смотрят» в выдаче: кандидат из списка похожих Shikimori любимого тайтла поднимается над таким же по признакам и объясняется этим тайтлом.
/// Без списков (воркер ещё не загрузил, Shikimori недоступен) выдача та же, что раньше: источник при подборе не нужен.
#[sqlx::test]
async fn titles_watched_with_your_favourite_rise_and_say_so(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let loved = seed(&app, show(10, "Loved", &[DRAMA]), "tv", "2018-04-01").await;
    watch(&app, loved, "completed", Some(10)).await;
    for (i, name) in ["Bad one", "Bad two"].iter().enumerate() {
        let bad = seed(
            &app,
            show(14 + i as i64, name, &[COMEDY]),
            "tv",
            "2017-04-01",
        )
        .await;
        watch(&app, bad, "completed", Some(3)).await;
    }
    // два одинаковых по признакам кандидата; первый по id выше при равенстве, второй называет список похожих любимого тайтла
    let plain = seed(
        &app,
        show(20, "Plain comedy", &[COMEDY]),
        "tv",
        "2019-04-01",
    )
    .await;
    let co = seed(
        &app,
        show(21, "Watched together", &[COMEDY]),
        "tv",
        "2019-04-01",
    )
    .await;
    let position = |body: &Value, id: i64| ids(body).iter().position(|x| *x == id).unwrap();

    let before = app.get(PATH, TOK_DIARY, USER).await;
    assert_eq!(before.status, StatusCode::OK, "{:?}", before.body);
    assert!(
        before.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["watched_with"].is_null()),
        "без списков объяснения нет: {:?}",
        before.body
    );

    sqlx::query(
        "insert into catalog.title_similar (title_id, similar_id, rank) values ($1, $2, 0)",
    )
    .bind(loved)
    .bind(co)
    .execute(&app.pool)
    .await
    .unwrap();
    // список обновился в каталоге: другие рамки (год ничего не отсекает), чтобы рейтинг был не из кеша
    let after = app
        .get(&format!("{PATH}?year_from=1950"), TOK_DIARY, USER)
        .await;
    assert_eq!(after.status, StatusCode::OK, "{:?}", after.body);
    assert!(
        position(&after.body, co) < position(&after.body, plain),
        "смотрят вместе с любимым — выше такого же без сигнала: {:?}",
        ids(&after.body)
    );
    let item = after.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"]["id"] == co)
        .unwrap();
    assert_eq!(item["watched_with"], "Loved", "{item}");
    let other = after.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"]["id"] == plain)
        .unwrap();
    assert!(other["watched_with"].is_null(), "{other}");
}

/// Настроение сдвигает порядок по тегам-уровням, а не сужает пул: «полегче» поднимает смешное и светлое над мрачным, «помрачнее» — наоборот;
/// неразмеченный тайтл остаётся в выдаче. «Полегче» и «помрачнее» вместе и неизвестное настроение — 400.
#[sqlx::test]
async fn moods_reorder_by_tag_levels_without_narrowing_the_pool(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let loved = seed(&app, show(10, "Loved", &[DRAMA]), "tv", "2018-04-01").await;
    watch(&app, loved, "completed", Some(9)).await;
    let grim = seed(&app, show(20, "Grim", &[DRAMA]), "tv", "2019-04-01").await;
    let funny = seed(&app, show(21, "Funny", &[DRAMA]), "tv", "2019-04-01").await;
    let plain = seed(&app, show(22, "Untagged", &[DRAMA]), "tv", "2019-04-01").await;
    tagged(
        &app,
        grim,
        "batch",
        &[
            ("comedy", Some(0)),
            ("darkness", Some(3)),
            ("tension", Some(3)),
        ],
    )
    .await;
    tagged(
        &app,
        funny,
        "batch",
        &[
            ("comedy", Some(3)),
            ("darkness", Some(0)),
            ("tension", Some(0)),
        ],
    )
    .await;
    let order = |body: &Value| ids(body);
    let pos = |body: &Value, id: i64| order(body).iter().position(|x| *x == id).unwrap();

    let light = app
        .get(&format!("{PATH}?moods=light"), TOK_DIARY, USER)
        .await;
    assert_eq!(light.status, StatusCode::OK, "{:?}", light.body);
    assert!(
        pos(&light.body, funny) < pos(&light.body, grim),
        "{:?}",
        order(&light.body)
    );
    assert!(
        order(&light.body).contains(&plain),
        "неразмеченное не выпадает"
    );
    assert_eq!(light.body["pool"], 3, "пул тот же");

    let dark = app
        .get(&format!("{PATH}?moods=dark"), TOK_DIARY, USER)
        .await;
    assert_eq!(dark.status, StatusCode::OK, "{:?}", dark.body);
    assert!(
        pos(&dark.body, grim) < pos(&dark.body, funny),
        "{:?}",
        order(&dark.body)
    );

    for bad in ["light,dark", "happy", "deep,deep"] {
        let r = app
            .get(&format!("{PATH}?moods={bad}"), TOK_DIARY, USER)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
    }
}

/// Карточка тайтла несёт нашу разметку: флаги и все уровни в порядке словаря (у неразмеченного — пусто, блок не показывается); фасеты отдают
/// тон отдельно от независимых настроений, а тон с тремя переключателями сразу — допустимый запрос.
#[sqlx::test]
async fn the_title_card_carries_tags_and_levels_and_facets_split_the_tone(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    let marked = seed(&app, show(30, "Marked", &[DRAMA]), "tv", "2020-04-01").await;
    let plain = seed(&app, show(31, "Plain", &[DRAMA]), "tv", "2020-04-01").await;
    tagged(
        &app,
        marked,
        "batch",
        &[("darkness", Some(3)), ("isekai", None), ("comedy", Some(1))],
    )
    .await;
    let card = app
        .get(&format!("/v1/catalog/titles/{marked}"), TOK_DIARY, USER)
        .await;
    assert_eq!(card.status, StatusCode::OK, "{:?}", card.body);
    assert_eq!(
        card.body["tags"],
        json!([{"key": "isekai", "ru": "Исекай", "level": null}])
    );
    let levels: Vec<(String, i64)> = card.body["levels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["key"].as_str().unwrap().to_string(),
                l["level"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(levels.len(), 2, "{levels:?}");
    assert!(
        levels.contains(&("darkness".to_string(), 3))
            && levels.contains(&("comedy".to_string(), 1))
    );
    let empty = app
        .get(&format!("/v1/catalog/titles/{plain}"), TOK_DIARY, USER)
        .await;
    assert_eq!(
        (empty.body["tags"].clone(), empty.body["levels"].clone()),
        (json!([]), json!([]))
    );

    let facets = app
        .get("/v1/me/recommendations/facets", TOK_DIARY, USER)
        .await;
    assert_eq!(facets.body["tones"], json!(["light", "dark"]));
    assert_eq!(facets.body["moods"], json!(["romance", "action", "deep"]));
    let all = app
        .get(
            &format!("{PATH}?moods=light,romance,action,deep"),
            TOK_DIARY,
            USER,
        )
        .await;
    assert_eq!(all.status, StatusCode::OK, "{:?}", all.body);
}

/// Подбор тяжёлый, поэтому одинаковый запрос отвечает из памяти. Дневник изменился — считается заново, отметка серии ничего не меняет,
/// скрытый тайтл пропадает сразу, чужой ответ не достаётся никому.
#[sqlx::test]
async fn the_same_page_is_cached_until_the_diary_changes(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    app.user_id(USER + 1).await;
    let watching = seed(&app, show(10, "Watching", &[DRAMA]), "tv", "2018-04-01").await;
    let first = seed(&app, show(11, "First", &[DRAMA]), "tv", "2019-04-01").await;
    let second = seed(&app, show(12, "Second", &[COMEDY]), "tv", "2019-04-01").await;
    watch(&app, watching, "watching", None).await;
    let get = async |user: i64| {
        let r = app.get(PATH, TOK_DIARY, user).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let mut got = ids(&r.body);
        got.sort_unstable();
        got
    };
    let mut both = vec![first, second];
    both.sort_unstable();
    assert_eq!(get(USER).await, both);
    // новый тайтл каталога в готовый ответ не попал: значит, он из кеша
    let third = seed(&app, show(13, "Third", &[COMEDY]), "tv", "2020-04-01").await;
    assert_eq!(get(USER).await, both);
    assert!(
        get(USER + 1).await.contains(&third),
        "у другого человека свой ответ"
    );
    // отметка серии советы не меняет
    let url = format!("/v1/me/diary/entries/{watching}");
    let patch = async |body: Value| {
        let r = app
            .call(Method::PATCH, &url, Some(TOK_DIARY), Some(USER), Some(body))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    };
    patch(json!({"progress": 1})).await;
    assert_eq!(get(USER).await, both);
    // оценка меняет вкус: подбор считается заново
    patch(json!({"rating": 9})).await;
    assert!(get(USER).await.contains(&third));
    // скрытое из каталога не доживает в кеше
    sqlx::query("update catalog.titles set is_hidden = true where id = $1")
        .bind(third)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(get(USER).await, both);
}

/// Главная, страница подбора и «ещё» просят разные куски одного рейтинга: считается он один раз, порядок у кусков общий.
#[sqlx::test]
async fn pages_of_any_size_are_cut_from_one_ranking(pool: PgPool) {
    let app = TestApp::with_vars(pool, &[("RECOMMENDATIONS_ENABLED", "true")]).await;
    app.user_id(USER).await;
    for n in 0..5 {
        let f = show(20 + n, &format!("Title {n}"), &[DRAMA]);
        seed(&app, f, "tv", "2019-04-01").await;
    }
    let get = async |query: &str| {
        let r = app.get(&format!("{PATH}?{query}"), TOK_DIARY, USER).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(r.body["pool"], 5, "{query}");
        ids(&r.body)
    };
    let (home, again) = tokio::join!(get("limit=2"), get("limit=2"));
    assert_eq!(home, again);
    // тайтла, появившегося после расчёта, нет и на странице другого размера: она из того же рейтинга
    seed(&app, show(40, "Late", &[DRAMA]), "tv", "2020-04-01").await;
    let all = get("limit=20").await;
    assert_eq!(all.len(), 5);
    assert_eq!(all[..2], home);
    assert_eq!(get("limit=2&offset=2").await, all[2..4]);
    assert_eq!(get("limit=2&offset=5").await, Vec::<i64>::new());
    // глубоких страниц в верхушке рейтинга нет: для них он считается отдельно и видит новый тайтл
    let deep = app
        .get(&format!("{PATH}?limit=50&offset=20"), TOK_DIARY, USER)
        .await;
    assert_eq!(deep.body["pool"], 6);
}
