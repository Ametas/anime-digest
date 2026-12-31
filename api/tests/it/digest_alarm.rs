//! Когда просыпается утренний выпуск: опроса нет, поэтому каждое событие, от которого зависит пост, должно либо стоять в расписании
//! пробуждений, либо разбудить API само.
use super::channel_memory::{digest, morning};
use anime_api::services::{
    catalog::ingest::ingest_events,
    llm::{Llm, LlmConfig},
    providers::{ScheduleEvent, ScheduleKind, TimePrecision},
};
use anime_publisher::services::channel_digest::{
    self, DigestSettings, DigestTest, enqueue, refresh, save,
};
use chrono::{DateTime, Duration, Utc};
use sqlx::{PgPool, postgres::PgListener};

const CHANNEL: i64 = -123;

/// Московское время в день проверки. День давний: настоящее «сейчас» на результат не влияет.
fn at(time: &str) -> DateTime<Utc> {
    format!("2020-03-02T{time}:00+03:00").parse().unwrap()
}
async fn next(db: &PgPool, time: &str) -> String {
    let next = refresh(db, Some(CHANNEL), at(time), None).await.unwrap();
    (next + Duration::hours(3)).format("%H:%M").to_string()
}
async fn run(db: &PgPool, sql: &'static str) {
    sqlx::raw_sql(sql).execute(db).await.unwrap();
}
async fn title(db: &PgPool) -> i64 {
    let id = sqlx::query_scalar(
        "insert into catalog.titles(name_orig,release_status,shikimori_id,synced_at) values('Monster','ongoing',1,now()) returning id",
    )
    .fetch_one(db)
    .await
    .unwrap();
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,media_type,external_id) values($1,'anilibria','anime','7')")
        .bind(id)
        .execute(db)
        .await
        .unwrap();
    id
}

#[sqlx::test]
async fn the_digest_sleeps_exactly_until_its_next_event(db: PgPool) {
    save(&db, "test", DigestSettings { enabled: true })
        .await
        .unwrap();
    // до превью далеко: страховочная проверка, потом точное время превью, выхода и закрытия окна
    assert_eq!(next(&db, "07:00").await, "07:30");
    assert_eq!(next(&db, "08:25").await, "08:40");
    assert_eq!(next(&db, "08:40").await, "09:00");
    assert_eq!(next(&db, "09:45").await, "10:00");

    run(&db, "insert into hub.channel_digest(day,channel,state,author,caption) values('2020-03-02',-123,'waiting','Ая','Текст')").await;
    // ждём человека: до выхода делать нечего
    assert_eq!(next(&db, "08:45").await, "09:00");
    run(&db, "update hub.channel_digest set state='approved'").await;
    assert_eq!(next(&db, "08:45").await, "09:00");
    // пора публиковать: ждём бота, а после отказа Telegram — срок повтора
    assert_eq!(next(&db, "09:00").await, "09:05");
    run(
        &db,
        "update hub.channel_digest set attempts=1,retry_at='2020-03-02 09:02+03'",
    )
    .await;
    assert_eq!(next(&db, "09:00").await, "09:02");

    // пост вышел: просыпаемся минута в минуту к каждому эфиру; серия без точного времени и озвучка сроков не задают
    let title = title(&db).await;
    for (episode, kind, precision, time) in [
        (1, "air_jp", "day", "15:40"),
        (2, "dub_ru", "exact", "15:45"),
        (3, "air_jp", "exact", "15:54"),
        (4, "air_jp", "exact", "16:00"),
    ] {
        sqlx::query("insert into catalog.schedule_events(title_id,provider,episode,kind,precision,at) values($1,'shikimori',$2,$3,$4,$5)")
            .bind(title)
            .bind(episode)
            .bind(kind)
            .bind(precision)
            .bind(at(time))
            .execute(&db)
            .await
            .unwrap();
    }
    assert_eq!(next(&db, "15:30").await, "16:00", "пост ещё не вышел");
    run(&db, "update hub.channel_digest set state='published',message_id=42,attempts=0,retry_at=null where channel=-123").await;
    assert_eq!(next(&db, "15:30").await, "15:54");
    assert_eq!(next(&db, "15:54").await, "16:00");
    assert_eq!(next(&db, "16:00").await, "16:30");
}

#[sqlx::test]
async fn a_lost_operation_and_a_stuck_preparation_are_picked_up(db: PgPool) {
    let test = DigestTest {
        day: None,
        author: None,
    };
    enqueue(&db, "test", test).await.unwrap();
    // тест не привязан ни к каналу, ни к включённому расписанию
    let wait = async || refresh(&db, None, Utc::now(), None).await.unwrap() - Utc::now();
    assert!(wait().await <= Duration::minutes(5));
    run(&db, "update hub.channel_digest set state='preparing', started_at=now()-interval '7 minutes', revision=1").await;
    assert!(wait().await <= Duration::minutes(5));
    crate::common::prepare_digest(&db).await;
    let (state, revision): (String, i64) =
        sqlx::query_as("select state,revision from hub.channel_digest")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!((state.as_str(), revision), ("ready", 2));
    run(&db, "update hub.channel_digest set state='tested'").await;
    assert!(wait().await > Duration::minutes(29));
}

/// Разбудили ли API с прошлой проверки.
async fn woken(listener: &mut PgListener) -> bool {
    let wait = std::time::Duration::from_millis(400);
    let mut any = false;
    while tokio::time::timeout(wait, listener.recv()).await.is_ok() {
        any = true;
    }
    any
}

#[sqlx::test]
async fn changes_of_todays_schedule_and_bot_reports_wake_the_api(db: PgPool) {
    let id = morning(&db).await;
    title(&db).await;
    let mut listener = PgListener::connect_with(&db).await.unwrap();
    listener.listen("channel_digest").await.unwrap();

    let noon = (Utc::now() + Duration::hours(3))
        .date_naive()
        .and_hms_opt(9, 0, 0)
        .unwrap()
        .and_utc();
    let dub = async |episode: f64, days: i64| {
        let event = ScheduleEvent {
            provider: "anilibria".into(),
            external_id: "7".into(),
            kind: ScheduleKind::DubRu,
            episode,
            at: noon + Duration::days(days),
            precision: TimePrecision::Exact,
        };
        ingest_events(&db, &[event]).await.unwrap()
    };
    assert_eq!(dub(1.0, 0).await, 1);
    assert!(woken(&mut listener).await, "новая озвучка");
    assert_eq!(dub(1.0, 0).await, 0);
    assert!(!woken(&mut listener).await, "ничего не изменилось");
    assert_eq!(dub(2.0, 1).await, 1);
    assert!(!woken(&mut listener).await, "завтрашняя серия");
    assert_eq!(dub(1.0, 2).await, 1);
    assert!(woken(&mut listener).await, "серию перенесли с сегодня");

    // бот забрал задание и отчитался — срок следующей проверки другой; пустой опрос не будит
    let (_, task) = digest(&db, "poll", 0, 0, false, "08:45").await;
    assert_eq!(task.unwrap().state, "reviewing");
    assert!(woken(&mut listener).await);
    assert!(
        digest(&db, "poll", 0, 0, false, "08:45").await.1.is_none() && !woken(&mut listener).await
    );
    assert!(digest(&db, "reviewing", id, 50, false, "08:46").await.0);
    assert!(woken(&mut listener).await);
}

/// Настоящий цикл без единого сигнала: просыпается к сроку сам, а не к страховочной проверке.
#[sqlx::test]
async fn the_loop_wakes_up_by_itself_when_the_time_comes(db: PgPool) {
    run(
        &db,
        "insert into hub.channel_digest(day,state,author,caption,markdown,cover,attempts,retry_at)
        values('2020-03-02','ready','Ая','Текст','Текст','x',1,now()+interval '3 seconds')",
    )
    .await;
    let sent = async || {
        sqlx::query_scalar::<_, i64>("select count(*) from hub.outbox where topic='digest.ready'")
            .fetch_one(&db)
            .await
            .unwrap()
    };
    let llm = Llm::new(LlmConfig::from_vars(&|_| None).unwrap());
    let task = tokio::spawn(channel_digest::run(db.clone(), llm, None, None));
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert_eq!(sent().await, 0, "срок повтора ещё не наступил");
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    assert_eq!(sent().await, 1);
    task.abort();
}
