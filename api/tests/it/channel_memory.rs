//! Память редакции и повторы утреннего дайджеста.
use super::{
    editorial::{CHANNEL, notices, poll, req, send},
    editorial_rubrics::{model, reply},
};
use crate::common::{COVER, mock::Mock};
use anime_publisher::services::{
    channel_digest::{self, DigestRequest, DigestSettings, DigestTask},
    editorial::*,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use sqlx::PgPool;

fn today() -> NaiveDate {
    (Utc::now() + Duration::hours(3)).date_naive()
}
/// Опубликованный пост рубрики: сколько дней назад, автор, текст и сообщение.
pub async fn published(
    db: &PgPool,
    days: i32,
    author: &str,
    text: &str,
    message: i32,
    echo: Option<serde_json::Value>,
) {
    sqlx::query(
        "with p as (insert into hub.editorial_posts(rubric,day,channel,facts) values('news',$1::date-$2,$3,'{}') returning id)
        insert into hub.editorial_versions(id,revision,state,author,prompt,caption,message_id,started_at,echo)
        select id,1,'published',$4,'',$5,$6,now()-make_interval(days=>$2),$7 from p",
    )
    .bind(today())
    .bind(days)
    .bind(CHANNEL)
    .bind(author)
    .bind(text)
    .bind(message)
    .bind(echo)
    .execute(db)
    .await
    .unwrap();
}
/// Собирает «Мысли вслух» от лица Рэй с заданным ответом модели.
pub async fn think(db: &PgPool, text: &str) -> (EditorialTask, String) {
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![reply(text)]);
    let llm = model(db, &mock, "thoughts").await;
    sqlx::query("update hub.editorial_rubrics set author='Рэй' where code='thoughts'")
        .execute(db)
        .await
        .unwrap();
    sqlx::query("delete from hub.editorial_posts p where not exists(select from hub.editorial_versions v where v.id=p.id)")
        .execute(db)
        .await
        .unwrap();
    sqlx::query("insert into hub.editorial_topics(question,angle,options,state) values(md5(random()::text),'Спор','{Да,Нет}','approved')")
        .execute(db)
        .await
        .unwrap();
    let body = EditorialGenerate {
        test: true,
        day: None,
        now: false,
    };
    generate(db, EditorialRubric::Thoughts, "admin", body, Some(CHANNEL))
        .await
        .unwrap();
    assert!(prepare_one(db, &llm, COVER, None, None).await.unwrap());
    let body = mock.seen().last().unwrap().body.clone();
    let task = poll(db)
        .await
        .unwrap_or_else(|| panic!("no task for {text}"));
    (task, body)
}
pub const PLAIN: &str = "Коротко: я сравнила оба подхода и составила таблицу. Победителя в ней нет, есть только привычка и немного упрямства.";
pub const TEASE: &str = "Коротко: Кай вчера пообещал посмотреть всё залпом. Восклицательных знаков было больше, чем плана. Я составила план за него, пусть попробует.";

#[sqlx::test]
async fn a_colleague_is_teased_and_the_moderator_sees_the_original(db: PgPool) {
    published(&db, 1, "Кай", "Второй сезон! Смотрю всё залпом!", 41, None).await;
    published(&db, 2, "Рэй", "Мой собственный пост.", 40, None).await;
    let (task, asked) = think(&db, TEASE).await;
    // модель знает, кто, когда и что писал, и как Рэй относится к Каю
    assert!(
        asked.contains("Вчера Кай писал в рубрике") && asked.contains("Смотрю всё залпом!"),
        "{asked}"
    );
    assert!(asked.contains("красной ручкой") && !asked.contains("Мой собственный пост"));
    let note = task.evidence.unwrap();
    assert!(note.contains("Ответ коллеге: Кай, «Новости»"), "{note}");
    assert_eq!(task.reply_to, None);
    // не к месту — пост выходит без ответа и без справки
    assert_eq!(think(&db, PLAIN).await.0.evidence, None);
}

#[sqlx::test]
async fn answers_do_not_repeat_and_a_teased_mascot_answers_first(db: PgPool) {
    let echo = |to: &str, message: i32| {
        Some(
            serde_json::json!({"author":to,"message_id":message,"topic":"Новости","day":today(),"text":"","about_me":false}),
        )
    };
    published(
        &db,
        3,
        "Ая",
        "Рэй опять считает минуты.",
        50,
        echo("rei", 49),
    )
    .await;
    published(&db, 1, "Кай", "Свежий пост Кая.", 52, None).await;
    let (_, asked) = think(&db, PLAIN).await;
    assert!(
        asked.contains("Рэй опять считает минуты") && asked.contains("тебя задели"),
        "{asked}"
    );
    assert!(!asked.contains("Свежий пост Кая"));
    // последний пост канала уже был ответом: подряд не отвечаем
    published(&db, 0, "Юки", "Кай, тише.", 53, echo("kai", 52)).await;
    let (_, asked) = think(&db, PLAIN).await;
    assert!(!asked.contains("Память редакции"), "{asked}");
}

#[sqlx::test]
async fn a_made_up_colleague_is_refused(db: PgPool) {
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![reply(TEASE)]);
    let llm = model(&db, &mock, "thoughts").await;
    sqlx::query("update hub.editorial_rubrics set author='Рэй' where code='thoughts'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("insert into hub.editorial_topics(question,angle,options,state) values('Залпом или по серии?','Спор','{Да,Нет}','approved')")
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
    assert!(prepare_one(&db, &llm, COVER, None, None).await.unwrap());
    // Кай ничего не писал: две попытки, и выпуск не собирается
    assert_eq!(mock.seen().len(), 2);
    assert!(poll(&db).await.is_none());
    assert_eq!(notices(&db).await, ["voice"]);
}

#[sqlx::test]
async fn a_live_answer_is_published_as_a_reply(db: PgPool) {
    published(&db, 1, "Кай", "Смотрю всё залпом!", 41, None).await;
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![reply(TEASE)]);
    let llm = model(&db, &mock, "thoughts").await;
    sqlx::query("update hub.editorial_rubrics set author='Рэй' where code='thoughts'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("insert into hub.editorial_topics(question,angle,options,state) values('Залпом или по серии?','Спор','{Да,Нет}','approved')")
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
    assert!(prepare_one(&db, &llm, COVER, None, None).await.unwrap());
    let t = poll(&db).await.unwrap();
    assert!(send(&db, req("reviewing", t.id, 1, 7)).await);
    assert!(send(&db, req("publish", t.id, 1, 7)).await);
    let t = poll(&db).await.unwrap();
    assert_eq!((t.reply_to, t.evidence), (Some(41), None));
}

// ---- утренний дайджест ----

pub fn clock(time: &str) -> DateTime<Utc> {
    format!("{}T{time}:00+03:00", today()).parse().unwrap()
}
/// Готовый к проверке утренний выпуск на сегодня.
pub async fn morning(db: &PgPool) -> i64 {
    channel_digest::save(db, "test", DigestSettings { enabled: true })
        .await
        .unwrap();
    sqlx::query_scalar(
        "insert into hub.channel_digest(day,channel,state,author,caption,markdown,cover,previous_id)
        values($1,$2,'ready','Ая','Текст','Текст','x',31) returning id",
    )
    .bind(today())
    .bind(CHANNEL)
    .fetch_one(db)
    .await
    .unwrap()
}
pub async fn digest(
    db: &PgPool,
    action: &str,
    id: i64,
    message_id: i32,
    refused: bool,
    time: &str,
) -> (bool, Option<DigestTask>) {
    let r = DigestRequest {
        action: action.into(),
        channel: CHANNEL,
        id,
        message_id,
        refused,
    };
    let reply = channel_digest::exchange_at(db, r, clock(time))
        .await
        .unwrap();
    (reply.accepted, reply.task)
}
pub async fn state(db: &PgPool, id: i64) -> String {
    sqlx::query_scalar("select state from hub.channel_digest where id=$1")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
}
/// Бот берёт задание и не справляется с ним; срок следующей попытки наступает сразу.
async fn fails(db: &PgPool, id: i64, action: &str, refused: bool, time: &str) {
    let task = digest(db, "poll", 0, 0, false, time)
        .await
        .1
        .unwrap_or_else(|| panic!("{action}"));
    assert_eq!(task.state, action);
    assert!(digest(db, action, id, 0, refused, time).await.0);
    assert!(
        digest(db, "poll", 0, 0, false, time).await.1.is_none(),
        "{action}: пауза до повтора"
    );
    sqlx::query("update hub.channel_digest set retry_at=now() where retry_at is not null")
        .execute(db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn the_morning_digest_survives_failures_on_every_step(db: PgPool) {
    let id = morning(&db).await;
    fails(&db, id, "reviewing", false, "08:45").await;
    let task = digest(&db, "poll", 0, 0, false, "08:46").await.1.unwrap();
    // обложка после неудачи на месте
    assert!(task.cover_base64.is_some_and(|c| !c.is_empty()));
    assert!(digest(&db, "reviewing", id, 7, false, "08:46").await.0);
    assert!(digest(&db, "approve", id, 0, false, "08:50").await.0);
    // явный отказ публикацию не отменяет
    fails(&db, id, "publishing", true, "09:01").await;
    assert_eq!(
        digest(&db, "poll", 0, 0, false, "09:03")
            .await
            .1
            .unwrap()
            .state,
        "publishing"
    );
    assert!(digest(&db, "publishing", id, 42, false, "09:03").await.0);
    fails(&db, id, "pinning", true, "09:04").await;
    let task = digest(&db, "poll", 0, 0, false, "09:06").await.1.unwrap();
    assert_eq!((task.state.as_str(), task.message_id), ("pinning", 42));
    assert!(digest(&db, "pinning", id, 42, false, "09:06").await.0);
    // прежний закреп снять не вышло пять раз: выпуск всё равно считается вышедшим
    for _ in 0..5 {
        fails(&db, id, "unpinning", true, "09:10").await;
    }
    assert_eq!(state(&db, id).await, "published");
    assert_eq!(notices(&db).await, ["digest_unpin"]);
}

#[sqlx::test]
async fn an_unconfirmed_morning_publication_is_not_repeated(db: PgPool) {
    let id = morning(&db).await;
    digest(&db, "poll", 0, 0, false, "08:45").await;
    assert!(digest(&db, "reviewing", id, 7, false, "08:45").await.0);
    assert!(digest(&db, "approve", id, 0, false, "08:50").await.0);
    digest(&db, "poll", 0, 0, false, "09:01").await;
    assert_eq!(state(&db, id).await, "publishing");
    // бот пропал: ответа нет дольше пяти минут
    sqlx::query("update hub.channel_digest set checked_at=now()-interval '6 minutes'")
        .execute(&db)
        .await
        .unwrap();
    channel_digest::refresh(&db, Some(CHANNEL), clock("09:08"), None)
        .await
        .unwrap();
    assert_eq!(state(&db, id).await, "uncertain");
    assert!(digest(&db, "poll", 0, 0, false, "09:09").await.1.is_none());
    assert_eq!(notices(&db).await, ["digest_unconfirmed"]);
}

#[sqlx::test]
async fn an_unapproved_morning_digest_expires_with_a_notice(db: PgPool) {
    let id = morning(&db).await;
    digest(&db, "poll", 0, 0, false, "08:45").await;
    assert!(digest(&db, "reviewing", id, 7, false, "08:45").await.0);
    channel_digest::refresh(&db, Some(CHANNEL), clock("09:59"), None)
        .await
        .unwrap();
    assert_eq!(state(&db, id).await, "waiting");
    for _ in 0..2 {
        channel_digest::refresh(&db, Some(CHANNEL), clock("10:00"), None)
            .await
            .unwrap();
    }
    assert_eq!(state(&db, id).await, "expired");
    assert_eq!(notices(&db).await, ["digest_expired"]);
}

#[sqlx::test]
async fn the_morning_digest_answers_yesterdays_author(db: PgPool) {
    let id = morning(&db).await;
    sqlx::query(
        "update hub.channel_digest set state='queued',draft_rows='[]',author='Рэй' where id=$1",
    )
    .bind(id)
    .execute(&db)
    .await
    .unwrap();
    published(&db, 1, "Кай", "Смотрю всё залпом!", 41, None).await;
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![reply(
            "Кай обещал справиться со всем за вечер. Расписание с ним не согласно.",
        )],
    );
    let llm = model(&db, &mock, "news").await;
    // обложка не собралась: выпуск возвращается в очередь, а не пропадает
    assert!(
        channel_digest::prepare_one(&db, &llm, "missing-cover", None)
            .await
            .unwrap()
    );
    assert_eq!(state(&db, id).await, "queued");
    assert!(
        !channel_digest::prepare_one(&db, &llm, COVER, None)
            .await
            .unwrap()
    );
    sqlx::query("update hub.channel_digest set retry_at=now()")
        .execute(&db)
        .await
        .unwrap();
    assert!(
        channel_digest::prepare_one(&db, &llm, COVER, None)
            .await
            .unwrap()
    );
    assert!(mock.seen().last().unwrap().body.contains("Вчера Кай писал"));
    digest(&db, "poll", 0, 0, false, "08:45").await;
    assert!(digest(&db, "reviewing", id, 7, false, "08:45").await.0);
    assert!(digest(&db, "approve", id, 0, false, "08:50").await.0);
    let task = digest(&db, "poll", 0, 0, false, "09:01").await.1.unwrap();
    assert_eq!(task.state, "publishing");
    // в канале дайджест сам по себе, не реплаем, но память знает, что Каю ответили
    let answered: Option<i32> =
        sqlx::query_scalar("select (echo->>'message_id')::int from hub.channel_digest where id=$1")
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(answered, Some(41));
}

/// Дайджест вне расписания: расписание выключено, вечер, одобрения нет. На день он по-прежнему один.
#[sqlx::test]
async fn the_morning_digest_can_be_published_off_schedule(db: PgPool) {
    let publish = || async {
        let body = channel_digest::DigestPublish { author: None };
        channel_digest::publish(&db, "admin", body, Some(CHANNEL))
            .await
            .map_err(|e| e.code().to_owned())
    };
    assert_eq!(publish().await, Err("conflict".into()), "серий сегодня нет");
    sqlx::query(
        "with t as (insert into catalog.titles(name_orig,release_status,shikimori_id,synced_at) values('Show','ongoing',1,now()) returning id)
        insert into catalog.schedule_events(title_id,provider,kind,episode,at) select id,'shikimori','air_jp',1,
            ((now() at time zone 'Europe/Moscow')::date+time '12:00') at time zone 'Europe/Moscow' from t",
    )
    .execute(&db)
    .await
    .unwrap();
    // истёкший утром выпуск собирается заново
    let id = morning(&db).await;
    channel_digest::save(&db, "test", DigestSettings { enabled: false })
        .await
        .unwrap();
    sqlx::query("update hub.channel_digest set state='expired',cover=null")
        .execute(&db)
        .await
        .unwrap();
    publish().await.unwrap();
    channel_digest::refresh(&db, Some(CHANNEL), clock("21:00"), None)
        .await
        .unwrap();
    crate::common::prepare_digest(&db).await;
    assert_eq!(state(&db, id).await, "approved");
    for (action, message) in [("publishing", 77), ("pinning", 77), ("unpinning", 31)] {
        let task = digest(&db, "poll", 0, 0, false, "21:05").await.1.unwrap();
        assert_eq!(task.state, action);
        assert!(digest(&db, action, id, message, false, "21:05").await.0);
    }
    assert_eq!(state(&db, id).await, "published");
    assert_eq!(publish().await, Err("conflict".into()));

    // вышедший пост правится на месте, хотя расписание выключено и уже вечер
    let update = |rewrite| {
        let db = &db;
        async move {
            let body = channel_digest::DigestUpdate { rewrite };
            channel_digest::update(db, "admin", body, Some(CHANNEL), None)
                .await
                .map_err(|e| e.code().to_owned())
        }
    };
    assert_eq!(update(false).await, Err("conflict".into()), "всё то же");
    sqlx::query("update catalog.titles set name_orig='Renamed show'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("update hub.channel_digest set remark='Прежняя реплика'")
        .execute(&db)
        .await
        .unwrap();
    for rewrite in [false, true] {
        update(rewrite).await.unwrap();
        // пока готовится правка, второй пост выпустить нельзя
        assert_eq!(publish().await, Err("conflict".into()));
        if rewrite {
            crate::common::prepare_digest(&db).await;
        }
        let task = digest(&db, "poll", 0, 0, false, "21:10").await.1.unwrap();
        assert_eq!((task.state.as_str(), task.message_id), ("editing", 77));
        let text = task.markdown.unwrap();
        // модели нет: остаётся прежняя реплика, а не запасная
        assert!(
            text.contains("Renamed show") && text.contains("Прежняя реплика"),
            "{text}"
        );
        assert!(digest(&db, "editing", id, 77, false, "21:10").await.0);
        assert_eq!(state(&db, id).await, "published");
    }
}
