//! Отбор и пересборка вечерних рубрик редакции. Очередь, модерация и сбои — в `editorial.rs`.
use super::editorial::{CHANNEL, notices, poll, prepare, req, send};
use anime_api::services::editorial::*;
use sqlx::PgPool;

/// Каталог для подборок: вышедшие тайтлы с жанром, оценкой и числом зрителей.
async fn shelf(
    db: &PgPool,
    genre: &str,
    keys: std::ops::Range<i64>,
    score: f64,
    members: i32,
) -> Vec<i64> {
    let genre: i64 = sqlx::query_scalar(
        "insert into catalog.genres(name_ru,name_en,code) values($1,$1,$1)
         on conflict (code) where code is not null do update set code=excluded.code returning id",
    )
    .bind(genre)
    .fetch_one(db)
    .await
    .unwrap();
    let ids: Vec<i64> = sqlx::query_scalar(
        "insert into catalog.titles(name_orig,release_status,episodes_total,duration_min,shikimori_id,synced_at,kind,score,members,
            poster_url,description,aired_on)
         select 'Pick '||i,'released',12,24,i,now(),'tv',$3,$4+i,'https://example.org/p.jpg',repeat('Описание. ',10),date '2010-01-01'+i::int
         from generate_series($1::bigint,$2::bigint) i returning id",
    )
    .bind(keys.start)
    .bind(keys.end - 1)
    .bind(score)
    .bind(members)
    .fetch_all(db)
    .await
    .unwrap();
    sqlx::query(
        "insert into catalog.title_genres(title_id,genre_id) select unnest($1::bigint[]),$2",
    )
    .bind(&ids)
    .bind(genre)
    .execute(db)
    .await
    .unwrap();
    ids
}
async fn picks(db: &PgPool, rubric: EditorialRubric, test: bool) -> Result<EditorialTask, String> {
    let body = EditorialGenerate { test, day: None };
    generate(db, rubric, "admin", body, Some(CHANNEL))
        .await
        .map_err(|e| e.code().to_owned())?;
    prepare(db).await;
    Ok(poll(db).await.unwrap())
}
/// Какие из тайтлов попали в пост.
fn shown(task: &EditorialTask, ids: &[i64]) -> Vec<i64> {
    ids.iter()
        .copied()
        .filter(|id| task.markdown.contains(&format!("/anime/{id}-")))
        .collect()
}

#[sqlx::test]
async fn weekend_picks_share_a_theme_and_can_be_replaced(db: PgPool) {
    // непопулярные и слабые тайтлы той же темы в подборку не попадают
    let obscure = shelf(&db, "drama", 100..108, 9.0, 1).await;
    let weak = shelf(&db, "drama", 200..205, 6.0, 5000).await;
    let good = shelf(&db, "drama", 300..307, 8.0, 9000).await;
    // продолжение истории не предлагаем
    let franchise: i64 =
        sqlx::query_scalar("insert into catalog.franchises default values returning id")
            .fetch_one(&db)
            .await
            .unwrap();
    sqlx::query(
        "insert into catalog.franchise_titles(title_id,franchise_id) values($1,$3),($2,$3)",
    )
    .bind(good[0])
    .bind(good[6])
    .bind(franchise)
    .execute(&db)
    .await
    .unwrap();
    let first = picks(&db, EditorialRubric::Weekend, false).await.unwrap();
    assert_eq!(first.actions, ["rewrite", "reselect"]);
    assert!(
        first
            .markdown
            .contains("**Что посмотреть на выходных: повод достать платок**"),
        "{}",
        first.markdown
    );
    assert!(shown(&first, &obscure).is_empty() && shown(&first, &weak).is_empty());
    let set = shown(&first, &good);
    assert_eq!(set.len(), 4);
    assert!(!set.contains(&good[6]));
    assert!(send(&db, req("reviewing", first.id, 1, 7)).await);
    // оставшихся двух тайтлов мало для новой подборки: выпуск не меняется, модератор узнаёт причину
    assert!(!send(&db, req("reselect", first.id, 1, 7)).await);
    assert_eq!(notices(&db).await, ["exhausted"]);
    let more = shelf(&db, "drama", 400..402, 8.0, 9000).await;
    assert!(send(&db, req("reselect", first.id, 1, 7)).await);
    prepare(&db).await;
    let second = poll(&db).await.unwrap();
    assert_eq!((second.id, second.revision), (first.id, 2));
    assert!(set.iter().all(|id| shown(&second, &[*id]).is_empty()));
    assert_eq!(shown(&second, &good).len() + shown(&second, &more).len(), 4);
}

#[sqlx::test]
async fn hidden_gems_are_well_rated_but_not_popular(db: PgPool) {
    assert_eq!(
        picks(&db, EditorialRubric::Hidden, true).await.err(),
        Some("conflict".into())
    );
    let popular = shelf(&db, "action", 100..108, 9.0, 90_000).await;
    let gems = shelf(&db, "action", 200..210, 7.5, 1000).await;
    let unknown = shelf(&db, "action", 300..303, 9.0, 1).await;
    let t = picks(&db, EditorialRubric::Hidden, true).await.unwrap();
    assert_eq!(t.state, EditorialState::Testing);
    assert_eq!(shown(&t, &gems).len(), 3, "{}", t.markdown);
    assert!(shown(&t, &popular).is_empty() && shown(&t, &unknown).is_empty());
    assert!(
        t.markdown
            .contains("2010 · 12 серий · ≈ 4 ч 48 мин · оценка 7,5")
    );
}

#[sqlx::test]
async fn weekly_focus_lists_dated_events_and_drops_a_moved_one(db: PgPool) {
    let ids = shelf(&db, "action", 100..104, 8.0, 100).await;
    let air = "insert into catalog.schedule_events(title_id,provider,kind,episode,at) values($1,'shikimori','air_jp',$2,now()+$3*interval '1 day')";
    // премьера, финал, обычная серия и премьера за пределами недели
    for (id, episode, days) in [
        (ids[0], 1, 4),
        (ids[1], 12, 2),
        (ids[2], 5, 3),
        (ids[3], 1, 9),
    ] {
        sqlx::query(air)
            .bind(id)
            .bind(episode)
            .bind(days)
            .execute(&db)
            .await
            .unwrap();
    }
    let t = picks(&db, EditorialRubric::Focus, false).await.unwrap();
    assert_eq!(t.actions, ["rewrite"]);
    assert!(!send(&db, req("reselect", t.id, 1, 7)).await);
    assert_eq!(shown(&t, &ids), ids[..2]);
    let at = |s: &str| {
        t.markdown
            .find(s)
            .unwrap_or_else(|| panic!("{s}: {}", t.markdown))
    };
    assert!(at("Финал в") < at("Премьера в"), "{}", t.markdown);
    assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
    assert!(send(&db, req("publish", t.id, 1, 7)).await);
    // премьеру перенесли: пост пересобирается без неё и снова ждёт одобрения
    sqlx::query("update catalog.schedule_events set at=at+interval '1 day' where title_id=$1")
        .bind(ids[0])
        .execute(&db)
        .await
        .unwrap();
    assert!(poll(&db).await.is_none());
    prepare(&db).await;
    let next = poll(&db).await.unwrap();
    assert_eq!((next.state, next.revision), (EditorialState::Reviewing, 2));
    assert_eq!(shown(&next, &ids), ids[1..2]);
    assert_eq!(notices(&db).await, ["shrunk"]);
}

fn note(text: &str, voice: bool) -> EditorialNote {
    EditorialNote {
        section: NoteSection::News,
        headline: "Новый сезон".into(),
        text: text.into(),
        source: Some("https://www.example.org/news".into()),
        title_id: None,
        voice,
        author: Some("Рэй".into()),
        test: false,
    }
}

#[sqlx::test]
async fn own_posts_are_unlimited_and_leave_when_the_title_is_hidden(db: PgPool) {
    let id = shelf(&db, "action", 100..101, 8.0, 10).await[0];
    let mut body = note("Показали **первый** трейлер продолжения.", false);
    body.title_id = Some(id);
    submit(&db, "admin", body.clone(), Some(CHANNEL))
        .await
        .unwrap();
    prepare(&db).await;
    let t = poll(&db).await.unwrap();
    assert_eq!(
        (t.state, t.topic.as_str()),
        (EditorialState::Reviewing, "Свой пост")
    );
    assert!(t.actions.is_empty());
    assert!(
        t.markdown.contains("**первый** трейлер") && t.markdown.contains(&format!("/anime/{id}-"))
    );
    assert!(
        t.markdown
            .contains("Источник: [example.org](https://www.example.org/news)")
    );
    assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
    // пересказывать нечего, автора сменить можно
    assert!(!send(&db, req("rewrite", t.id, 1, 7)).await);
    assert!(send(&db, req("publish", t.id, 1, 7)).await);
    sqlx::query("update catalog.titles set is_hidden=true where id=$1")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
    assert!(poll(&db).await.is_none());
    assert_eq!(notices(&db).await, ["facts"]);
    // скрытый тайтл не прикрепить, а без него второй пост за день проходит
    let err = submit(&db, "admin", body.clone(), Some(CHANNEL))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "invalid_payload");
    body.title_id = None;
    for _ in 0..2 {
        submit(&db, "admin", body.clone(), Some(CHANNEL))
            .await
            .unwrap();
        prepare(&db).await;
        assert!(poll(&db).await.is_some());
    }
}

#[sqlx::test]
async fn the_mascot_retells_notes_and_an_invented_number_is_refused(db: PgPool) {
    use crate::common::mock::{Mock, Reply};
    use anime_api::services::llm::{Llm, LlmConfig};
    let reply = |text: &str| {
        let content =
            serde_json::json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}]});
        Reply::json(&content.to_string())
    };
    let told = "Студия вернулась к истории, которую все уже успели оплакать. Я сверила даты: тишина длилась 3 года.\n\nРаботаем дальше.";
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(told), reply(&told.replace('3', "7"))],
    );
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
    sqlx::query("update hub.editorial_rubrics set model='deepseek:test' where code='note'")
        .execute(&db)
        .await
        .unwrap();
    let notes = "Продолжение анонсировали через 3 года после финала.";
    submit(&db, "admin", note(notes, true), Some(CHANNEL))
        .await
        .unwrap();
    for (revision, retold) in [(1, true), (2, false)] {
        assert!(
            prepare_one(&db, &llm, crate::common::COVER, None)
                .await
                .unwrap()
        );
        let t = poll(&db).await.unwrap();
        assert_eq!(t.actions, ["rewrite"]);
        assert_eq!(
            t.markdown.contains("тишина длилась 3 года.\n\nРаботаем"),
            retold,
            "{}",
            t.markdown
        );
        assert_eq!(t.markdown.contains(notes), !retold);
        assert!(send(&db, req("reviewing", t.id, revision, 7)).await);
        if retold {
            let mut r = req("rewrite", t.id, revision, 7);
            r.note = "Суше".into();
            assert!(send(&db, r).await);
        }
    }
    assert!(mock.seen()[1].body.contains("Суше"));
}
