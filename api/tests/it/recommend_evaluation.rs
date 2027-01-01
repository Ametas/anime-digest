//! Офлайн-оценка подбора в админке: нужна админская сессия, считается по дневнику вошедшего администратора. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use axum::http::StatusCode;
use common::{
    TOK_DIARY,
    admin_rig::{Rig, rig},
    tags::{tagged, tagged_in},
};
use sqlx::PgPool;

const PATH: &str = "/v1/admin/recommendations/evaluation";

/// Загрузка «с этим смотрят» одна на процесс (статическое состояние в API): тесты, которые её запускают, идут по очереди, иначе второй получит 409.
static CO_WATCH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn tagged_diary_title(rig: &Rig, shiki: i64, rating: i16, tags: &[&str]) -> i64 {
    let id = rig
        .seed_diary(shiki, &format!("T{shiki}"), &format!("Т{shiki}"), rating)
        .await;
    tagged(
        &rig.app,
        id,
        "batch",
        &tags.iter().map(|t| (*t, None)).collect::<Vec<_>>(),
    )
    .await;
    id
}

#[sqlx::test]
async fn the_evaluation_runs_on_the_diary_of_the_admin_and_compares_with_simple_rules(
    pool: PgPool,
) {
    let rig = rig(pool, &[]).await;
    // девять франшиз истории «игрового» вкуса и каталог из «игровых» и «школьных» тайтлов
    for i in 0..9 {
        tagged_diary_title(&rig, 100 + i, 9, &["game_world", "tournament_battles"]).await;
    }
    for i in 0..10 {
        let t = rig.catalog_title(200 + i, 1000 + i as i32).await;
        tagged(
            &rig.app,
            t,
            "batch",
            &[("game_world", None), ("tournament_battles", None)],
        )
        .await;
    }
    for i in 0..20 {
        let t = rig.catalog_title(300 + i, 5000 + i as i32).await;
        tagged(
            &rig.app,
            t,
            "batch",
            &[("school", None), ("romance_main", None)],
        )
        .await;
    }
    let r = rig.get(PATH).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["folds"], 9, "{:?}", r.body);
    let models = r.body["models"].as_array().unwrap();
    let keys: Vec<&str> = models.iter().map(|m| m["key"].as_str().unwrap()).collect();
    assert_eq!(
        keys,
        [
            "random",
            "popularity",
            "quality",
            "interest_k10",
            "interest",
            "interest_pop30",
            "full",
            "full_k20",
            "full_pop45",
            "full_genres_x1",
            "full_genres_x15",
            "full_genres_x3",
            "full_levels_half",
            "full_no_levels",
            "full_no_families",
            "full_family_035",
            "full_k10",
            "full_k5",
            "full_pop15",
            "co_watch",
            "full_co30",
            "full_co60",
            "full_co100",
        ]
    );
    assert_eq!(
        r.body["tune_folds"].as_i64().unwrap() + r.body["report_folds"].as_i64().unwrap(),
        9
    );
    let get = |k: &str| models.iter().find(|m| m["key"] == k).unwrap();
    // одинаково размеченные «игровые» тайтлы делят места, поэтому средний перцентиль ниже единицы, а в первую десятку убранная попадает всегда
    assert!(
        get("interest_k10")["percentile"].as_f64().unwrap() > 0.8,
        "{:?}",
        get("interest_k10")
    );
    assert_eq!(
        get("interest_k10")["hit10"],
        1.0,
        "{:?}",
        get("interest_k10")
    );
    // школьные тайтлы популярнее «игровых», поэтому по популярности убранная франшиза оказывается в конце
    assert!(
        get("popularity")["percentile"].as_f64().unwrap() < 0.5,
        "{:?}",
        get("popularity")
    );
}

#[sqlx::test]
async fn a_short_history_gives_no_verdict_and_the_service_token_is_not_enough(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    tagged_diary_title(&rig, 100, 9, &["game_world"]).await;
    let r = rig.get(PATH).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["folds"], 0);
    assert_eq!(r.body["models"], serde_json::json!([]));
    let denied = rig.app.get(PATH, TOK_DIARY, 1).await;
    assert_ne!(denied.status, StatusCode::OK, "{:?}", denied.body);
}

#[sqlx::test]
async fn the_evaluation_can_use_the_v3_vocabulary_on_the_titles_tagged_by_it(pool: PgPool) {
    let rig = rig(pool, &[]).await;
    // история: тот же вкус в двух словарях; в каталоге у v3 размечена только часть тайтлов
    for i in 0..9 {
        let id = rig
            .seed_diary(100 + i, &format!("T{i}"), &format!("Т{i}"), 9)
            .await;
        tagged(&rig.app, id, "batch", &[("game_world", None)]).await;
        tagged_in(
            &rig.app,
            id,
            "v3",
            "batch",
            &[("level_system", None), ("boss_battles", None)],
        )
        .await;
    }
    for i in 0..10 {
        let t = rig.catalog_title(200 + i, 1000 + i as i32).await;
        tagged(&rig.app, t, "batch", &[("game_world", None)]).await;
        tagged_in(
            &rig.app,
            t,
            "v3",
            "batch",
            &[("level_system", None), ("boss_battles", None)],
        )
        .await;
    }
    for i in 0..20 {
        let t = rig.catalog_title(300 + i, 5000 + i as i32).await;
        tagged(&rig.app, t, "batch", &[("school", None)]).await;
        // только половина «школьных» размечена словарём v3
        if i % 2 == 0 {
            tagged_in(&rig.app, t, "v3", "batch", &[("magic_academy", None)]).await;
        }
    }
    let v2 = rig.get(PATH).await;
    assert_eq!(v2.status, StatusCode::OK, "{:?}", v2.body);
    assert_eq!(v2.body["vocab_version"], "v2");
    let v3 = rig.get(&format!("{PATH}?vocab=v3&only_tagged_in=v3")).await;
    assert_eq!(v3.status, StatusCode::OK, "{:?}", v3.body);
    assert_eq!(v3.body["vocab_version"], "v3");
    assert_eq!(v3.body["only_tagged_in"], "v3");
    assert_eq!(v3.body["folds"], 9, "{:?}", v3.body);
    // кандидатов в v3 меньше (только размеченные v3), чем в v2
    assert!(
        v3.body["candidates"].as_i64().unwrap() < v2.body["candidates"].as_i64().unwrap(),
        "{} {}",
        v3.body["candidates"],
        v2.body["candidates"]
    );
    let model = |body: &serde_json::Value, key: &str| {
        body["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["key"] == key)
            .cloned()
            .unwrap()
    };
    // чистое сходство по тегам v3 находит убранную франшизу (в «полном» порядке её топит нулевая популярность тайтлов истории в этом наборе)
    assert!(model(&v3.body, "interest")["percentile"].as_f64().unwrap() > 0.7);
    assert!(model(&v3.body, "full_no_families")["percentile"].is_number());

    let bad = rig.get(&format!("{PATH}?vocab=v9")).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
}

/// «С этим смотрят» (пилот): списки похожих Shikimori грузятся для тайтлов дневника, чужие каталогу id отбрасываются, место в списке сохраняется,
/// повторный запуск свежие списки не перезапрашивает; оценка видит списки и находит «школьную» франшизу истории, которую теги не отличают от других.
#[sqlx::test]
async fn co_watch_lists_are_loaded_for_the_diary_and_used_by_the_evaluation(pool: PgPool) {
    let _serial = CO_WATCH.lock().await;
    let shiki = common::shiki::MockShiki::start().await;
    let rig = rig(
        pool,
        &[
            ("SHIKIMORI_BASE_URL", shiki.url.as_str()),
            ("SHIKIMORI_RPS", "5"),
            ("SHIKIMORI_RPM_WORKER", "90"),
        ],
    )
    .await;
    let co = "/v1/admin/recommendations/co-watch";
    for i in 0..9 {
        tagged_diary_title(&rig, 100 + i, 9, &["game_world", "tournament_battles"]).await;
        // «игровые» франшизы истории называют похожей школьную 400 (и тайтл, которого нет в каталоге)
        shiki.set_similar(100 + i, &[999_999, 400]);
    }
    let school = tagged_diary_title(&rig, 400, 9, &["school", "romance_main"]).await;
    for i in 0..20 {
        let t = rig.catalog_title(300 + i, 5000 + i as i32).await;
        tagged(
            &rig.app,
            t,
            "batch",
            &[("school", None), ("romance_main", None)],
        )
        .await;
    }
    let before = rig.get(co).await;
    assert_eq!(before.status, StatusCode::OK, "{:?}", before.body);
    assert_eq!(
        (
            before.body["titles"].clone(),
            before.body["fetched"].clone()
        ),
        (serde_json::json!(10), serde_json::json!(0))
    );
    let started = rig.post(co, serde_json::json!({})).await;
    assert_eq!(started.status, StatusCode::ACCEPTED, "{:?}", started.body);
    let mut status = serde_json::Value::Null;
    for _ in 0..100 {
        status = rig.get(co).await.body;
        if status["running"] == false && status["fetched"] == 10 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(
        (
            status["fetched"].clone(),
            status["with_list"].clone(),
            status["links"].clone()
        ),
        (
            serde_json::json!(10),
            serde_json::json!(9),
            serde_json::json!(9)
        ),
        "{status}"
    );
    assert_eq!(
        (
            status["queued"].clone(),
            status["processed"].clone(),
            status["failed"].clone()
        ),
        (
            serde_json::json!(10),
            serde_json::json!(10),
            serde_json::json!(0)
        ),
        "ход загрузки виден в состоянии: {status}"
    );
    let rank: i16 =
        sqlx::query_scalar("select rank from catalog.title_similar where similar_id = $1 limit 1")
            .bind(school)
            .fetch_one(&rig.app.pool)
            .await
            .unwrap();
    assert_eq!(
        rank, 1,
        "место в списке Shikimori с учётом тайтла, которого нет в каталоге"
    );
    // свежие списки не перезапрашиваются
    let requests = shiki.count("/api/animes/");
    let again = rig.post(co, serde_json::json!({})).await;
    assert_eq!(again.status, StatusCode::ACCEPTED, "{:?}", again.body);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(shiki.count("/api/animes/"), requests);

    let e = rig.get(PATH).await;
    assert_eq!(e.status, StatusCode::OK, "{:?}", e.body);
    assert_eq!(e.body["co_watch_titles"], 9, "{:?}", e.body);
    let model = |k: &str| {
        e.body["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["key"] == k)
            .unwrap_or_else(|| panic!("нет варианта {k}"))
            .clone()
    };
    assert!(
        model("full_co100")["hit10"].as_f64() > model("full")["hit10"].as_f64(),
        "{} / {}",
        model("full_co100"),
        model("full")
    );
}

/// Источник отказывает (403): загрузка останавливается после пяти тайтлов подряд с ошибкой, а не перебирает весь дневник; состояние говорит, почему.
#[sqlx::test]
async fn co_watch_loading_stops_when_the_source_keeps_refusing(pool: PgPool) {
    let _serial = CO_WATCH.lock().await;
    let shiki = common::shiki::MockShiki::start().await;
    let rig = rig(
        pool,
        &[
            ("SHIKIMORI_BASE_URL", shiki.url.as_str()),
            ("SHIKIMORI_RPS", "5"),
            ("SHIKIMORI_RPM_WORKER", "90"),
            ("PROVIDER_RETRIES", "0"),
        ],
    )
    .await;
    for i in 0..9 {
        tagged_diary_title(&rig, 100 + i, 9, &["game_world"]).await;
    }
    shiki.fail_next(1000, 403, None);
    let co = "/v1/admin/recommendations/co-watch";
    let started = rig.post(co, serde_json::json!({})).await;
    assert_eq!(started.status, StatusCode::ACCEPTED, "{:?}", started.body);
    let mut status = serde_json::Value::Null;
    for _ in 0..600 {
        status = rig.get(co).await.body;
        if status["running"] == false {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(
        (
            status["stopped"].clone(),
            status["processed"].clone(),
            status["failed"].clone(),
            status["fetched"].clone()
        ),
        (
            serde_json::json!(true),
            serde_json::json!(5),
            serde_json::json!(5),
            serde_json::json!(0)
        ),
        "{status}"
    );
}

/// Воркер грузит списки «с этим смотрят» для тайтлов всех дневников (не только владельца), по `limit` за прогон, и свежие не перезапрашивает;
/// без Shikimori прогон ничего не делает.
#[sqlx::test]
async fn the_worker_loads_co_watch_lists_for_every_diary(pool: PgPool) {
    use anime_api::services::recommend::co_watch_sync;
    let shiki = common::shiki::MockShiki::start().await;
    let rig = rig(
        pool,
        &[
            ("SHIKIMORI_BASE_URL", shiki.url.as_str()),
            ("SHIKIMORI_RPS", "5"),
            ("SHIKIMORI_RPM_WORKER", "90"),
        ],
    )
    .await;
    let mine = tagged_diary_title(&rig, 100, 9, &["game_world"]).await;
    let theirs = rig.catalog_title(200, 5000).await;
    let r = rig
        .app
        .post(
            "/v1/me/diary/entries",
            TOK_DIARY,
            9101,
            serde_json::json!({"title_id": theirs, "status": "completed"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let outside = rig.catalog_title(300, 5000).await;
    shiki.set_similar(100, &[300]);
    shiki.set_similar(200, &[100]);

    let first = co_watch_sync::refresh(&rig.app.pool, &rig.app.providers, 1)
        .await
        .unwrap();
    assert_eq!(first, 1, "не больше limit за прогон");
    let rest = co_watch_sync::refresh(&rig.app.pool, &rig.app.providers, 10)
        .await
        .unwrap();
    assert_eq!(rest, 1);
    let fetched: Vec<i64> =
        sqlx::query_scalar("select title_id from catalog.title_similar_state order by title_id")
            .fetch_all(&rig.app.pool)
            .await
            .unwrap();
    let mut want = vec![mine, theirs];
    want.sort_unstable();
    assert_eq!(
        fetched, want,
        "каталог ещё не наполнен: тайтл вне дневников ждёт"
    );
    let links: i64 =
        sqlx::query_scalar("select count(*) from catalog.title_similar where similar_id = any($1)")
            .bind([outside, mine])
            .fetch_one(&rig.app.pool)
            .await
            .unwrap();
    assert_eq!(links, 2);
    // свежие списки не перезапрашиваются
    let requests = shiki.count("/api/animes/");
    assert_eq!(
        co_watch_sync::refresh(&rig.app.pool, &rig.app.providers, 10)
            .await
            .unwrap(),
        0
    );
    assert_eq!(shiki.count("/api/animes/"), requests);

    // каталог наполнен: очередь доходит до остальных тайтлов, самые известные первыми
    let lesser = rig.catalog_title(400, 10).await;
    shiki.set_similar(300, &[100]);
    sqlx::query("insert into catalog.sync_state (key, value) values ('popular_page:filled', '{}')")
        .execute(&rig.app.pool)
        .await
        .unwrap();
    for title in [outside, lesser] {
        let loaded = co_watch_sync::refresh(&rig.app.pool, &rig.app.providers, 1)
            .await
            .unwrap();
        assert_eq!(loaded, 1);
        let last: i64 = sqlx::query_scalar(
            "select title_id from catalog.title_similar_state order by fetched_at desc limit 1",
        )
        .fetch_one(&rig.app.pool)
        .await
        .unwrap();
        assert_eq!(last, title);
    }
    let of_outside: Vec<i64> =
        sqlx::query_scalar("select similar_id from catalog.title_similar where title_id = $1")
            .bind(outside)
            .fetch_all(&rig.app.pool)
            .await
            .unwrap();
    assert_eq!(of_outside, [mine], "у тайтла вне дневников есть похожие");
}
