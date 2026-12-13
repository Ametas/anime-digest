//! Офлайн-оценка подбора в админке: нужна админская сессия, считается по дневнику вошедшего администратора. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

mod common;

use axum::http::StatusCode;
use common::{
    TOK_DIARY,
    admin_rig::{Rig, rig},
    tags::{tagged, tagged_in},
};
use sqlx::PgPool;

const PATH: &str = "/v1/admin/recommendations/evaluation";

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
