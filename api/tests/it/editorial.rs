use anime_api::services::llm::{Llm, LlmConfig};
use anime_publisher::services::editorial::*;
use chrono::{Datelike, Duration, Utc};
use sqlx::PgPool;

pub const CHANNEL: i64 = -123;
pub const CHANNELS: Channels = Channels {
    anime: Some(CHANNEL),
    manga: None,
};
pub fn client() -> Llm {
    Llm::new(LlmConfig::from_vars(&|_| None).unwrap())
}
pub fn req(action: &str, id: i64, revision: i32, message_id: i32) -> EditorialRequest {
    EditorialRequest {
        action: action.into(),
        channel: CHANNEL,
        id,
        revision,
        message_id,
        actor: 21,
        note: String::new(),
        refused: false,
        poll_id: None,
    }
}
pub async fn send(db: &PgPool, r: EditorialRequest) -> bool {
    exchange(db, r).await.unwrap().accepted
}
pub async fn poll(db: &PgPool) -> Option<EditorialTask> {
    exchange(db, req("poll", 0, 0, 0)).await.unwrap().task
}
pub async fn seed(db: &PgPool, key: i64, episodes: i32) -> i64 {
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
pub async fn create(db: &PgPool, test: bool) {
    generate(
        db,
        EditorialRubric::Binge,
        "admin",
        EditorialGenerate {
            test,
            day: None,
            now: false,
        },
        Some(CHANNEL),
    )
    .await
    .unwrap();
    assert!(
        prepare_one(db, &client(), crate::common::COVER, None, None)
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
                day: None,
                now: false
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
        prepare_one(&db, &client(), crate::common::COVER, None, None)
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
    let run = |time| refresh(&db, CHANNELS, time);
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
            reader: None,
            prompt: String::new(),
            weekdays: vec![7, today.weekday().number_from_monday() as i16, 7],
            publish_minute: 960,
        },
    )
    .await
    .unwrap();
    run(now).await.unwrap();
    run(now).await.unwrap();
    assert!(
        prepare_one(&db, &client(), crate::common::COVER, None, None)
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
            assert_eq!(r.body["settings"]["publish_minute"], 960);
            assert_eq!(r.body["collect_minute"], 780);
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
    // реакции проверяет `channel_reactions.rs`
    sqlx::query("update hub.digest_settings set reactions='never'")
        .execute(&db)
        .await
        .unwrap();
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
            reader: None,
            prompt: "Теплее".into(),
            weekdays: vec![6],
            publish_minute: 960,
        },
    )
    .await
    .unwrap();
    let mut r = req("rewrite", id, 1, 7);
    r.note = "Про чай".into();
    assert!(send(&db, r).await);
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert_eq!((t.state, t.revision), (EditorialState::Reviewing, 2));
    assert!(
        t.markdown.contains("Title 1012") && t.markdown.contains("чай уже готов"),
        "{}",
        t.markdown
    );
    let requests = mock.seen();
    // реплика; у этого тайтла нет описания в каталоге, поэтому пересказывать нечего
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
        !prepare_one(&db, &client(), crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    sqlx::query("update hub.editorial_versions set state='approved'")
        .execute(&db)
        .await
        .unwrap();
    let day = (Utc::now() + Duration::hours(3)).date_naive();
    refresh(&db, CHANNELS, day.and_hms_opt(14, 0, 0).unwrap().and_utc())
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
                now: false,
            },
            None,
        )
        .await
        .unwrap();
    }
    sqlx::query("update hub.editorial_posts set facts='[]' where id=(select min(id) from hub.editorial_posts)").execute(&db).await.unwrap();
    for _ in 0..2 {
        assert!(
            prepare_one(&db, &client(), crate::common::COVER, None, None)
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
                now: false,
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
    assert!(!task.markdown.contains("Русская озвучка есть"));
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

async fn live(db: &PgPool) -> Result<(), String> {
    let body = EditorialGenerate {
        test: false,
        day: None,
        now: false,
    };
    generate(db, EditorialRubric::Binge, "admin", body, Some(CHANNEL))
        .await
        .map_err(|e| e.code().to_owned())
}
pub async fn prepare(db: &PgPool) {
    assert!(
        prepare_one(
            db,
            &client(),
            crate::common::COVER,
            Some("https://site.example"),
            None
        )
        .await
        .unwrap()
    );
}
async fn last(db: &PgPool) -> EditorialPost {
    status(db, &client(), EditorialRubric::Binge)
        .await
        .unwrap()
        .posts
        .remove(0)
}
/// Причины сообщений в тему модерации по порядку.
pub async fn notices(db: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "select payload->'data'->>'reason' from hub.outbox where topic='editorial.notice' order by created_at,id",
    )
    .fetch_all(db)
    .await
    .unwrap()
}
/// Подошёл срок новой попытки.
async fn retry_now(db: &PgPool) {
    sqlx::query("update hub.editorial_versions set retry_at=now() where retry_at is not null")
        .execute(db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn an_expired_edition_returns_its_titles_and_a_rejected_one_does_not(db: PgPool) {
    seed(&db, 3001, 3).await;
    for reject in [false, true] {
        assert_eq!(live(&db).await, Ok(()));
        prepare(&db).await;
        let t = poll(&db).await.unwrap();
        assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
        if reject {
            assert!(send(&db, req("reject", t.id, 1, 7)).await);
        }
        sqlx::query("update hub.editorial_posts set day=day-1 where id=$1")
            .bind(t.id)
            .execute(&db)
            .await
            .unwrap();
        refresh(&db, CHANNELS, Utc::now()).await.unwrap();
    }
    assert_eq!(notices(&db).await, ["expired"]);
    assert_eq!(live(&db).await, Err("conflict".into()));
}

#[sqlx::test]
async fn an_undelivered_preview_is_retried_and_then_frees_the_day(db: PgPool) {
    seed(&db, 3011, 3).await;
    live(&db).await.unwrap();
    prepare(&db).await;
    let id = poll(&db).await.unwrap().id;
    for attempt in 1..=5 {
        let mut r = req("reviewing", id, 1, 0);
        r.refused = attempt % 2 == 0;
        assert!(send(&db, r).await);
        // до срока повтора задание не выдаётся
        assert!(poll(&db).await.is_none());
        retry_now(&db).await;
        assert_eq!(poll(&db).await.is_some(), attempt < 5, "{attempt}");
    }
    let post = last(&db).await;
    assert_eq!(post.state, EditorialState::Failed);
    assert_eq!(post.reason.as_deref(), Some("delivery"));
    assert_eq!(notices(&db).await, ["delivery"]);
    assert_eq!(live(&db).await, Ok(()));
}

#[sqlx::test]
async fn a_publication_is_repeated_only_after_an_explicit_refusal(db: PgPool) {
    seed(&db, 3021, 3).await;
    live(&db).await.unwrap();
    prepare(&db).await;
    let id = poll(&db).await.unwrap().id;
    assert!(send(&db, req("reviewing", id, 1, 7)).await);
    assert!(send(&db, req("publish", id, 1, 7)).await);
    assert_eq!(poll(&db).await.unwrap().state, EditorialState::Publishing);
    let mut refusal = req("publishing", id, 1, 0);
    refusal.refused = true;
    assert!(send(&db, refusal).await);
    retry_now(&db).await;
    let task = poll(&db).await.unwrap();
    assert_eq!(task.state, EditorialState::Publishing);
    assert!(!task.cover_base64.is_empty());
    // ответа нет дольше пяти минут: сообщение могло выйти
    refresh(&db, CHANNELS, Utc::now() + Duration::minutes(6))
        .await
        .unwrap();
    assert_eq!(last(&db).await.state, EditorialState::Uncertain);
    assert_eq!(notices(&db).await, ["unconfirmed"]);
    assert!(poll(&db).await.is_none());
    assert_eq!(live(&db).await, Err("editorial_already_exists".into()));
}

#[sqlx::test]
async fn popular_titles_come_first_and_one_lost_title_does_not_cancel_the_edition(db: PgPool) {
    let mut ids = vec![];
    for key in 3031..3037 {
        ids.push(seed(&db, key, 3).await);
    }
    // самый отслеживаемый сезон закончился раньше остальных
    sqlx::query("update catalog.titles set members=case when id=$1 then 9000 when id=$2 then 0 else 10 end where id=any($3)")
        .bind(ids[0]).bind(ids[1]).bind(&ids).execute(&db).await.unwrap();
    sqlx::query("update catalog.schedule_events set at=at-interval '9 days' where title_id=$1")
        .bind(ids[0])
        .execute(&db)
        .await
        .unwrap();
    live(&db).await.unwrap();
    prepare(&db).await;
    let t = poll(&db).await.unwrap();
    let at = |s: &str| t.markdown.find(s);
    assert!(at("Title 3031").unwrap() < at("Title 3033").unwrap());
    assert_eq!(at("Title 3032"), None);
    assert!(
        t.markdown.contains(&format!(
            "<a href=\"https://site.example/anime/{}-title-3031?from=channel-binge\">",
            ids[0]
        )),
        "{}",
        t.markdown
    );
    assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
    assert!(send(&db, req("publish", t.id, 1, 7)).await);
    sqlx::query("update catalog.titles set is_hidden=true where id=$1")
        .bind(ids[2])
        .execute(&db)
        .await
        .unwrap();
    // тем временем у хаба включили миниапп: новые ссылки ведут в него
    sqlx::query("update hub.bots set username='hub_bot',mini_app=true where code='hub'")
        .execute(&db)
        .await
        .unwrap();
    // одобренный состав изменился: в канал ничего не уходит, новая версия снова идёт на одобрение
    assert!(poll(&db).await.is_none());
    prepare(&db).await;
    let next = poll(&db).await.unwrap();
    assert!(
        next.markdown.contains(&format!(
            "<a href=\"https://t.me/hub_bot?startapp=anime-{}_channel-binge\">",
            ids[0]
        )),
        "{}",
        next.markdown
    );
    assert_eq!((next.id, next.revision), (t.id, 2));
    assert_eq!(next.state, EditorialState::Reviewing);
    assert!(!next.markdown.contains("Title 3033") && next.markdown.contains("Title 3031"));
    assert_eq!(notices(&db).await, ["shrunk"]);
}

#[sqlx::test]
async fn automatic_editions_come_only_on_chosen_days_and_give_up_after_three_tries(db: PgPool) {
    seed(&db, 3041, 3).await;
    let today = (Utc::now() + Duration::hours(3)).date_naive();
    let iso = today.weekday().number_from_monday() as i16;
    let at = |minutes| today.and_hms_opt(10, 0, 0).unwrap().and_utc() + Duration::minutes(minutes);
    let settings = |weekdays| EditorialSettings {
        mode: EditorialMode::Moderated,
        author: None,
        model: None,
        reader: None,
        prompt: String::new(),
        weekdays,
        publish_minute: 960,
    };
    let llm = client();
    let set = |weekdays| {
        save(
            &db,
            &llm,
            EditorialRubric::Binge,
            "admin",
            settings(weekdays),
        )
    };
    for bad in [vec![0], vec![8]] {
        assert_eq!(set(bad).await.unwrap_err().code(), "invalid_payload");
    }
    set(vec![iso % 7 + 1]).await.unwrap();
    refresh(&db, CHANNELS, at(0)).await.unwrap();
    assert!(
        !prepare_one(&db, &client(), "missing-cover", None, None)
            .await
            .unwrap()
    );
    set(vec![iso]).await.unwrap();
    for attempt in 0..5 {
        refresh(&db, CHANNELS, at(attempt * 16)).await.unwrap();
        // обложка не собирается: выпуск закрывается, следующая проверка пробует снова
        assert_eq!(
            prepare_one(&db, &client(), "missing-cover", None, None)
                .await
                .unwrap(),
            attempt < 3
        );
    }
    assert_eq!(notices(&db).await, ["preparation"; 3]);
}
