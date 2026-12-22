use anime_api::services::{
    editorial::*,
    llm::{Llm, LlmConfig},
};
use chrono::{Duration, Utc};
use sqlx::PgPool;

const CHANNEL: i64 = -123;
fn client() -> Llm {
    Llm::new(LlmConfig::from_vars(&|_| None).unwrap())
}
fn req(action: &str, id: i64, revision: i32, message_id: i32) -> EditorialRequest {
    EditorialRequest {
        action: action.into(),
        channel: CHANNEL,
        id,
        revision,
        message_id,
        actor: 21,
        note: String::new(),
    }
}
async fn send(db: &PgPool, r: EditorialRequest) -> bool {
    exchange(db, r).await.unwrap().accepted
}
async fn poll(db: &PgPool) -> Option<EditorialTask> {
    exchange(db, req("poll", 0, 0, 0)).await.unwrap().task
}
async fn seed(db: &PgPool, key: i64, episodes: i32) -> i64 {
    let id = sqlx::query_scalar(
        "insert into catalog.titles
        (name_orig,release_status,episodes_total,duration_min,shikimori_id,synced_at)
        values($1,'released',3,24,$2,now()) returning id",
    )
    .bind(format!("Title {key}"))
    .bind(key)
    .fetch_one(db)
    .await
    .unwrap();
    sqlx::query(
        "insert into catalog.schedule_events(title_id,provider,kind,episode,at)
        select $1,'anilibria','dub_ru',i,now() from generate_series(1,$2) i",
    )
    .bind(id)
    .bind(episodes)
    .execute(db)
    .await
    .unwrap();
    id
}
async fn create(db: &PgPool, test: bool) {
    generate(
        db,
        EditorialRubric::Binge,
        "admin",
        EditorialGenerate { test, day: None },
        Some(CHANNEL),
    )
    .await
    .unwrap();
    assert!(
        prepare_one(db, &client(), crate::common::COVER)
            .await
            .unwrap()
    );
}

#[sqlx::test]
async fn editorial_only_complete_visible_seasons_and_private_tests(db: PgPool) {
    seed(&db, 1001, 3).await;
    seed(&db, 1002, 3).await;
    let partial = seed(&db, 1003, 3).await;
    sqlx::query("update catalog.schedule_events set episode=1.5 where title_id=$1 and episode=2")
        .bind(partial)
        .execute(&db)
        .await
        .unwrap();
    let hidden = seed(&db, 1004, 3).await;
    sqlx::query("update catalog.titles set is_hidden=true where id=$1")
        .bind(hidden)
        .execute(&db)
        .await
        .unwrap();
    create(&db, true).await;
    let task = poll(&db).await.unwrap();
    assert_eq!(task.state, EditorialState::Testing);
    assert_eq!(task.rubric, EditorialRubric::Binge);
    assert_eq!(task.topic, "Залпом");
    assert!(task.markdown.contains("Title 1001") && task.markdown.contains("Title 1002"));
    assert!(!task.markdown.contains("Тестовый пример"));
    assert!(!task.markdown.contains("1003") && !task.markdown.contains("1004"));
    assert!(task.markdown.contains("1 ч 12 мин"));
    assert!(!send(&db, req("reviewing", task.id, 1, 7)).await);
    assert!(send(&db, req("testing", task.id, 1, 7)).await);
    assert!(!send(&db, req("publish", task.id, 1, 7)).await);
    assert!(poll(&db).await.is_none());
    assert_eq!(
        status(&db, &client(), EditorialRubric::Binge)
            .await
            .unwrap()
            .posts[0]
            .state,
        EditorialState::Tested
    );
}

#[sqlx::test]
async fn editorial_single_claim_and_revision_bound_approval(db: PgPool) {
    seed(&db, 1010, 3).await;
    create(&db, false).await;
    assert_eq!(
        generate(
            &db,
            EditorialRubric::Binge,
            "x",
            EditorialGenerate {
                test: false,
                day: None
            },
            Some(CHANNEL)
        )
        .await
        .unwrap_err()
        .code(),
        "editorial_already_exists"
    );
    let (a, b) = tokio::join!(poll(&db), poll(&db));
    assert_ne!(a.is_some(), b.is_some());
    let t = a.or(b).unwrap();
    let id = t.id;
    assert_eq!(t.state, EditorialState::Reviewing);
    assert!(!send(&db, req("publish", id, 1, 7)).await);
    assert!(send(&db, req("reviewing", id, 1, 7)).await);
    assert!(!send(&db, req("publish", id, 1, 8)).await);
    assert!(send(&db, req("approve", id, 1, 7)).await);
    assert!(send(&db, req("author", id, 1, 7)).await);
    assert!(!send(&db, req("approve", id, 1, 7)).await);
    assert!(
        prepare_one(&db, &client(), crate::common::COVER)
            .await
            .unwrap()
    );
    let next = poll(&db).await.unwrap();
    assert_eq!((next.revision, next.state), (2, EditorialState::Reviewing));
    assert!(send(&db, req("reviewing", id, 2, 9)).await);
    assert!(!send(&db, req("publish", id, 1, 7)).await);
    let (a, b) = tokio::join!(
        send(&db, req("publish", id, 2, 9)),
        send(&db, req("publish", id, 2, 9))
    );
    assert_ne!(a, b);
    assert_eq!(poll(&db).await.unwrap().state, EditorialState::Publishing);
    assert!(send(&db, req("publishing", id, 2, 0)).await);
    assert!(!send(&db, req("publishing", id, 2, 88)).await);
    assert!(poll(&db).await.is_none());
    let posts = status(&db, &client(), EditorialRubric::Binge)
        .await
        .unwrap()
        .posts;
    assert_eq!(posts[0].state, EditorialState::Uncertain);
    assert_eq!(posts[1].state, EditorialState::Superseded);
    assert_ne!(posts[0].author, posts[1].author);
}

#[sqlx::test]
async fn editorial_automatic_batch_waits_for_moderation_and_deadline(db: PgPool) {
    seed(&db, 1011, 3).await;
    let today = (Utc::now() + Duration::hours(3)).date_naive();
    let now = today.and_hms_opt(10, 0, 0).unwrap().and_utc();
    let run = |time| refresh(&db, Some(CHANNEL), time);
    run(now).await.unwrap();
    assert!(
        status(&db, &client(), EditorialRubric::Binge)
            .await
            .unwrap()
            .posts
            .is_empty()
    );
    save(
        &db,
        &client(),
        EditorialRubric::Binge,
        "admin",
        EditorialSettings {
            mode: EditorialMode::Moderated,
            author: Some("Рэй".into()),
            model: None,
            prompt: String::new(),
        },
    )
    .await
    .unwrap();
    run(now).await.unwrap();
    run(now).await.unwrap();
    assert!(
        prepare_one(&db, &client(), crate::common::COVER)
            .await
            .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert!(send(&db, req("reviewing", t.id, 1, 12)).await);
    run(now + Duration::hours(3)).await.unwrap();
    assert!(poll(&db).await.is_none());
    assert!(send(&db, req("approve", t.id, 1, 12)).await);
    run(now + Duration::hours(2)).await.unwrap();
    assert!(poll(&db).await.is_none());
    run(now + Duration::hours(3)).await.unwrap();
    assert_eq!(poll(&db).await.unwrap().state, EditorialState::Publishing);
    assert!(send(&db, req("publishing", t.id, 1, 45)).await);
    let posts = status(&db, &client(), EditorialRubric::Binge)
        .await
        .unwrap()
        .posts;
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].message_id, Some(45));
    assert_eq!(posts[0].state, EditorialState::Published);
}

#[sqlx::test]
async fn editorial_endpoints_enforce_roles_and_destination(db: PgPool) {
    use crate::common::{TOK_ADMIN, TOK_DIARY, TestApp};
    use axum::http::{Method, StatusCode};
    use serde_json::json;
    let app = TestApp::with_vars(
        db,
        &[
            ("SERVICE_TOKEN_ANNOUNCER", "ed-bot"),
            ("DIGEST_CHANNEL_ID", "-123"),
            ("MODERATION_CHAT_ID", "-345"),
        ],
    )
    .await;
    for (token, status) in [
        (TOK_DIARY, StatusCode::FORBIDDEN),
        (TOK_ADMIN, StatusCode::OK),
    ] {
        let r = app
            .call(Method::GET, "/v1/admin/editorial", Some(token), None, None)
            .await;
        assert_eq!(r.status, status, "{:?}", r.body);
    }
    for (code, expected) in [
        ("binge", StatusCode::OK),
        ("invalid", StatusCode::BAD_REQUEST),
    ] {
        let r = app
            .call(
                Method::GET,
                &format!("/v1/admin/editorial?rubric={code}"),
                Some(TOK_ADMIN),
                None,
                None,
            )
            .await;
        assert_eq!(r.status, expected);
        if r.status.is_success() {
            assert_eq!(r.body["rubric"], "binge");
            assert_eq!(r.body["publish_hour"], 16);
        }
    }
    for (token, channel, status) in [
        (TOK_DIARY, -123, StatusCode::FORBIDDEN),
        ("ed-bot", -345, StatusCode::FORBIDDEN),
        ("ed-bot", -123, StatusCode::OK),
    ] {
        let r=app.call(Method::POST,"/v1/channel/editorial",Some(token),None,Some(json!({"action":"poll","channel":channel,"id":0,"revision":0,"message_id":0,"actor":0,"note":""}))).await;
        assert_eq!(r.status, status, "{:?}", r.body);
    }
}

#[sqlx::test]
async fn editorial_rewrite_uses_selected_model_and_keeps_facts(db: PgPool) {
    use crate::common::mock::{Mock, Reply};
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![Reply::json(r#"{"choices":[{"message":{"content":"Планы подождут, чай уже готов."},"finish_reason":"stop"}]}"#)]);
    let vars = [
        ("DEEPSEEK_API_KEY", "test"),
        ("DEEPSEEK_MODEL", "test"),
        ("DEEPSEEK_BASE_URL", &format!("{}/v1", mock.url)),
    ];
    let llm = Llm::new(
        LlmConfig::from_vars(&|k| {
            vars.iter()
                .find(|(key, _)| *key == k)
                .map(|(_, v)| v.to_string())
        })
        .unwrap(),
    );
    seed(&db, 1012, 3).await;
    create(&db, false).await;
    let id = poll(&db).await.unwrap().id;
    assert!(send(&db, req("reviewing", id, 1, 7)).await);
    save(
        &db,
        &llm,
        EditorialRubric::Binge,
        "admin",
        EditorialSettings {
            mode: EditorialMode::Manual,
            author: None,
            model: Some("deepseek:test".into()),
            prompt: "Теплее".into(),
        },
    )
    .await
    .unwrap();
    let mut r = req("rewrite", id, 1, 7);
    r.note = "Про чай".into();
    assert!(send(&db, r).await);
    assert!(prepare_one(&db, &llm, crate::common::COVER).await.unwrap());
    let t = poll(&db).await.unwrap();
    assert_eq!((t.state, t.revision), (EditorialState::Reviewing, 2));
    assert!(
        t.markdown.contains("Title 1012") && t.markdown.contains("чай уже готов"),
        "{}",
        t.markdown
    );
    let requests = mock.seen();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].body.contains("Теплее") && requests[0].body.contains("Про чай"));
}

#[sqlx::test]
async fn withdrawn_dub_blocks_previously_approved_publication(db: PgPool) {
    let title = seed(&db, 1009, 3).await;
    create(&db, false).await;
    let task = poll(&db).await.unwrap();
    assert!(send(&db, req("reviewing", task.id, 1, 7)).await);
    assert!(send(&db, req("publish", task.id, 1, 7)).await);
    sqlx::query("delete from catalog.schedule_events where title_id=$1 and episode=2")
        .bind(title)
        .execute(&db)
        .await
        .unwrap();
    assert!(poll(&db).await.is_none());
    assert_eq!(
        status(&db, &client(), EditorialRubric::Binge)
            .await
            .unwrap()
            .posts[0]
            .state,
        EditorialState::Failed
    );
}

#[sqlx::test]
async fn unrelated_rubric_is_not_prepared_or_scheduled(db: PgPool) {
    sqlx::query("insert into hub.editorial_rubrics(code,mode) values ('future','moderated')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("with post as (
        insert into hub.editorial_posts(rubric,day,channel,facts)
        values ('future',(now() at time zone 'Europe/Moscow')::date,$1,'{}') returning id)
        insert into hub.editorial_versions(id,revision,author,prompt) select id,1,'Ая','' from post")
        .bind(CHANNEL).execute(&db).await.unwrap();
    assert!(
        !prepare_one(&db, &client(), crate::common::COVER)
            .await
            .unwrap()
    );
    sqlx::query("update hub.editorial_versions set state='approved'")
        .execute(&db)
        .await
        .unwrap();
    let day = (Utc::now() + Duration::hours(3)).date_naive();
    refresh(
        &db,
        Some(CHANNEL),
        day.and_hms_opt(14, 0, 0).unwrap().and_utc(),
    )
    .await
    .unwrap();
    let state: EditorialState = sqlx::query_scalar("select state from hub.editorial_versions")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(state, EditorialState::Approved);
    assert!(poll(&db).await.is_none());
}

#[sqlx::test]
async fn broken_snapshot_does_not_block_next_job(db: PgPool) {
    seed(&db, 1021, 3).await;
    for _ in 0..2 {
        generate(
            &db,
            EditorialRubric::Binge,
            "admin",
            EditorialGenerate {
                test: true,
                day: None,
            },
            None,
        )
        .await
        .unwrap();
    }
    sqlx::query("update hub.editorial_posts set facts='[]' where id=(select min(id) from hub.editorial_posts)").execute(&db).await.unwrap();
    for _ in 0..2 {
        assert!(
            prepare_one(&db, &client(), crate::common::COVER)
                .await
                .unwrap()
        );
    }
    let task = poll(&db).await.unwrap();
    assert_eq!(task.state, EditorialState::Testing);
    let posts = status(&db, &client(), EditorialRubric::Binge)
        .await
        .unwrap()
        .posts;
    assert_eq!(posts[1].state, EditorialState::Failed);
}

#[sqlx::test]
async fn preview_can_use_a_catalog_example_only_without_a_date(db: PgPool) {
    let title = seed(&db, 2021, 1).await;
    let today = (Utc::now() + Duration::hours(3)).date_naive();
    for test in [true, false] {
        let err = generate(
            &db,
            EditorialRubric::Binge,
            "admin",
            EditorialGenerate {
                test,
                day: Some(today),
            },
            Some(CHANNEL),
        )
        .await
        .unwrap_err();
        assert_eq!(err.code(), "conflict");
    }
    create(&db, true).await;
    let task = poll(&db).await.unwrap();
    assert_eq!(task.state, EditorialState::Testing);
    assert!(task.markdown.contains("Тестовый пример"));
    assert!(task.markdown.contains("Title 2021"));
    assert!(!task.markdown.contains("есть русская озвучка"));
    assert!(!send(&db, req("publish", task.id, 1, 7)).await);
    assert!(send(&db, req("testing", task.id, 1, 7)).await);
    create(&db, true).await;
    sqlx::query("update catalog.titles set is_hidden=true where id=$1")
        .bind(title)
        .execute(&db)
        .await
        .unwrap();
    assert!(poll(&db).await.is_none());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from hub.editorial_items")
            .fetch_one(&db)
            .await
            .unwrap(),
        0
    );
}
