//! Недельный план канала: когда и какие рубрики выходят. Экран правит его целиком, поэтому сохраняется он одной операцией.
use super::*;

/// Границы времени выхода рубрик, минуты от полуночи по Москве.
const RUBRIC_TIME: std::ops::RangeInclusive<i16> = 540..=1380;
const DIGEST_TIME: std::ops::RangeInclusive<i16> = 360..=720;

/// Норма из контент-плана (`docs/channel-editorial-design.md`): 17–18 публикаций в неделю вместе с дайджестом, до трёх в день.
const WEEK_LOAD: i16 = 18;
const DAY_LOAD: i16 = 3;

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SchedulePlan {
    pub digest: DigestPlan,
    /// Пауза всего канала до этого дня включительно: новые выпуски не собираются.
    pub paused_until: Option<NaiveDate>,
    pub rubrics: Vec<RubricPlan>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DigestPlan {
    pub mode: EditorialMode,
    /// Время выхода, минуты от полуночи по Москве.
    pub publish_minute: i16,
}

#[derive(Serialize, Deserialize, FromRow, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RubricPlan {
    pub rubric: EditorialRubric,
    pub mode: EditorialMode,
    /// Дни выхода по ISO: 1 — понедельник; пусто — в неделе рубрики нет.
    pub weekdays: Vec<i16>,
    pub publish_minute: i16,
    pub author: Option<String>,
    pub model: Option<String>,
}

/// Что полезно знать о рубрике, планируя неделю.
#[derive(Serialize, ToSchema)]
pub struct RubricOutlook {
    pub rubric: EditorialRubric,
    /// Без модели выпуск не соберётся: запасного текста нет.
    pub needs_model: bool,
    /// Одобренных тем в запасе; пусто — рубрике темы не нужны.
    pub stock: Option<i64>,
    /// Состояние сегодняшнего выпуска.
    pub today: Option<EditorialState>,
    pub standard_weekdays: Vec<i16>,
    pub standard_minute: i16,
}

#[derive(Serialize, ToSchema)]
pub struct ChannelSchedule {
    pub plan: SchedulePlan,
    pub outlook: Vec<RubricOutlook>,
    /// Сегодня по Москве.
    pub today: NaiveDate,
    /// Сколько публикаций не утомляет подписчиков: за день и за неделю.
    pub day_load: i16,
    pub week_load: i16,
    /// Уже вышло на этой неделе по дням с понедельника, вместе с постами вне расписания.
    pub published: Vec<i64>,
    pub models: Vec<String>,
    pub authors: Vec<String>,
}

pub async fn schedule(
    db: &PgPool,
    llm: &Llm,
    channel: Option<i64>,
) -> Result<ChannelSchedule, ApiError> {
    let (enabled, auto, publish_minute, paused_until, today): (
        bool,
        bool,
        i16,
        Option<NaiveDate>,
        NaiveDate,
    ) = sqlx::query_as(
        "select enabled,auto,publish_minute,paused_until,(now() at time zone 'Europe/Moscow')::date from hub.digest_settings",
    )
    .fetch_one(db)
    .await?;
    let mut rubrics: Vec<RubricPlan> = sqlx::query_as(
        "select code as rubric,mode,weekdays,publish_minute,author,model from hub.editorial_rubrics where code=any($1)",
    )
    .bind(planned().map(|r| r.code()).collect::<Vec<_>>())
    .fetch_all(db)
    .await?;
    rubrics.sort_by_key(|r| (r.publish_minute, r.rubric.code()));
    let states: Vec<(EditorialRubric, EditorialState)> = sqlx::query_as(
        "select distinct on (p.rubric) p.rubric,v.state from hub.editorial_versions v join hub.editorial_posts p using(id)
        where p.day=$1 and p.channel is not null and not p.forced order by p.rubric,v.created_at desc,v.revision desc",
    )
    .bind(today)
    .fetch_all(db)
    .await?;
    let stock: Vec<(EditorialRubric, i64)> = sqlx::query_as(
        "select rubric,count(*) from hub.editorial_topics where state='approved' and post_id is null group by rubric",
    )
    .fetch_all(db)
    .await?;
    let published: Vec<i64> = sqlx::query_scalar(
        "select count(c.message_id) from generate_series(date_trunc('week',$1::date),date_trunc('week',$1::date)+interval '6 days',interval '1 day') day
        left join hub.channel_posts c on c.channel=$2 and c.deleted_at is null and (c.posted_at at time zone 'Europe/Moscow')::date=day::date
        group by day order by day",
    )
    .bind(today)
    .bind(channel)
    .fetch_all(db)
    .await?;
    let find = |list: &[(EditorialRubric, i64)], r| list.iter().find(|x| x.0 == r).map(|x| x.1);
    let outlook = planned()
        .map(|rubric| {
            let (days, minute) = rubric.standard();
            RubricOutlook {
                rubric,
                needs_model: rubric.written(),
                stock: rubric
                    .themed()
                    .then(|| find(&stock, rubric).unwrap_or_default()),
                today: states.iter().find(|s| s.0 == rubric).map(|s| s.1),
                standard_weekdays: days.to_vec(),
                standard_minute: minute,
            }
        })
        .collect();
    Ok(ChannelSchedule {
        plan: SchedulePlan {
            digest: DigestPlan {
                mode: match (enabled, auto) {
                    (false, _) => EditorialMode::Manual,
                    (true, false) => EditorialMode::Moderated,
                    (true, true) => EditorialMode::Auto,
                },
                publish_minute,
            },
            paused_until,
            rubrics,
        },
        outlook,
        today,
        day_load: DAY_LOAD,
        week_load: WEEK_LOAD,
        published,
        models: models(db, llm).await?,
        authors: authors(),
    })
}

/// Рубрики недели: «Свой пост» выходит, когда его написали.
fn planned() -> impl Iterator<Item = EditorialRubric> {
    EditorialRubric::ALL
        .iter()
        .copied()
        .filter(|r| *r != EditorialRubric::Note)
}

pub(super) fn valid_time(minute: i16) -> bool {
    RUBRIC_TIME.contains(&minute)
}

/// Дни по порядку без повторов; `None` — такого дня нет.
pub(super) fn valid_days(mut days: Vec<i16>) -> Option<Vec<i16>> {
    days.sort_unstable();
    days.dedup();
    days.iter().all(|d| (1..=7).contains(d)).then_some(days)
}

pub async fn save_schedule(
    db: &PgPool,
    llm: &Llm,
    actor: &str,
    mut plan: SchedulePlan,
) -> Result<(), ApiError> {
    let bad = || ApiError::invalid("invalid channel schedule");
    if !DIGEST_TIME.contains(&plan.digest.publish_minute) {
        return Err(bad());
    }
    let mut seen = Vec::new();
    for r in &mut plan.rubrics {
        if r.rubric == EditorialRubric::Note
            || seen.contains(&r.rubric)
            || !valid_time(r.publish_minute)
        {
            return Err(bad());
        }
        seen.push(r.rubric);
        r.weekdays = valid_days(std::mem::take(&mut r.weekdays)).ok_or_else(bad)?;
        known_author(r.author.as_deref())?;
    }
    known_models(db, llm, plan.rubrics.iter().map(|r| r.model.as_deref())).await?;
    let mut tx = db.begin().await?;
    sqlx::query(
        "update hub.digest_settings set enabled=$1,auto=$2,publish_minute=$3,paused_until=$4",
    )
    .bind(plan.digest.mode != EditorialMode::Manual)
    .bind(plan.digest.mode == EditorialMode::Auto)
    .bind(plan.digest.publish_minute)
    .bind(plan.paused_until)
    .execute(&mut *tx)
    .await?;
    for r in &plan.rubrics {
        sqlx::query(
            "update hub.editorial_rubrics set mode=$2,weekdays=$3,publish_minute=$4,author=$5,model=$6,checked_at=null where code=$1",
        )
        .bind(r.rubric)
        .bind(r.mode)
        .bind(&r.weekdays)
        .bind(r.publish_minute)
        .bind(&r.author)
        .bind(&r.model)
        .execute(&mut *tx)
        .await?;
    }
    events::audit(
        &mut tx,
        "admin",
        actor,
        "channel.schedule",
        "channel",
        "schedule",
        None,
        Some(serde_json::json!(plan)),
    )
    .await?;
    wake(&mut tx).await?;
    sqlx::query("select pg_notify('channel_digest','')")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
