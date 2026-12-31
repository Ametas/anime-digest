//! Рубрики канала манги, которые пишет модель: темы с опросом и итогами, разборы по статьям, новости (`docs/manga/channel.md`).
use super::{
    editorial::{CHANNEL, req},
    editorial_rubrics::{
        FACTS, IDEAS, PITCH, STORY, THOUGHT, article, at, model, reply, research, schedule,
    },
    manga_channel::{BOTH, MANGA, poll, shelf},
};
use crate::common::mock::{Mock, Reply};
use anime_api::jobs::catalog::sync_news;
use anime_publisher::services::editorial::*;
use chrono::{Duration, Utc};
use sqlx::PgPool;

const SITE: Option<&str> = Some("https://site.example");

fn live() -> EditorialGenerate {
    EditorialGenerate {
        test: false,
        day: None,
        now: false,
    }
}

/// Действие от имени канала манги.
async fn act(db: &PgPool, r: EditorialRequest) -> bool {
    let r = EditorialRequest {
        channel: MANGA,
        ..r
    };
    exchange(db, r).await.unwrap().accepted
}

async fn publish(db: &PgPool, id: i64, message: i32, poll_id: Option<i32>) {
    assert!(act(db, req("reviewing", id, 1, 7)).await);
    assert!(act(db, req("publish", id, 1, 7)).await);
    assert_eq!(
        poll(db, MANGA).await.unwrap().state,
        EditorialState::Publishing
    );
    let sent = EditorialRequest {
        poll_id,
        ..req("publishing", id, 1, message)
    };
    assert!(act(db, sent).await);
}

/// Номера манги у источника: по ним находятся статьи и новости.
async fn link(db: &PgPool) {
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,media_type,external_id) select id,'shikimori','manga',shikimori_id::text from catalog.titles where media_type='manga'")
        .execute(db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn a_poll_and_its_recap_stay_in_the_manga_channel(db: PgPool) {
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(IDEAS), reply(THOUGHT), reply(THOUGHT)],
    );
    let llm = model(&db, &mock, "manga_thoughts").await;
    let (thoughts, recap) = (EditorialRubric::MangaThoughts, EditorialRubric::MangaRecap);
    want_topics(&db, thoughts, "admin").await.unwrap();
    replenish(&db, &llm, &research(&mock).await).await.unwrap();
    let asked = mock.seen()[0].body.clone();
    assert!(
        asked.contains("телеграм-канала о манге") && !asked.contains("об аниме"),
        "{asked}"
    );
    let stock = topics(&db, thoughts).await.unwrap();
    assert_eq!(stock.len(), 3);
    assert!(
        topics(&db, EditorialRubric::Thoughts)
            .await
            .unwrap()
            .is_empty(),
        "запас у каналов свой"
    );
    decide_topic(&db, "admin", stock[0].id, true).await.unwrap();

    generate(&db, thoughts, "admin", live(), Some(MANGA))
        .await
        .unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let essay = mock.seen().last().unwrap().body.clone();
    assert!(
        essay.contains("читательской жизни") && !essay.contains("зрительской"),
        "{essay}"
    );
    let t = poll(&db, MANGA).await.unwrap();
    assert_eq!(t.poll.as_ref().unwrap().options, ["Смотрю", "Мотаю"]);
    publish(&db, t.id, 40, Some(41)).await;

    // итоги просят закрыть опрос в своём канале, а канал аниме о нём не знает
    assert!(
        generate(&db, EditorialRubric::Recap, "admin", live(), Some(CHANNEL))
            .await
            .is_err()
    );
    assert!(
        generate(&db, recap, "admin", live(), Some(MANGA))
            .await
            .is_err(),
        "голосов ещё нет"
    );
    let events: Vec<serde_json::Value> =
        sqlx::query_scalar("select payload from hub.outbox where topic='editorial.poll'")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(events.len(), 1);
    assert!(
        events[0]
            .to_string()
            .contains(&format!("\"channel\":{MANGA}")),
        "{}",
        events[0]
    );
    assert!(!save_votes(&db, CHANNEL, t.id, &[7, 3]).await.unwrap());
    assert!(save_votes(&db, MANGA, t.id, &[7, 3]).await.unwrap());
    sqlx::query("update hub.editorial_rubrics set model=(select model from hub.editorial_rubrics where code='manga_thoughts') where code='manga_recap'")
        .execute(&db)
        .await
        .unwrap();
    generate(&db, recap, "admin", live(), Some(MANGA))
        .await
        .unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let r = poll(&db, MANGA).await.unwrap();
    assert!(r.markdown.contains("Смотрю — 70%"), "{}", r.markdown);
    assert!(
        act(&db, req("reviewing", r.id, 1, 8)).await && act(&db, req("publish", r.id, 1, 8)).await
    );
    assert_eq!(poll(&db, MANGA).await.unwrap().reply_to, Some(40));
}

#[sqlx::test]
async fn details_read_the_article_about_the_manga(db: PgPool) {
    let ids = shelf(&db, 500..501, 9000).await;
    shelf(&db, 600..604, 1).await;
    // выходящая манга тоже годится: ждать финала «Берсерка» незачем
    sqlx::query("update catalog.titles set release_status='ongoing' where id=$1")
        .bind(ids[0])
        .execute(&db)
        .await
        .unwrap();
    link(&db).await;
    let mock = Mock::start().await;
    mock.on("POST /api/graphql", vec![Reply::json(r#"{"data":{"mangas":[{"externalLinks":[{"kind":"wikipedia","url":"https://en.wikipedia.org/wiki/Pick_500"}]}]}}"#)]);
    mock.on("GET /w/api.php", vec![article("Pick 500")]);
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(FACTS), reply(PITCH), reply(STORY)],
    );
    let llm = model(&db, &mock, "manga_details").await;
    let details = EditorialRubric::MangaDetails;
    want_topics(&db, details, "admin").await.unwrap();
    replenish(&db, &llm, &research(&mock).await).await.unwrap();
    let stock = topics(&db, details).await.unwrap();
    assert_eq!((stock.len(), stock[0].title_id), (1, Some(ids[0])));
    let seen = mock.seen();
    assert!(
        seen.iter()
            .any(|s| s.path == "/api/graphql" && s.body.contains("mangas(ids"))
    );
    let reading = seen
        .iter()
        .find(|s| s.path == "/v1/chat/completions")
        .unwrap();
    assert!(
        reading.body.contains("создавали эту мангу") && reading.body.contains("поста о манге"),
        "{}",
        reading.body
    );

    generate(&db, details, "admin", live(), Some(MANGA))
        .await
        .unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, SITE, None)
            .await
            .unwrap()
    );
    let t = poll(&db, MANGA).await.unwrap();
    assert!(
        t.markdown
            .contains(&format!("https://site.example/manga/{}-manga-500", ids[0])),
        "{}",
        t.markdown
    );
    assert!(t.markdown.contains("40 глав") && t.evidence.unwrap().contains("Pick_500"));
}

#[sqlx::test]
async fn manga_news_are_collected_apart_from_anime_news(db: PgPool) {
    let ids = shelf(&db, 1..5, 10).await;
    link(&db).await;
    // у аниме тот же номер, что у манги: новость не должна к нему прицепиться
    let anime: i64 = sqlx::query_scalar(
        "insert into catalog.titles(name_orig,name_ru,release_status,episodes_total,duration_min,shikimori_id,synced_at,kind,members,aired_on)
         values('Story','Экранизация','released',12,24,4,now(),'tv',9000,date '2024-01-01') returning id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,external_id) values($1,'shikimori','4')").bind(anime).execute(&db).await.unwrap();
    sqlx::query("insert into catalog.anime_sources(title_id,source_external_id) values($1,'4')")
        .bind(anime)
        .execute(&db)
        .await
        .unwrap();
    let item = |id: i64, manga: i64, tag: &str, days: i64| {
        serde_json::json!({"id":id,"topic_title":format!("Новость {id}"),"linked_type":"Manga","linked_id":manga,"comments_count":3,"tags":["манга",tag],
        "created_at":(Utc::now()-Duration::days(days)-Duration::hours(1)).to_rfc3339(),
        "body":format!("Манга «Manga {manga}» завершится. Финальная глава выйдет 20 января 2027 года в журнале Afternoon.")})
    };
    let mock = Mock::start().await;
    let news = serde_json::json!([
        item(1, 4, "мерч", 0),
        item(2, 4, "финал", 5),
        item(3, 1, "финал", 1),
        item(4, 3, "финал", 9)
    ]);
    mock.on("GET /api/topics", vec![Reply::json(&news.to_string())]);
    let prefix = format!("manga-news-{}:", uuid::Uuid::new_v4());
    let off = super::providers::registry(&mock, "shikimori", &[], &prefix).await;
    assert_eq!(
        sync_news(&db, &off).await.unwrap(),
        0,
        "раздел выключен: новости о манге не собираем"
    );
    let on =
        super::providers::registry(&mock, "shikimori", &[("MANGA_ENABLED", "true")], &prefix).await;
    assert_eq!(sync_news(&db, &on).await.unwrap(), 4);

    let facts = r#"[{"fact":"Финальная глава выйдет 20 января 2027 года.","quote":"Финальная глава выйдет 20 января 2027 года"}]"#;
    let text = "История подходит к концу\n\nКоротко: последняя глава выйдет 20 января 2027 года.\n\nЯ пока не знаю, что буду делать по понедельникам, но книгу уже поставила на видное место.";
    mock.on("POST /v1/chat/completions", vec![reply(facts), reply(text)]);
    let llm = model(&db, &mock, "manga_news").await;
    assert!(
        generate(&db, EditorialRubric::News, "admin", live(), Some(CHANNEL))
            .await
            .is_err(),
        "в канал аниме она не попадает"
    );
    schedule(&db, "manga_news", "moderated").await;
    refresh(&db, BOTH, at(11)).await.unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, SITE, None)
            .await
            .unwrap()
    );
    let t = poll(&db, MANGA).await.unwrap();
    assert!(
        t.markdown.contains(&format!("/manga/{}-manga-4", ids[3])),
        "самая известная за неделю: {}",
        t.markdown
    );
    let asked: Vec<_> = mock
        .seen()
        .into_iter()
        .filter(|s| s.path == "/v1/chat/completions")
        .map(|s| s.body)
        .collect();
    assert!(
        asked[0].contains("автор и художник") && asked[0].contains("Новость 1"),
        "{}",
        asked[0]
    );
    assert!(
        asked[1].contains("По этой манге снято: «Экранизация» (2024, 12 серий)."),
        "{}",
        asked[1]
    );
    assert!(
        asked[1].contains("новость в телеграм-канал о манге"),
        "{}",
        asked[1]
    );
}
