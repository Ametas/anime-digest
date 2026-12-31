//! Слайды канала: кадры выбирают две модели, пост уходит в чат модерации каруселью, «Другие кадры» меняют только картинки.
//! Источник кадров и модели — сервер-заглушка. Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.
use super::editorial::{CHANNEL, poll, req, send};
use super::editorial_rubrics::shelf;
use crate::common::COVER;
use crate::common::mock::{Mock, Reply};
use anime_api::services::llm::{Llm, LlmConfig};
use anime_api::services::providers::Registry;
use anime_publisher::services::editorial::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const MAIN: &str = "deepseek:test";
const SECOND: &str = "claude-test";

struct Stand {
    db: PgPool,
    mock: Mock,
    llm: Llm,
    sources: Registry,
}

fn openai(text: &str) -> Reply {
    let message = json!({"choices": [{"message": {"content": text}, "finish_reason": "stop"}]});
    Reply::json(&message.to_string())
}

fn anthropic(text: &str) -> Reply {
    Reply::json(
        &json!({"content": [{"type": "text", "text": text}], "stop_reason": "end_turn"})
            .to_string(),
    )
}

/// Четыре тайтла темы, у каждого двадцать кадров; главная модель и вторая подключены и выбраны.
async fn stand(db: PgPool) -> Stand {
    let mock = Mock::start().await;
    // слабые тайтлы нужны только для сравнения популярности: в отбор не проходят по оценке
    shelf(&db, "drama", 100..108, 6.0, 1).await;
    let titles = shelf(&db, "drama", 300..304, 8.0, 9000).await;
    sqlx::query(
        "insert into catalog.title_external_ids(title_id,provider,external_id)
         select id,'shikimori',shikimori_id::text from catalog.titles where id=any($1) on conflict do nothing",
    )
    .bind(&titles)
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("update catalog.titles set poster_url=$1")
        .bind(format!("{}/system/poster.jpg", mock.url))
        .execute(&db)
        .await
        .unwrap();
    let list: Vec<Value> = (300..304)
        .map(|title| {
            let shots: Vec<Value> = (0..20)
                .map(|i| json!({"id": format!("{title}{i:02}"), "originalUrl": format!("{}/system/{title}{i:02}.jpg", mock.url)}))
                .collect();
            json!({"id": title.to_string(), "screenshots": shots})
        })
        .collect();
    let list = json!({"data": {"animes": list}}).to_string();
    mock.on("/api/graphql", vec![Reply::json(&list)]);
    let mut jpeg = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(320, 180)
        .write_to(&mut jpeg, image::ImageFormat::Jpeg)
        .unwrap();
    mock.on("/system/", vec![Reply::jpeg(jpeg.into_inner())]);
    let vars = [
        ("DEEPSEEK_API_KEY", "test".to_owned()),
        ("DEEPSEEK_MODEL", "test".to_owned()),
        ("DEEPSEEK_BASE_URL", format!("{}/v1", mock.url)),
        ("ANTHROPIC_API_KEY", "test".to_owned()),
        ("ANTHROPIC_BASE_URL", mock.url.clone()),
        ("ARENA_ANTHROPIC_MODELS", SECOND.to_owned()),
    ];
    let get = |k: &str| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
    sqlx::query("insert into arena.frame_pickers(main,second) values($1,$2)")
        .bind(MAIN)
        .bind(SECOND)
        .execute(&db)
        .await
        .unwrap();
    let prefix = format!("slides-{}:", uuid::Uuid::new_v4());
    Stand {
        sources: super::providers::registry(&mock, "shikimori", &[], &prefix).await,
        llm: Llm::new(LlmConfig::from_vars(&get).unwrap()),
        db,
        mock,
    }
}

impl Stand {
    async fn order(&self, test: bool) {
        self.order_of(EditorialRubric::Weekend, test).await;
    }

    async fn order_of(&self, rubric: EditorialRubric, test: bool) {
        let body = EditorialGenerate {
            test,
            // с датой отбор как у боевого выпуска; без неё тест берёт и случайные примеры
            day: test.then(|| (chrono::Utc::now() + chrono::Duration::hours(3)).date_naive()),
            now: false,
        };
        generate(&self.db, rubric, "admin", body, Some(CHANNEL))
            .await
            .unwrap();
    }

    async fn prepare(&self) -> EditorialTask {
        let made = prepare_one(&self.db, &self.llm, COVER, None, Some(&self.sources)).await;
        assert!(made.unwrap());
        poll(&self.db).await.unwrap()
    }

    async fn shown(&self) -> Vec<String> {
        let sqlx::types::Json(all): sqlx::types::Json<
            std::collections::HashMap<String, Vec<String>>,
        > = sqlx::query_scalar("select shown_frames from hub.editorial_posts")
            .fetch_one(&self.db)
            .await
            .unwrap();
        all.into_values().flatten().collect()
    }
}

#[sqlx::test]
async fn a_weekend_trial_is_a_carousel_and_other_frames_keep_the_text(db: PgPool) {
    let s = stand(db).await;
    s.mock
        .on(
            "/v1/chat/completions",
            vec![openai(r#"{"best": [1, 2, 3]}"#)],
        )
        .on(
            "/v1/messages",
            vec![anthropic(r#"{"best": [4], "unfit": []}"#)],
        );
    s.order(true).await;
    let post = s.prepare().await;
    assert_eq!(post.slides_base64.len(), 4);
    assert_eq!(post.actions, ["rewrite", "reselect", "reframe"]);
    assert!(
        post.markdown
            .starts_with("<tg-slideshow>\n\n![](tg://photo?id=cover)\n![](tg://photo?id=slide1)\n"),
        "{}",
        post.markdown
    );
    assert!(
        post.markdown
            .contains("![](tg://photo?id=slide4)\n\n</tg-slideshow>\n\n**Что посмотреть")
    );
    let evidence = post.evidence.clone().unwrap();
    assert!(
        evidence.contains("🎞 Слайды: ") && !evidence.contains("постер"),
        "{evidence}"
    );
    let first = s.shown().await;
    assert_eq!(first.len(), 4);

    // сообщение ушло: слайды больше не нужны, обложка остаётся для «Других кадров»
    assert!(send(&s.db, req("testing", post.id, 1, 7)).await);
    // чужое сообщение и другие решения у теста не проходят
    assert!(!send(&s.db, req("reframe", post.id, 1, 8)).await);
    assert!(!send(&s.db, req("publish", post.id, 1, 7)).await);
    let asked = s.mock.count("/v1/chat/completions");
    assert!(send(&s.db, req("reframe", post.id, 1, 7)).await);
    let again = s.prepare().await;
    assert_eq!((again.id, again.revision), (post.id, 2));
    assert_eq!(again.markdown, post.markdown);
    assert_eq!(again.cover_base64, post.cover_base64);
    assert_eq!(again.slides_base64.len(), 4);
    // спрашивали только про кадры, текст не переписывали; показанные кадры не повторились
    assert_eq!(s.mock.count("/v1/chat/completions"), asked + 4);
    let all = s.shown().await;
    assert_eq!(
        all.iter().collect::<std::collections::HashSet<_>>().len(),
        8,
        "{all:?}"
    );
    assert!(first.iter().all(|id| all.contains(id)));
}

#[sqlx::test]
async fn silent_models_leave_posters(db: PgPool) {
    let s = stand(db).await;
    s.mock
        .on("/v1/chat/completions", vec![Reply::status(400)])
        .on("/v1/messages", vec![Reply::status(400)]);
    s.order(true).await;
    let post = s.prepare().await;
    assert_eq!(post.slides_base64.len(), 4);
    let evidence = post.evidence.unwrap();
    assert!(evidence.contains("4 — постер вместо кадра"), "{evidence}");
    assert!(s.shown().await.is_empty());
}

/// Выпуск идёт с каруселью до самого канала, и с одобрением, и сам: превью есть в обоих случаях. Смена кадров снимает одобрение. «Сразу в канал» —
/// без превью, поэтому без слайдов.
#[sqlx::test]
async fn editions_with_a_preview_carry_slides_to_the_channel(db: PgPool) {
    let s = stand(db).await;
    let answer = r#"{"best": [1, 2, 3]}"#;
    s.mock
        .on("/v1/chat/completions", vec![openai(answer)])
        .on("/v1/messages", vec![anthropic(answer)]);
    s.order(false).await;
    let preview = s.prepare().await;
    assert_eq!(preview.slides_base64.len(), 4);
    assert_eq!(preview.actions, ["rewrite", "reselect", "reframe"]);
    let id = preview.id;
    assert!(send(&s.db, req("reviewing", id, 1, 7)).await);
    assert!(send(&s.db, req("approve", id, 1, 7)).await);
    // другие кадры: новая версия снова ждёт решения
    assert!(send(&s.db, req("reframe", id, 1, 7)).await);
    assert!(
        !send(&s.db, req("publish", id, 1, 7)).await,
        "прежняя версия закрыта"
    );
    let again = s.prepare().await;
    assert_eq!((again.revision, again.markdown), (2, preview.markdown));
    assert!(send(&s.db, req("reviewing", id, 2, 8)).await);
    assert!(send(&s.db, req("publish", id, 2, 8)).await);
    let live = poll(&s.db).await.unwrap();
    assert_eq!(live.slides_base64, again.slides_base64);
    assert!(live.markdown.starts_with("<tg-slideshow>") && live.evidence.is_none());
    assert!(send(&s.db, req("publishing", id, 2, 9)).await);
    let kept: i64 = sqlx::query_scalar(
        "select count(*) from hub.editorial_versions where cover is not null or cardinality(slides)>0",
    )
    .fetch_one(&s.db)
    .await
    .unwrap();
    assert_eq!(kept, 0, "после отправки картинки не храним");
    assert!(!send(&s.db, req("reframe", id, 2, 8)).await);

    // выходит сам: слайды те же, но после смены кадров выпуск ждёт человека
    let again = async |flag: &str| {
        sqlx::query("truncate hub.editorial_posts cascade")
            .execute(&s.db)
            .await
            .unwrap();
        s.order(false).await;
        let mark = format!("update hub.editorial_posts set {flag}=true");
        sqlx::query(sqlx::AssertSqlSafe(mark))
            .execute(&s.db)
            .await
            .unwrap();
        s.prepare().await
    };
    let auto = again("auto").await;
    assert!(auto.auto);
    assert_eq!(auto.slides_base64.len(), 4);
    assert!(send(&s.db, req("reviewing", auto.id, 1, 10)).await);
    assert!(send(&s.db, req("reframe", auto.id, 1, 10)).await);
    let changed = s.prepare().await;
    assert!(!changed.auto);
    assert_eq!(changed.slides_base64.len(), 4);

    let forced = again("forced").await;
    assert!(forced.slides_base64.is_empty());
    assert!(!forced.actions.contains(&"reframe".to_owned()));
    assert!(
        forced
            .markdown
            .starts_with("![](tg://photo?id=cover)\n\n**")
    );
}

/// «В фокусе недели»: слайд на каждое событие. Премьеру перенесли — пост пересобирается вместе с каруселью.
#[sqlx::test]
async fn the_weekly_focus_rebuilds_its_slides_with_the_list(db: PgPool) {
    let s = stand(db).await;
    let answer = r#"{"best": [1, 2, 3]}"#;
    s.mock
        .on("/v1/chat/completions", vec![openai(answer)])
        .on("/v1/messages", vec![anthropic(answer)]);
    sqlx::query(
        "insert into catalog.schedule_events(title_id,provider,kind,episode,at)
         select id,'shikimori','air_jp',case shikimori_id when 300 then 1 else 12 end,
             now()+(shikimori_id-298)*interval '1 day'
         from catalog.titles where shikimori_id in (300,301)",
    )
    .execute(&s.db)
    .await
    .unwrap();
    s.order_of(EditorialRubric::Focus, false).await;
    let post = s.prepare().await;
    assert_eq!(post.slides_base64.len(), 2);
    assert_eq!(post.actions, ["rewrite", "reframe"]);
    assert!(post.markdown.starts_with("<tg-slideshow>"));
    assert!(send(&s.db, req("reviewing", post.id, 1, 7)).await);
    assert!(send(&s.db, req("publish", post.id, 1, 7)).await);
    sqlx::query("update catalog.schedule_events set at=at+interval '1 day' where episode=1")
        .execute(&s.db)
        .await
        .unwrap();
    assert!(poll(&s.db).await.is_none(), "список изменился");
    let next = s.prepare().await;
    assert_eq!((next.revision, next.slides_base64.len()), (2, 1));
    assert_eq!(next.state, EditorialState::Reviewing);
}
