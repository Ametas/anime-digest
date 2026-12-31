//! Недельный план канала: сохранение целиком, время выхода, пауза и дайджест без одобрения.
use super::{
    channel_memory::{clock, digest, morning, state},
    editorial::{CHANNEL, CHANNELS, client, notices, poll, prepare, req, send},
    editorial_rubrics::{at, shelf},
};
use anime_publisher::services::{channel_digest, editorial::*};
use chrono::{Datelike, Duration, Utc};
use sqlx::PgPool;

fn today() -> chrono::NaiveDate {
    (Utc::now() + Duration::hours(3)).date_naive()
}
async fn plan(db: &PgPool) -> ChannelSchedule {
    schedule(db, &client(), EditorialChannel::Anime, Some(CHANNEL))
        .await
        .unwrap()
}
async fn store(db: &PgPool, plan: SchedulePlan) -> Result<(), String> {
    save_schedule(db, &client(), "admin", plan)
        .await
        .map_err(|e| e.code().to_owned())
}
/// План, где сегодня по расписанию выходит только «За пределами популярного» в `minute`.
async fn only_hidden(db: &PgPool, minute: i16) -> SchedulePlan {
    let mut plan = plan(db).await.plan;
    for r in &mut plan.rubrics {
        r.weekdays.clear();
        if r.rubric == EditorialRubric::Hidden {
            r.mode = EditorialMode::Moderated;
            r.publish_minute = minute;
            // повтор и порядок приводятся к норме
            let day = today().weekday().number_from_monday() as i16;
            r.weekdays = vec![day, day];
        }
    }
    plan
}

#[sqlx::test]
async fn the_plan_starts_as_the_standard_one_and_refuses_nonsense(db: PgPool) {
    let now = plan(&db).await;
    assert_eq!(now.plan.rubrics.len(), 9);
    assert_eq!(now.published, [0; 7]);
    for r in &now.plan.rubrics {
        let o = now.outlook.iter().find(|o| o.rubric == r.rubric).unwrap();
        assert_eq!(
            (&r.weekdays, r.publish_minute),
            (&o.standard_weekdays, o.standard_minute),
            "{:?}",
            r.rubric
        );
        assert_eq!(
            o.stock.is_some(),
            o.needs_model
                && o.rubric != EditorialRubric::Recap
                && o.rubric != EditorialRubric::News
        );
    }
    type Spoil = fn(&mut SchedulePlan);
    let spoils: [Spoil; 7] = [
        |p| p.rubrics[0].topics_target = 11,
        |p| p.digest.as_mut().unwrap().publish_minute = 900,
        |p| p.rubrics[0].publish_minute = 100,
        |p| p.rubrics[0].weekdays = vec![8],
        |p| p.rubrics[0].author = Some("Никто".into()),
        |p| p.rubrics[0].model = Some("missing".into()),
        |p| p.rubrics[0].rubric = p.rubrics[1].rubric,
    ];
    for spoil in spoils {
        let mut bad = plan(&db).await.plan;
        spoil(&mut bad);
        assert_eq!(store(&db, bad).await, Err("invalid_payload".into()));
    }
}

#[sqlx::test]
async fn a_rubric_comes_out_at_the_chosen_time(db: PgPool) {
    shelf(&db, "action", 200..210, 7.5, 1000).await;
    // выход в 10:30: материал ищем с восьми, раньше не начинаем
    let mut wanted = only_hidden(&db, 630).await;
    wanted.paused_until = Some(today());
    store(&db, wanted).await.unwrap();
    // на паузе ничего не собирается
    refresh(&db, CHANNELS, at(9)).await.unwrap();
    assert!(whole_history(&db).await.unwrap().is_empty());
    store(&db, only_hidden(&db, 630).await).await.unwrap();
    let mut resumed = plan(&db).await.plan;
    resumed.paused_until = Some(today() - Duration::days(1));
    store(&db, resumed).await.unwrap();
    refresh(&db, CHANNELS, at(8) - Duration::minutes(1))
        .await
        .unwrap();
    assert!(whole_history(&db).await.unwrap().is_empty());
    refresh(&db, CHANNELS, at(8)).await.unwrap();
    prepare(&db).await;
    let task = poll(&db).await.unwrap();
    assert!(send(&db, req("reviewing", task.id, 1, 7)).await);
    assert!(send(&db, req("approve", task.id, 1, 7)).await);
    refresh(&db, CHANNELS, at(10) + Duration::minutes(29))
        .await
        .unwrap();
    assert!(poll(&db).await.is_none());
    refresh(&db, CHANNELS, at(10) + Duration::minutes(30))
        .await
        .unwrap();
    let task = poll(&db).await.unwrap();
    assert_eq!(task.state, EditorialState::Publishing);
    assert!(send(&db, req("publishing", task.id, 1, 70)).await);
    let now = plan(&db).await;
    let hidden = |o: &&RubricOutlook| o.rubric == EditorialRubric::Hidden;
    assert_eq!(
        now.outlook.iter().find(hidden).unwrap().today,
        Some(EditorialState::Published)
    );
    let day = today().weekday().num_days_from_monday() as usize;
    assert_eq!((now.published[day], now.published.iter().sum()), (1, 1i64));
}

/// Дайджест без одобрения и в другое время; до выхода его ещё можно отклонить.
#[sqlx::test]
async fn the_digest_follows_its_own_time_and_mode(db: PgPool) {
    let id = morning(&db).await;
    let mut wanted = plan(&db).await.plan;
    assert_eq!(
        wanted.digest.as_ref().unwrap().mode,
        EditorialMode::Moderated
    );
    wanted.digest.as_mut().unwrap().mode = EditorialMode::Auto;
    wanted.digest.as_mut().unwrap().publish_minute = 11 * 60;
    store(&db, wanted).await.unwrap();
    assert!(digest(&db, "poll", 0, 0, false, "10:39").await.1.is_none());
    let task = digest(&db, "poll", 0, 0, false, "10:40").await.1.unwrap();
    assert_eq!(task.state, "reviewing");
    assert!(digest(&db, "reviewing", id, 7, false, "10:40").await.0);
    assert_eq!(state(&db, id).await, "approved");
    assert_eq!(notices(&db).await, ["digest_auto"]);
    assert!(digest(&db, "poll", 0, 0, false, "10:59").await.1.is_none());
    // закрывается через час после выхода, а не в десять
    channel_digest::refresh(&db, Some(CHANNEL), clock("11:59"), None)
        .await
        .unwrap();
    assert_eq!(state(&db, id).await, "approved");
    assert_eq!(
        digest(&db, "poll", 0, 0, false, "11:00")
            .await
            .1
            .unwrap()
            .state,
        "publishing"
    );
    sqlx::query("update hub.channel_digest set state='approved'")
        .execute(&db)
        .await
        .unwrap();
    assert!(digest(&db, "reject", id, 0, false, "11:01").await.0);
    assert_eq!(state(&db, id).await, "rejected");
}
