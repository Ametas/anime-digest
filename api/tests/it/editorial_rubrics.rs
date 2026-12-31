//! Отбор и пересборка вечерних рубрик редакции. Очередь, модерация и сбои — в `editorial.rs`.
use super::editorial::{CHANNEL, CHANNELS, notices, poll, prepare, req, send};
use crate::common::mock::{Mock, Reply};
use anime_api::services::llm::{Llm, LlmConfig};
use anime_publisher::services::editorial::*;
use chrono::{Datelike, Duration, Utc};
use sqlx::PgPool;

/// Каталог для подборок: вышедшие тайтлы с жанром, оценкой и числом зрителей.
pub async fn shelf(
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
    let body = EditorialGenerate {
        test,
        day: None,
        now: false,
    };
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
            .contains("<tr><td align=\"center\">12 эп.</td><td align=\"center\">≈ 4 ч 48 мин</td><td align=\"center\">★ 7.5</td>")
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
        channel: EditorialChannel::Anime,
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
    submit(&db, "admin", body.clone(), CHANNELS).await.unwrap();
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
    let err = submit(&db, "admin", body.clone(), CHANNELS)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "invalid_payload");
    body.title_id = None;
    for _ in 0..2 {
        submit(&db, "admin", body.clone(), CHANNELS).await.unwrap();
        prepare(&db).await;
        assert!(poll(&db).await.is_some());
    }
}

#[sqlx::test]
async fn the_mascot_retells_notes_and_an_invented_number_is_refused(db: PgPool) {
    let told = "Студия вернулась к истории, которую все уже успели оплакать. Я сверила даты, тишина длилась 3 года.\n\nРаботаем дальше.";
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(told), reply(&told.replace('3', "7"))],
    );
    let llm = model(&db, &mock, "note").await;
    let notes = "Продолжение анонсировали через 3 года после финала.";
    submit(&db, "admin", note(notes, true), CHANNELS)
        .await
        .unwrap();
    for (revision, retold) in [(1, true), (2, false)] {
        assert!(
            prepare_one(&db, &llm, crate::common::COVER, None, None)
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

pub fn reply(text: &str) -> Reply {
    let content =
        serde_json::json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}]});
    Reply::json(&content.to_string())
}
/// Подключает фальшивую модель и выбирает её для рубрики.
pub async fn model(db: &PgPool, mock: &Mock, rubric: &str) -> Llm {
    sqlx::query(
        "update hub.editorial_rubrics set model='deepseek:test',topics_target=3 where code=$1",
    )
    .bind(rubric)
    .execute(db)
    .await
    .unwrap();
    // реакции — отдельный запрос к модели: их проверяет `channel_reactions.rs`
    sqlx::query("update hub.digest_settings set reactions='never'")
        .execute(db)
        .await
        .unwrap();
    let vars = [
        ("DEEPSEEK_API_KEY", "test"),
        ("DEEPSEEK_MODEL", "test"),
        ("DEEPSEEK_BASE_URL", &format!("{}/v1", mock.url)),
    ];
    let get = |k: &str| {
        vars.iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.to_string())
    };
    Llm::new(LlmConfig::from_vars(&get).unwrap())
}
/// Настройки рубрики: выпуск сегодня.
pub async fn schedule(db: &PgPool, rubric: &str, mode: &str) {
    let today = (Utc::now() + Duration::hours(3))
        .date_naive()
        .weekday()
        .number_from_monday() as i16;
    sqlx::query("update hub.editorial_rubrics set mode=$2,weekdays=array[$3::smallint],checked_at=null where code=$1")
        .bind(rubric)
        .bind(mode)
        .bind(today)
        .execute(db)
        .await
        .unwrap();
}
/// Сегодня в указанный час по Москве.
pub fn at(hour: u32) -> chrono::DateTime<Utc> {
    let day = (Utc::now() + Duration::hours(3)).date_naive();
    day.and_hms_opt(hour, 0, 0).unwrap().and_utc() - Duration::hours(3)
}
async fn events(db: &PgPool, topic: &str) -> i64 {
    sqlx::query_scalar("select count(*) from hub.outbox where topic=$1")
        .bind(topic)
        .fetch_one(db)
        .await
        .unwrap()
}

pub const IDEAS: &str = r#"[{"question":"Опенинг: смотреть или мотать?","angle":"Ритуал против нетерпения.","options":["Смотрю","Мотаю"]},
{"question":"Дубляж или субтитры?","angle":"Комфорт против голоса актёра.","options":["Дубляж","Субтитры"]},
{"question":"Филлеры нужны?","angle":"Отдых против темпа.","options":["Да","Нет"]},
{"question":"Лишняя четвёртая тема?","angle":"Больше, чем просили.","options":["Да","Нет"]}]"#;
pub const THOUGHT: &str = "Я каждый раз клянусь промотать опенинг и каждый раз пою его до конца. Соседи уже знают слова.\n\nА вы сильнее меня?";

#[sqlx::test]
async fn topics_are_proposed_by_the_model_and_refilled(db: PgPool) {
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(IDEAS), reply("Извините, не могу."), reply(IDEAS)],
    );
    let llm = model(&db, &mock, "thoughts").await;
    let offline = research(&mock).await;
    // ручной режим сам модель не тревожит, просьба владельца работает и в нём
    replenish(&db, &llm, &offline).await.unwrap();
    assert_eq!(mock.seen().len(), 0);
    want_topics(&db, EditorialRubric::Thoughts, "admin")
        .await
        .unwrap();
    replenish(&db, &llm, &offline).await.unwrap();
    let list = topics(&db, EditorialRubric::Thoughts).await.unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(events(&db, "editorial.topic").await, 3);
    assert!(decide_topic(&db, "admin", list[1].id, true).await.unwrap());
    assert!(!decide_topic(&db, "admin", list[1].id, true).await.unwrap());
    assert!(decide_topic(&db, "admin", list[0].id, false).await.unwrap());
    assert!(!decide_topic(&db, "admin", list[0].id, true).await.unwrap());
    let left = topics(&db, EditorialRubric::Thoughts).await.unwrap();
    assert_eq!(
        left.iter().map(|t| t.id).collect::<Vec<_>>(),
        [list[1].id, list[2].id]
    );
    // запас меньше трёх: автосбор просит замену, но не чаще срока и без повторов
    schedule(&db, "thoughts", "moderated").await;
    replenish(&db, &llm, &offline).await.unwrap();
    assert_eq!(mock.seen().len(), 1);
    for _ in 0..2 {
        sqlx::query("update hub.editorial_rubrics set topics_after=now()")
            .execute(&db)
            .await
            .unwrap();
        replenish(&db, &llm, &offline).await.unwrap();
    }
    assert_eq!(mock.seen().len(), 3);
    assert!(
        mock.seen()[2]
            .body
            .contains("Опенинг: смотреть или мотать? (отклонено)")
    );
    // первые идеи — повторы, поэтому место занимает следующая, новая
    let left = topics(&db, EditorialRubric::Thoughts).await.unwrap();
    assert_eq!(left.len(), 3);
    assert_eq!(left[2].question, "Лишняя четвёртая тема?");
}

/// Пост с мнением выходит частями, а на сплошной текст просим второй вариант. Нет и его — выходит первый.
#[sqlx::test]
async fn an_opinion_is_split_into_parts_and_solid_text_is_asked_again(db: PgPool) {
    const PARTS: &str = "Коротко: опенинг я не мотаю никогда!\n\n== Соседи знают слова ==\n\nВчера пел так громко, что снизу начали подпевать! Пришлось включить второй раз.\n\n- Первый раз смотрим молча\n- Дальше поём вместе!\n\nИтог: А ты мотаешь?";
    for (answers, asked, split) in [
        (vec![THOUGHT, PARTS], 2, true),
        (vec![PARTS], 1, true),
        (vec![THOUGHT, THOUGHT], 2, false),
    ] {
        let mock = Mock::start().await;
        let answers = answers.into_iter().map(reply).collect();
        mock.on("POST /v1/chat/completions", answers);
        let llm = model(&db, &mock, "thoughts").await;
        sqlx::query("insert into hub.editorial_topics(question,angle,options,state) values(md5(random()::text),'Спор','{Да,Нет}','approved')")
            .execute(&db)
            .await
            .unwrap();
        let body = EditorialGenerate {
            test: true,
            day: None,
            now: false,
        };
        generate(&db, EditorialRubric::Thoughts, "admin", body, Some(CHANNEL))
            .await
            .unwrap();
        assert!(
            prepare_one(&db, &llm, crate::common::COVER, None, None)
                .await
                .unwrap()
        );
        assert_eq!(mock.seen().len(), asked);
        let (rich, plain): (String, String) = sqlx::query_as(
            "select markdown,caption from hub.editorial_versions order by created_at desc,id desc,revision desc limit 1",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        let parts = rich.contains("> опенинг я не мотаю")
            && rich.contains("**Соседи знают слова**")
            && rich.contains("---\n\nПервый раз смотрим молча.\n\nДальше поём вместе")
            && rich.contains("*— А ты мотаешь?*");
        assert_eq!(parts, split, "{rich}");
        assert!(
            !plain.contains("==") && !plain.contains("Коротко:"),
            "{plain}"
        );
    }
}

/// Доводит «Мысли вслух» до публикации в режиме без одобрения, возвращает id выпуска.
async fn publish_thought(db: &PgPool, poll_id: Option<i32>) -> i64 {
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![reply(THOUGHT)]);
    let llm = model(db, &mock, "thoughts").await;
    sqlx::query("insert into hub.editorial_topics(question,angle,options,state) values('Опенинг: смотреть или мотать?','Спор','{Смотрю,Мотаю}','approved')")
        .execute(db)
        .await
        .unwrap();
    schedule(db, "thoughts", "auto").await;
    refresh(db, CHANNELS, at(12)).await.unwrap();
    assert!(
        prepare_one(db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    assert!(
        mock.seen()[0]
            .body
            .contains("Опенинг: смотреть или мотать?")
    );
    let t = poll(db).await.unwrap();
    assert!(
        t.auto
            && t.markdown
                .contains("Соседи уже знают слова.\n\nА вы сильнее"),
        "{}",
        t.markdown
    );
    assert_eq!(t.poll.as_ref().unwrap().options, ["Смотрю", "Мотаю"]);
    assert!(send(db, req("reviewing", t.id, 1, 7)).await);
    refresh(db, CHANNELS, at(18)).await.unwrap();
    assert!(poll(db).await.is_none());
    refresh(db, CHANNELS, at(19)).await.unwrap();
    let t = poll(db).await.unwrap();
    assert_eq!(t.state, EditorialState::Publishing);
    let mut ack = req("publishing", t.id, 1, 40);
    ack.poll_id = poll_id;
    assert!(send(db, ack).await);
    t.id
}

#[sqlx::test]
async fn an_approved_topic_publishes_itself_and_a_colleague_sums_up_the_poll(db: PgPool) {
    let id = publish_thought(&db, Some(41)).await;
    assert_eq!(notices(&db).await, ["auto"]);
    assert!(
        topics(&db, EditorialRubric::Thoughts)
            .await
            .unwrap()
            .is_empty()
    );
    // итоги ждут голосов: сначала бота просят закрыть опрос
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![reply("Коллега снова поёт под дверью, а большинство его в этом поддержало. Ладно, сдаюсь, опенинг не враг.")]);
    let llm = model(&db, &mock, "recap").await;
    let body = |test| EditorialGenerate {
        test,
        day: None,
        now: false,
    };
    assert!(
        generate(
            &db,
            EditorialRubric::Recap,
            "admin",
            body(false),
            Some(CHANNEL)
        )
        .await
        .is_err()
    );
    assert_eq!(events(&db, "editorial.poll").await, 1);
    // тест голоса выдумывает и живой опрос не трогает
    generate(
        &db,
        EditorialRubric::Recap,
        "admin",
        body(true),
        Some(CHANNEL),
    )
    .await
    .unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert!(t.markdown.contains("голоса выдуманы") && t.reply_to.is_none());
    assert!(send(&db, req("testing", t.id, 1, 9)).await);
    assert_eq!(events(&db, "editorial.poll").await, 1);

    assert!(!save_votes(&db, CHANNEL, id, &[1, 2, 3]).await.unwrap());
    assert!(save_votes(&db, CHANNEL, id, &[3, 9]).await.unwrap());
    assert!(!save_votes(&db, CHANNEL, id, &[9, 3]).await.unwrap());
    schedule(&db, "recap", "moderated").await;
    refresh(&db, CHANNELS, at(12)).await.unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert!(!t.auto && t.poll.is_none());
    assert!(
        t.markdown.contains("Мотаю — 75%  \nСмотрю — 25%"),
        "{}",
        t.markdown
    );
    let authors: Vec<String> = sqlx::query_scalar(
        "select author from hub.editorial_versions where id=any($1) order by id",
    )
    .bind([id, t.id])
    .fetch_all(&db)
    .await
    .unwrap();
    assert_ne!(authors[0], authors[1]);
    assert!(mock.seen()[1].body.contains("Соседи уже знают слова"));
    assert!(send(&db, req("reviewing", t.id, 1, 8)).await);
    assert!(send(&db, req("publish", t.id, 1, 8)).await);
    assert_eq!(poll(&db).await.unwrap().reply_to, Some(40));
}

#[sqlx::test]
async fn a_moderator_stops_the_automatic_edition_by_editing_it(db: PgPool) {
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![reply(THOUGHT)]);
    let llm = model(&db, &mock, "thoughts").await;
    schedule(&db, "thoughts", "auto").await;
    // одобренной темы нет: напоминание приходит один раз
    for hour in [12, 13, 14] {
        refresh(&db, CHANNELS, at(hour)).await.unwrap();
    }
    assert_eq!(notices(&db).await, ["topic"]);
    let id: i64 = sqlx::query_scalar("insert into hub.editorial_topics(question,angle,options) values('Филлеры нужны?','Спор','{Да,Нет}') returning id")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(decide_topic(&db, "5", id, true).await.unwrap());
    refresh(&db, CHANNELS, at(14)).await.unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
    assert!(send(&db, req("author", t.id, 1, 7)).await);
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert!(!t.auto);
    assert!(send(&db, req("reviewing", t.id, 2, 8)).await);
    refresh(&db, CHANNELS, at(20)).await.unwrap();
    assert!(poll(&db).await.is_none());
    // выпуск не одобрили: тема возвращается в очередь (утром: после часа сбора её сразу взял бы новый выпуск)
    sqlx::query("update hub.editorial_posts set day=day-1")
        .execute(&db)
        .await
        .unwrap();
    refresh(&db, CHANNELS, at(8)).await.unwrap();
    assert_eq!(
        topics(&db, EditorialRubric::Thoughts).await.unwrap()[0].id,
        id
    );
}

#[sqlx::test]
async fn a_thought_without_the_model_fails_and_a_lost_poll_is_reported(db: PgPool) {
    sqlx::query("insert into hub.editorial_topics(question,angle,options,state) values('Филлеры нужны?','Спор','{Да,Нет}','approved')")
        .execute(&db)
        .await
        .unwrap();
    let body = EditorialGenerate {
        test: false,
        day: None,
        now: false,
    };
    generate(&db, EditorialRubric::Thoughts, "admin", body, Some(CHANNEL))
        .await
        .unwrap();
    prepare(&db).await;
    assert!(poll(&db).await.is_none());
    assert_eq!(notices(&db).await, ["voice"]);
    assert_eq!(
        topics(&db, EditorialRubric::Thoughts).await.unwrap().len(),
        1
    );
    sqlx::query("delete from hub.editorial_topics")
        .execute(&db)
        .await
        .unwrap();
    publish_thought(&db, Some(0)).await;
    assert_eq!(notices(&db).await, ["voice", "auto", "poll"]);
}

/// Источники фактов на фальшивом сервере: Shikimori и Википедия.
pub async fn research(mock: &Mock) -> Research {
    let prefix = format!("research-{}:", uuid::Uuid::new_v4());
    let sources = super::providers::registry(mock, "shikimori", &[], &prefix).await;
    Research::new(
        Wikipedia::new(None, Some(mock.url.clone())).unwrap(),
        sources,
    )
}
/// Статья: вступление, сюжет и раздел о производстве с тремя фактами.
pub fn article(title: &str) -> Reply {
    let facts = "The series was made in about 6 months by a small team. The final script was written after episode 7 aired. \
        The composer recorded the piano with a microphone inside it. ";
    let text = format!(
        "Lead about it.\n\n== Plot ==\nSecret ending.\n\n== Production ==\n{}",
        facts.repeat(8)
    );
    let url = format!("https://en.wikipedia.org/wiki/{}", title.replace(' ', "_"));
    Reply::json(
        &serde_json::json!({"query":{"pages":[{"title":title,"extract":text,"canonicalurl":url}]}})
            .to_string(),
    )
}
pub const FACTS: &str = r#"[{"fact":"Сериал сделали примерно за 6 месяцев.","quote":"The series was made in about 6 months"},
{"fact":"Сценарий финала дописывали после показа 7 серии.","quote":"The final script was written after episode 7 aired."},
{"fact":"Композитор записывал пианино микрофоном внутри корпуса.","quote":"recorded the piano with a microphone inside it"},
{"fact":"Сериал окупился за 3 дня.","quote":"The series paid off in 3 days"}]"#;
/// Выбор редактора: история из фактов 2 и 1.
pub const PITCH: &str =
    r#"[{"facts":[2,1],"hook":"Финал дописывали, когда показ уже шёл.","score":5}]"#;
pub const STORY: &str = "Финал писали на бегу\n\nКоротко: сериал сделали за 6 месяцев.\n\n== Дописывали в эфире ==\n\nСценарий последней серии заканчивали, когда показ уже шёл. Я бы на их месте не спала.\n\nИтог: Зато теперь понятно, откуда это напряжение.";

#[sqlx::test]
async fn details_are_built_on_quotes_found_in_the_article(db: PgPool) {
    let ids = shelf(&db, "drama", 500..501, 8.0, 9000).await;
    shelf(&db, "drama", 600..604, 6.0, 1).await;
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,external_id) select id,'shikimori',shikimori_id::text from catalog.titles")
        .execute(&db)
        .await
        .unwrap();
    let mock = Mock::start().await;
    mock.on("POST /api/graphql", vec![Reply::json(r#"{"data":{"animes":[{"externalLinks":[{"kind":"official_site","url":"https://x.example"},
        {"kind":"wikipedia","url":"https://ja.wikipedia.org/wiki/X"},{"kind":"wikipedia","url":"https://en.wikipedia.org/wiki/Pick_500"}]}]}}"#)]);
    mock.on("GET /w/api.php", vec![article("Pick 500")]);
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(FACTS), reply(PITCH), reply(STORY)],
    );
    let llm = model(&db, &mock, "details").await;
    // отдельная модель только читает статью, историю выбирает и пост пишет основная
    let mut cfg = llm.config().clone();
    let mut cheap = cfg.models[0].clone();
    (cheap.id, cheap.model) = ("deepseek:cheap".into(), "cheap".into());
    cfg.models.push(cheap);
    let llm = llm.with_config(cfg);
    sqlx::query("update hub.editorial_rubrics set reader='deepseek:cheap' where code='details'")
        .execute(&db)
        .await
        .unwrap();
    let writers = || -> Vec<String> {
        let seen = mock.seen();
        let asked = seen.iter().filter(|s| s.path == "/v1/chat/completions");
        asked
            .map(|s| {
                let body: serde_json::Value = serde_json::from_str(&s.body).unwrap();
                body["model"].as_str().unwrap().to_owned()
            })
            .collect()
    };
    let sources = research(&mock).await;
    want_topics(&db, EditorialRubric::Details, "admin")
        .await
        .unwrap();
    replenish(&db, &llm, &sources).await.unwrap();
    let list = topics(&db, EditorialRubric::Details).await.unwrap();
    assert_eq!(list.len(), 1, "{list:?}");
    // придуманный факт без цитаты отброшен, из остальных редактор взял историю; одобрять тайтл заранее не нужно
    assert_eq!(
        (list[0].facts.len(), list[0].state.as_str()),
        (2, "approved")
    );
    assert_eq!(list[0].title_id, Some(ids[0]));
    assert_eq!(events(&db, "editorial.topic").await, 0);
    let search = last_search(&db, EditorialRubric::Details)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (search.state, search.found),
        (EditorialSearchState::Done, 1)
    );
    assert_eq!(search.checked[0].verdict, EditorialSearchVerdict::Found);
    let first = &mock
        .seen()
        .into_iter()
        .find(|s| s.path == "/v1/chat/completions")
        .unwrap()
        .body;
    assert!(first.contains("microphone inside") && !first.contains("Secret ending"));

    let body = EditorialGenerate {
        test: false,
        day: None,
        now: false,
    };
    generate(&db, EditorialRubric::Details, "admin", body, Some(CHANNEL))
        .await
        .unwrap();
    assert!(
        prepare_one(
            &db,
            &llm,
            crate::common::COVER,
            Some("https://site.example"),
            None
        )
        .await
        .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert!(
        t.markdown
            .contains("**Финал писали на бегу**\n\n> сериал сделали за 6 месяцев.\n\n---\n\n**Дописывали в эфире**  \nСценарий"),
        "{}",
        t.markdown
    );
    // в посте одна ссылка — на наш сайт; источник и цитаты видит только модератор
    assert_eq!(t.markdown.matches("https://").count(), 1);
    let proof = t.evidence.unwrap();
    assert!(
        proof.contains("https://en.wikipedia.org/wiki/Pick_500")
            && proof.contains("«The final script was written")
            && !proof.contains("piano")
    );
    // пишущая модель видит факты, но не чужие формулировки
    assert_eq!(writers(), ["cheap", "test", "test"]);
    let last = mock.seen().last().unwrap().body.clone();
    assert!(last.contains("В чём соль: Финал дописывали") && last.contains("показа 7 серии"));
    assert!(!last.contains("episode 7 aired") && !last.contains("микрофоном"));
    assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
    assert!(send(&db, req("publish", t.id, 1, 7)).await);
    assert_eq!(poll(&db).await.unwrap().evidence, None);
}

#[sqlx::test]
async fn microscope_topics_reach_the_owner_only_with_facts(db: PgPool) {
    let ideas = r#"[{"article":"Nowhere","question":"Тема без статьи совсем?","angle":"Нет статьи."},
        {"article":"Eyecatch","question":"Заставка посреди серии?","angle":"Плохие источники."},
        {"article":"Limited animation","question":"Почему кадров так мало?","angle":"Экономия как стиль."}]"#;
    let mock = Mock::start().await;
    let page =
        |v: serde_json::Value| Reply::json(&serde_json::json!({"query":{"pages":[v]}}).to_string());
    mock.on("GET /w/api.php", vec![
        page(serde_json::json!({"missing":true})),
        page(serde_json::json!({"extract":"x".repeat(3000),"templates":[{"title":"Template:More citations needed"}]})),
        article("Limited animation"),
    ]);
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(ideas), reply(FACTS), reply(PITCH), reply(STORY)],
    );
    let llm = model(&db, &mock, "microscope").await;
    want_topics(&db, EditorialRubric::Microscope, "admin")
        .await
        .unwrap();
    replenish(&db, &llm, &research(&mock).await).await.unwrap();
    let list = topics(&db, EditorialRubric::Microscope).await.unwrap();
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(
        (list[0].question.as_str(), list[0].state.as_str()),
        ("Почему кадров так мало?", "proposed")
    );
    assert_eq!(events(&db, "editorial.topic").await, 1);
    let search = last_search(&db, EditorialRubric::Microscope)
        .await
        .unwrap()
        .unwrap();
    let verdicts: Vec<_> = search.checked.iter().map(|c| c.verdict).collect();
    use EditorialSearchVerdict::{Found, NoText};
    assert_eq!(verdicts, [NoText, NoText, Found]);
    assert!(
        topics(&db, EditorialRubric::Thoughts)
            .await
            .unwrap()
            .is_empty()
    );
    // неодобренная тема в боевой выпуск не идёт
    let live = || EditorialGenerate {
        test: false,
        day: None,
        now: false,
    };
    assert!(
        generate(
            &db,
            EditorialRubric::Microscope,
            "admin",
            live(),
            Some(CHANNEL)
        )
        .await
        .is_err()
    );
    assert!(decide_topic(&db, "admin", list[0].id, true).await.unwrap());
    generate(
        &db,
        EditorialRubric::Microscope,
        "admin",
        live(),
        Some(CHANNEL),
    )
    .await
    .unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert!(!t.markdown.contains("https://") && t.evidence.is_some());
}

#[sqlx::test]
async fn news_are_collected_ranked_and_limited_to_two_a_week(db: PgPool) {
    use anime_api::jobs::catalog::sync_news;
    let fresh = |hours: i64| (Utc::now() - Duration::hours(hours)).to_rfc3339();
    let item = |id: i64, anime: i64, tag: &str, at: String| {
        serde_json::json!({"id":id,"topic_title":format!("Анонс {id}"),"linked_type":"Anime","linked_id":anime,
        "comments_count":3,"tags":["аниме",tag],"created_at":at,"body":format!("Сериал «Pick {anime}» получит [b]второй сезон[/b]. Премьера запланирована на июль 2027 года, студия OLM.")})
    };
    shelf(&db, "action", 1..11, 8.0, 1).await;
    shelf(&db, "action", 21..24, 8.0, 9000).await;
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,external_id) select id,'shikimori',shikimori_id::text from catalog.titles")
        .execute(&db)
        .await
        .unwrap();
    // у третьего тайтла есть вышедшая часть
    sqlx::query(
        "with f as (insert into catalog.franchises default values returning id)
        insert into catalog.franchise_titles(title_id,franchise_id) select t.id,f.id from catalog.titles t,f where t.shikimori_id in (2,23)",
    )
    .execute(&db)
    .await
    .unwrap();
    let news = serde_json::json!([
        item(1, 1, "анонс", fresh(1)),       // тайтл малоизвестен
        item(2, 23, "трейлер", fresh(1)),    // просто трейлер
        item(3, 23, "анонс", fresh(24 * 9)), // уже не новость
        item(4, 22, "продолжение", fresh(2)),
        item(5, 22, "премьера", fresh(1)), // тот же тайтл
        item(6, 21, "анонс", fresh(3)),
        item(7, 23, "анонс", fresh(3)),
    ]);
    let mock = Mock::start().await;
    mock.on("GET /api/topics", vec![Reply::json(&news.to_string())]);
    let sources = super::providers::registry(
        &mock,
        "shikimori",
        &[],
        &format!("news-{}:", uuid::Uuid::new_v4()),
    )
    .await;
    assert_eq!(sync_news(&db, &sources).await.unwrap(), 7);
    sync_news(&db, &sources).await.unwrap();
    let facts = r#"[{"fact":"Сериал получит второй сезон.","quote":"получит второй сезон"},{"fact":"Премьера ожидается в июле 2027 года.","quote":"Премьера запланирована на июль 2027 года"}]"#;
    let text = "Второй сезон объявлен\n\nКоротко: продолжение обещают показать в июле 2027 года.\n\nЯ уже отметила дату и советую вам сделать то же самое.\n\nЖдать недолго, если не считать дни.";
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(facts), reply(text), reply(facts), reply(text)],
    );
    let llm = model(&db, &mock, "news").await;
    schedule(&db, "news", "moderated").await;
    let today = (Utc::now() + Duration::hours(3)).date_naive();
    let monday = today - Duration::days(today.weekday().num_days_from_monday().into());
    let others: Vec<_> = (0..7)
        .map(|n| monday + Duration::days(n))
        .filter(|d| *d != today)
        .collect();
    let mut taken = vec![];
    for (round, other) in others.into_iter().take(3).enumerate() {
        refresh(&db, CHANNELS, at(11)).await.unwrap();
        let made = prepare_one(
            &db,
            &llm,
            crate::common::COVER,
            Some("https://site.example"),
            None,
        )
        .await
        .unwrap();
        // третья новость за неделю сама уже не соберётся
        assert_eq!(made, round < 2, "{round}");
        if !made {
            break;
        }
        let t = poll(&db).await.unwrap();
        assert!(
            t.markdown.contains("**Второй сезон объявлен**"),
            "{}",
            t.markdown
        );
        assert_eq!(t.markdown.matches("https://").count(), 1);
        assert!(
            t.evidence
                .unwrap()
                .contains("«Премьера запланирована на июль 2027 года»")
        );
        let news: i64 = sqlx::query_scalar("select id from hub.editorial_news where post_id=$1")
            .bind(t.id)
            .fetch_one(&db)
            .await
            .unwrap();
        taken.push(news);
        assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
        assert!(send(&db, req("publish", t.id, 1, 7)).await);
        assert_eq!(poll(&db).await.unwrap().evidence, None);
        assert!(send(&db, req("publishing", t.id, 1, 70)).await);
        // выпуск вышел в другой день той же недели
        sqlx::query("update hub.editorial_posts set day=$2 where id=$1")
            .bind(t.id)
            .bind(other)
            .execute(&db)
            .await
            .unwrap();
        schedule(&db, "news", "moderated").await;
    }
    assert_eq!(taken, [7, 5]);
    // читающая модель видит и прежнюю новость о том же тайтле, пишущая — справку из каталога
    let asked: Vec<_> = mock
        .seen()
        .into_iter()
        .filter(|s| s.path == "/v1/chat/completions")
        .map(|s| s.body)
        .collect();
    assert!(
        asked[0].contains("Новость от") && asked[0].contains("Анонс 2"),
        "{}",
        asked[0]
    );
    // новость чужого тайтла в контекст не попадает
    assert!(!asked[0].contains("Анонс 6"), "{}", asked[0]);
    assert!(
        asked[2].contains("Новость от") && asked[2].contains("Анонс 4"),
        "{}",
        asked[2]
    );
    assert!(
        asked[1].contains("Справка:\\nО чём история: Описание."),
        "{}",
        asked[1]
    );
    assert!(
        asked[1].contains("Уже выходило: «Pick 2» (2010, 12 серий)."),
        "{}",
        asked[1]
    );
}

/// Описания в карточках пишет автор выпуска своим голосом; новый автор пишет свои, а негодное описание заменяет текст каталога.
#[sqlx::test]
async fn the_author_describes_titles_in_character(db: PgPool) {
    let ids = shelf(&db, "action", 200..210, 7.5, 1000).await;
    let blurbs = |who: &str| {
        (1..=3)
            .map(|n| match n {
                3 => "3. Оборванное описание, которое модель так и не…".to_owned(),
                _ => format!(
                    "{n}. {who} пересказывает завязку номер так, как умеет только этот маскот."
                ),
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mock = Mock::start().await;
    // реплика и описания просят одновременно; список описаний для реплики не годится (в нём цифры), и она выходит запасной
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(&blurbs("Рассказчик"))],
    );
    let llm = model(&db, &mock, "hidden").await;
    let body = EditorialGenerate {
        test: false,
        day: None,
        now: false,
    };
    generate(&db, EditorialRubric::Hidden, "admin", body, Some(CHANNEL))
        .await
        .unwrap();
    let run = || async {
        assert!(
            prepare_one(&db, &llm, crate::common::COVER, None, None)
                .await
                .unwrap()
        )
    };
    run().await;
    let t = poll(&db).await.unwrap();
    assert_eq!(shown(&t, &ids).len(), 0, "без сайта ссылок нет");
    assert_eq!(
        t.markdown.matches("Рассказчик пересказывает").count(),
        2,
        "{}",
        t.markdown
    );
    // третье описание оборвано: вместо него целые предложения каталога
    assert_eq!(
        t.markdown
            .matches("</table>\n\nОписание. Описание.")
            .count(),
        1,
        "{}",
        t.markdown
    );
    let asked = |from: usize| -> Vec<String> {
        mock.seen()[from..]
            .iter()
            .map(|r| r.body.clone())
            .filter(|b| b.contains("описание для карточки"))
            .collect()
    };
    let first = asked(0);
    assert_eq!(first.len(), 1);
    // модель пересказывает оригинал, а не выдумывает по названию
    assert_eq!(
        first[0].matches("»\\nОписание. Описание.").count(),
        3,
        "{}",
        first[0]
    );
    let before = mock.seen().len();
    assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
    assert!(send(&db, req("author", t.id, 1, 7)).await);
    run().await;
    // другой автор — другой образ в запросе
    let second = asked(before);
    assert_eq!(second.len(), 1);
    let persona = |b: &str| {
        serde_json::from_str::<serde_json::Value>(b).unwrap()["messages"][0]["content"].to_string()
    };
    assert_ne!(persona(&first[0]), persona(&second[0]));
}

/// Описания с приметами машинного текста правятся одним запросом на весь список, а в карточку идёт лучший из двух вариантов.
#[sqlx::test]
async fn blurbs_that_sound_like_a_machine_are_edited_together(db: PgPool) {
    shelf(&db, "action", 200..210, 7.5, 1000).await;
    let list = |first: &str| {
        reply(&format!(
            "1. {first}\n2. Второй герой просто хочет выспаться, а его каждое утро будят чужие неприятности и очень громкий сосед.\n3. Третья история начинается с того, что герой опаздывает на поезд и остаётся на станции до самого утра."
        ))
    };
    let draft = "Его жизнь — это не подвиг, это бесконечная очередь — и вот однажды очередь наконец доходит до него самого.";
    let edited = "Он всю жизнь стоял в какой-то очереди, и вот однажды она наконец дошла до него, а он к этому совсем не готов.";
    let mock = Mock::start().await;
    // первые два запроса, реплика и описания, идут одновременно и получают один ответ, третий запрос — правка. Задержка держит порядок:
    // без неё правка успевала уйти раньше реплики
    let slow = || list(draft).slow(std::time::Duration::from_millis(700));
    mock.on(
        "POST /v1/chat/completions",
        vec![slow(), slow(), list(edited)],
    );
    let llm = model(&db, &mock, "hidden").await;
    let body = EditorialGenerate {
        test: false,
        day: None,
        now: false,
    };
    generate(&db, EditorialRubric::Hidden, "admin", body, Some(CHANNEL))
        .await
        .unwrap();
    assert!(
        prepare_one(&db, &llm, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    let t = poll(&db).await.unwrap();
    assert!(
        t.markdown.contains("стоял в какой-то очереди") && t.markdown.contains("громкий сосед"),
        "{}",
        t.markdown
    );
    assert!(!t.markdown.contains("бесконечная очередь"));
    let seen = mock.seen();
    assert_eq!(seen.len(), 3);
    assert!(seen[2].body.contains("1. тире: 2") && !seen[2].body.contains("2. тире"));
}

/// Выпуск не ждёт, пока модель придумывает темы про запас.
#[sqlx::test]
async fn a_slow_topic_search_does_not_hold_editions(db: PgPool) {
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![reply("[]").slow(std::time::Duration::from_secs(40))],
    );
    let llm = model(&db, &mock, "thoughts").await;
    sqlx::query("update hub.editorial_rubrics set topics_wanted=true where code='thoughts'")
        .execute(&db)
        .await
        .unwrap();
    let sources = research(&mock).await;
    let worker = tokio::spawn(run(db.clone(), llm, Channels::default(), None, sources));
    let wait = |sql: &'static str| {
        let db = db.clone();
        async move {
            for _ in 0..200 {
                if sqlx::query_scalar::<_, bool>(sql)
                    .fetch_one(&db)
                    .await
                    .unwrap()
                {
                    return true;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            false
        }
    };
    // поиск тем начался и занял модель
    assert!(
        wait("select not topics_wanted from hub.editorial_rubrics where code='thoughts'").await
    );
    shelf(&db, "action", 200..210, 7.5, 1000).await;
    let body = EditorialGenerate {
        test: true,
        day: None,
        now: false,
    };
    generate(&db, EditorialRubric::Hidden, "admin", body, None)
        .await
        .unwrap();
    // обложки в тестовом окружении может не быть: важно, что до выпуска дошла очередь
    assert!(wait("select bool_and(state in ('ready','failed')) from hub.editorial_versions").await);
    worker.abort();
}

/// Администратор убирает выпуск из очереди: тайтлы свободны, автосбор его не возвращает, вручную собрать можно.
#[sqlx::test]
async fn an_edition_can_be_withdrawn_from_the_queue(db: PgPool) {
    shelf(&db, "action", 200..210, 7.5, 1000).await;
    schedule(&db, "hidden", "moderated").await;
    let hidden = EditorialRubric::Hidden;
    refresh(&db, CHANNELS, at(12)).await.unwrap();
    let posts = || async {
        status(&db, &super::editorial::client(), hidden)
            .await
            .unwrap()
            .posts
    };
    let queued = posts().await.remove(0);
    assert!(queued.removable && queued.state == EditorialState::Queued && queued.elapsed.is_none());
    sqlx::query(
        "update hub.editorial_versions set state='preparing',started_at=now()-interval '7 seconds'",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(
        posts()
            .await
            .remove(0)
            .elapsed
            .is_some_and(|s| (7..60).contains(&s))
    );
    // чужая рубрика и чужая версия не подходят
    for (rubric, revision) in [(EditorialRubric::Binge, 1), (hidden, 2)] {
        let err = withdraw(&db, "admin", rubric, queued.id, revision)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "not_found");
    }
    withdraw(&db, "admin", hidden, queued.id, 1).await.unwrap();
    let gone = posts().await.remove(0);
    assert_eq!(
        (gone.state, gone.reason.as_deref(), gone.removable),
        (EditorialState::Rejected, Some("withdrawn"), false)
    );
    let items: i64 = sqlx::query_scalar("select count(*) from hub.editorial_items")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(items, 0);
    let err = withdraw(&db, "admin", hidden, queued.id, 1)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
    // общая история: все рубрики и утренний дайджест, закреплённый показан вышедшим
    sqlx::query("insert into hub.channel_digest(day,channel,state,author,caption,checked_at,remark) values(current_date,$1,'pinning','Ая','Утро',now()+interval '1 minute','Реплика')")
        .bind(CHANNEL)
        .execute(&db)
        .await
        .unwrap();
    let all = whole_history(&db).await.unwrap();
    assert_eq!(
        all.iter().map(|p| p.rubric).collect::<Vec<_>>(),
        [None, Some(hidden)]
    );
    assert_eq!(
        (all[0].state, all[0].generated, all[0].removable),
        (EditorialState::Published, true, false)
    );
    assert_eq!(all[1].reason.as_deref(), Some("withdrawn"));
    // автосбор в этот день не настаивает
    sqlx::query("update hub.editorial_rubrics set checked_at=null")
        .execute(&db)
        .await
        .unwrap();
    refresh(&db, CHANNELS, at(13)).await.unwrap();
    assert_eq!(posts().await.len(), 1);
    // а человек может собрать заново; то, что уже отправляется, убрать нельзя
    let task = picks(&db, hidden, false).await.unwrap();
    let err = withdraw(&db, "admin", hidden, task.id, 1)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
    assert!(send(&db, req("reviewing", task.id, 1, 7)).await);
    withdraw(&db, "admin", hidden, task.id, 1).await.unwrap();
    // кнопки под прежним превью больше не действуют
    assert!(!send(&db, req("publish", task.id, 1, 7)).await);
}

/// Без модели запасная реплика не повторяется в двух выпусках подряд, а модератор видит, что текст запасной.
#[sqlx::test]
async fn template_remarks_do_not_repeat_and_are_marked(db: PgPool) {
    shelf(&db, "action", 200..230, 7.5, 1000).await;
    sqlx::query("update hub.editorial_rubrics set author='Рэй' where code='hidden'")
        .execute(&db)
        .await
        .unwrap();
    let mut last = String::new();
    for _ in 0..3 {
        let t = picks(&db, EditorialRubric::Hidden, true).await.unwrap();
        assert!(
            t.evidence
                .unwrap()
                .contains("Модель для рубрики не выбрана")
        );
        let remark = t.markdown.split("\n\n").nth(2).unwrap().to_owned();
        assert_ne!(remark, last);
        last = remark;
        assert!(send(&db, req("testing", t.id, 1, 7)).await);
        // номера выпусков через один дают одну и ту же очередь
        sqlx::query("select nextval(pg_get_serial_sequence('hub.editorial_posts','id'))")
            .execute(&db)
            .await
            .unwrap();
    }
}

/// Поиск без находок виден: что проверено и чем кончилось. Без паузы его не повторяем.
#[sqlx::test]
async fn a_fruitless_search_is_explained(db: PgPool) {
    let details = EditorialRubric::Details;
    shelf(&db, "drama", 500..505, 8.0, 9000).await;
    shelf(&db, "drama", 600..640, 6.0, 1).await;
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,external_id) select id,'shikimori',shikimori_id::text from catalog.titles")
        .execute(&db)
        .await
        .unwrap();
    let mock = Mock::start().await;
    mock.on("POST /api/graphql", vec![Reply::json(r#"{"data":{"animes":[{"externalLinks":[{"kind":"wikipedia","url":"https://en.wikipedia.org/wiki/X"}]}]}}"#)]);
    mock.on(
        "GET /w/api.php",
        vec![Reply::json(r#"{"query":{"pages":[{"extract":"Stub."}]}}"#)],
    );
    mock.on("POST /v1/chat/completions", vec![Reply::status(400)]);
    let llm = model(&db, &mock, "details").await;
    let sources = research(&mock).await;
    let last = || async { last_search(&db, details).await.unwrap() };
    assert!(last().await.is_none());
    want_topics(&db, details, "admin").await.unwrap();
    assert_eq!(last().await.unwrap().state, EditorialSearchState::Queued);
    replenish(&db, &llm, &sources).await.unwrap();
    let search = last().await.unwrap();
    assert_eq!(
        (search.state, search.found, search.checked.len()),
        (EditorialSearchState::Done, 0, 5)
    );
    assert!(
        search
            .checked
            .iter()
            .all(|c| c.verdict == EditorialSearchVerdict::NoText)
    );
    // на заготовках модель не тратится, а следующий самостоятельный поиск не раньше чем через час
    assert!(mock.seen().iter().all(|s| s.path != "/v1/chat/completions"));
    let paused: bool = sqlx::query_scalar("select topics_after>now()+interval '50 minutes' from hub.editorial_rubrics where code='details'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(paused);
    // молчание модели отличается от молчания источника
    want_topics(&db, EditorialRubric::Thoughts, "admin")
        .await
        .unwrap_err();
    sqlx::query("update hub.editorial_rubrics set model='deepseek:test' where code='thoughts'")
        .execute(&db)
        .await
        .unwrap();
    want_topics(&db, EditorialRubric::Thoughts, "admin")
        .await
        .unwrap();
    replenish(&db, &llm, &sources).await.unwrap();
    let search = last_search(&db, EditorialRubric::Thoughts)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(search.state, EditorialSearchState::Model);
    // видно, какая модель, на каком шаге и что ответил поставщик
    let trouble = search.trouble.unwrap();
    assert_eq!(
        (trouble.step, trouble.model.as_str()),
        (EditorialSearchStep::Ideas, "deepseek:test")
    );
    assert!(trouble.detail.contains("400"), "{}", trouble.detail);
    // запас полон: новая просьба отклоняется, а не висит
    sqlx::query("insert into hub.editorial_topics(question,angle,options,state) select 'Вопрос '||i,'x','{Да,Нет}','approved' from generate_series(1,15) i")
        .execute(&db)
        .await
        .unwrap();
    let err = want_topics(&db, EditorialRubric::Thoughts, "admin")
        .await
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
}

/// Статья с одними титрами темы не даёт: редактор не нашёл истории.
#[sqlx::test]
async fn credits_do_not_become_a_story(db: PgPool) {
    let details = EditorialRubric::Details;
    shelf(&db, "drama", 500..501, 8.0, 9000).await;
    shelf(&db, "drama", 600..605, 6.0, 1).await;
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,external_id) select id,'shikimori',shikimori_id::text from catalog.titles")
        .execute(&db)
        .await
        .unwrap();
    let mock = Mock::start().await;
    mock.on("POST /api/graphql", vec![Reply::json(r#"{"data":{"animes":[{"externalLinks":[{"kind":"wikipedia","url":"https://en.wikipedia.org/wiki/X"}]}]}}"#)]);
    mock.on("GET /w/api.php", vec![article("X")]);
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(FACTS), reply(&PITCH.replace(":5}", ":3}"))],
    );
    let llm = model(&db, &mock, "details").await;
    want_topics(&db, details, "admin").await.unwrap();
    replenish(&db, &llm, &research(&mock).await).await.unwrap();
    assert!(topics(&db, details).await.unwrap().is_empty());
    let search = last_search(&db, details).await.unwrap().unwrap();
    assert_eq!(search.checked[0].verdict, EditorialSearchVerdict::Dull);
}

/// Сбой на одной статье поиск не останавливает, два подряд — останавливают. Лимит ответа общий: в него входят размышления модели.
#[sqlx::test]
async fn one_failed_article_does_not_stop_the_search(db: PgPool) {
    let details = EditorialRubric::Details;
    shelf(&db, "drama", 500..504, 8.0, 9000).await;
    shelf(&db, "drama", 600..640, 6.0, 1).await;
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,external_id) select id,'shikimori',shikimori_id::text from catalog.titles")
        .execute(&db)
        .await
        .unwrap();
    let mock = Mock::start().await;
    mock.on("POST /api/graphql", vec![Reply::json(r#"{"data":{"animes":[{"externalLinks":[{"kind":"wikipedia","url":"https://en.wikipedia.org/wiki/X"}]}]}}"#)]);
    mock.on("GET /w/api.php", vec![article("X")]);
    let empty = Reply::json(r#"{"choices":[{"message":{"content":""},"finish_reason":"length"}]}"#);
    mock.on(
        "POST /v1/chat/completions",
        vec![empty.clone(), reply(FACTS), reply(PITCH), empty],
    );
    let llm = model(&db, &mock, "details").await;
    let sources = research(&mock).await;
    want_topics(&db, details, "admin").await.unwrap();
    replenish(&db, &llm, &sources).await.unwrap();
    let search = last_search(&db, details).await.unwrap().unwrap();
    use EditorialSearchVerdict::{Found, Unread};
    let verdicts: Vec<_> = search.checked.iter().map(|c| c.verdict).collect();
    assert_eq!(verdicts, [Unread, Found, Unread, Unread]);
    assert_eq!(
        (search.state, search.found),
        (EditorialSearchState::Model, 1)
    );
    let trouble = search.trouble.unwrap();
    assert_eq!(trouble.step, EditorialSearchStep::Reading);
    assert_eq!(topics(&db, details).await.unwrap().len(), 1);
    let limits: Vec<i64> = mock
        .seen()
        .iter()
        .filter(|r| r.path == "/v1/chat/completions")
        .map(|r| {
            serde_json::from_str::<serde_json::Value>(&r.body).unwrap()["max_tokens"]
                .as_i64()
                .unwrap()
        })
        .collect();
    assert!(limits.iter().all(|l| *l == 8000), "{limits:?}");
}

/// «Сразу в канал»: без превью и сколько угодно раз в день, а автосбор живёт своей жизнью.
#[sqlx::test]
async fn a_forced_edition_skips_moderation_and_does_not_count(db: PgPool) {
    shelf(&db, "action", 200..240, 7.5, 1000).await;
    let hidden = EditorialRubric::Hidden;
    let now = || EditorialGenerate {
        test: false,
        day: None,
        now: true,
    };
    for message in [51, 52] {
        generate(&db, hidden, "admin", now(), Some(CHANNEL))
            .await
            .unwrap();
        prepare(&db).await;
        let task = poll(&db).await.unwrap();
        assert_eq!(task.state, EditorialState::Publishing);
        assert!(task.evidence.is_none());
        assert!(send(&db, req("publishing", task.id, 1, message)).await);
        assert!(poll(&db).await.is_none());
    }
    // удалённый из канала пробный выпуск освобождает тайтлы, второй их держит
    let taken = || async {
        sqlx::query_scalar::<_, i64>("select count(*) from hub.editorial_items")
            .fetch_one(&db)
            .await
            .unwrap()
    };
    let before = taken().await;
    let report = anime_publisher::services::channel_posts::ChannelSync {
        channel: CHANNEL,
        username: None,
        seen: vec![],
        gone: vec![51],
        refused: vec![],
        claim: false,
    };
    anime_publisher::services::channel_posts::sync(&db, report)
        .await
        .unwrap();
    assert_eq!(taken().await, before / 2);
    // без канала и вместе с тестом режима нет
    for (body, channel) in [
        (now(), None),
        (
            EditorialGenerate {
                test: true,
                ..now()
            },
            Some(CHANNEL),
        ),
    ] {
        assert!(generate(&db, hidden, "admin", body, channel).await.is_err());
    }
    // автосбор того же дня выпускает своё
    schedule(&db, "hidden", "moderated").await;
    refresh(&db, CHANNELS, at(12)).await.unwrap();
    prepare(&db).await;
    let task = poll(&db).await.unwrap();
    assert_eq!(task.state, EditorialState::Reviewing);
    assert!(send(&db, req("reviewing", task.id, 1, 7)).await);

    // ожидающий выпуск можно опубликовать из админки, но один раз
    let post = whole_history(&db).await.unwrap().remove(0);
    assert!(post.publishable && post.id == task.id);
    publish(&db, "admin", hidden, task.id, 1).await.unwrap();
    assert_eq!(
        poll(&db).await.map(|t| t.state),
        Some(EditorialState::Publishing)
    );
    let err = publish(&db, "admin", hidden, task.id, 1).await.unwrap_err();
    assert_eq!(err.code(), "conflict");
}

/// Запас набирается до заданного числа и без решений владельца, а перефразированный повтор и прежняя статья отбрасываются.
#[sqlx::test]
async fn the_stock_fills_itself_and_remembers_old_topics(db: PgPool) {
    let ideas = r#"[{"question":"Опенинг: смотреть или мотать каждый раз?","angle":"Ритуал.","options":["Да","Нет"]},
{"question":"Дубляж или субтитры?","angle":"Комфорт.","options":["Дубляж","Субтитры"]},
{"question":"Перечитывать мангу после экранизации?","angle":"Память.","options":["Да","Нет"]}]"#;
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![reply(ideas)]);
    let llm = model(&db, &mock, "thoughts").await;
    sqlx::query("insert into hub.editorial_topics(question,angle,options,state) values('Опенинг: смотреть или мотать?','x','{Да,Нет}','rejected'),
        ('Филлеры нужны?','x','{Да,Нет}','proposed')")
        .execute(&db)
        .await
        .unwrap();
    let outlook = || async {
        let now = schedule_of(&db).await;
        let thoughts = |o: &&RubricOutlook| o.rubric == EditorialRubric::Thoughts;
        let o = now.outlook.iter().find(thoughts).unwrap();
        (o.stock, o.proposed)
    };
    assert_eq!(outlook().await, (Some(0), Some(1)));
    let mut plan = schedule_of(&db).await.plan;
    for r in &mut plan.rubrics {
        if r.rubric == EditorialRubric::Thoughts {
            (r.mode, r.topics_target, r.topics_auto) = (EditorialMode::Moderated, 4, true);
        }
    }
    save_schedule(&db, &llm, "admin", plan).await.unwrap();
    // ждавшая решения тема уже в запасе
    assert_eq!(outlook().await, (Some(1), Some(0)));
    let offline = research(&mock).await;
    replenish(&db, &llm, &offline).await.unwrap();
    assert!(mock.seen()[0].body.contains("Нужно тем: 3"));
    let list = topics(&db, EditorialRubric::Thoughts).await.unwrap();
    assert_eq!(
        list.iter()
            .map(|t| (t.question.as_str(), t.state.as_str()))
            .collect::<Vec<_>>(),
        [
            ("Филлеры нужны?", "approved"),
            ("Дубляж или субтитры?", "approved"),
            ("Перечитывать мангу после экранизации?", "approved")
        ]
    );
    // карточки на решение в чат не идут
    assert_eq!(events(&db, "editorial.topic").await, 0);
}

async fn schedule_of(db: &PgPool) -> ChannelSchedule {
    anime_publisher::services::editorial::schedule(
        db,
        &super::editorial::client(),
        EditorialChannel::Anime,
        None,
    )
    .await
    .unwrap()
}
