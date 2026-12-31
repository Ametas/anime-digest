//! Недельный план канала: когда и какие рубрики выходят. Экран правит его целиком, поэтому сохраняется он одной операцией.
use super::ChannelRules;
use super::*;
use crate::services::{channel_digest, channel_reaction::Reactions};

/// Границы времени выхода рубрик, минуты от полуночи по Москве.
const RUBRIC_TIME: std::ops::RangeInclusive<i16> = 540..=1380;
const DIGEST_TIME: std::ops::RangeInclusive<i16> = 360..=720;

/// Норма из контент-плана (`docs/channel-editorial-design.md`): 17–18 публикаций в неделю вместе с дайджестом, до трёх в день.
const WEEK_LOAD: i16 = 18;
const DAY_LOAD: i16 = 3;

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SchedulePlan {
    /// Утренний выпуск; пусто — в этом канале его нет.
    #[serde(default)]
    pub digest: Option<DigestPlan>,
    /// Пауза всего канала до этого дня включительно: новые выпуски не собираются.
    pub paused_until: Option<NaiveDate>,
    /// Реакции других маскотов под постами.
    pub reactions: Reactions,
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
    /// Сколько тем держать в запасе; у рубрик без тем не действует.
    pub topics_target: i16,
    /// Темы идут в запас без одобрения владельца.
    pub topics_auto: bool,
}

/// Что полезно знать о рубрике, планируя неделю.
#[derive(Serialize, ToSchema)]
pub struct RubricOutlook {
    pub rubric: EditorialRubric,
    /// Без модели выпуск не соберётся: запасного текста нет.
    pub needs_model: bool,
    /// Одобренных тем в запасе; пусто — рубрике темы не нужны.
    pub stock: Option<i64>,
    /// Предложенные темы, которые ждут решения владельца.
    pub proposed: Option<i64>,
    /// Чем занят или чем кончился последний поиск тем.
    pub search: Option<EditorialSearchState>,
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
    kind: EditorialChannel,
    channel: Option<i64>,
) -> Result<ChannelSchedule, ApiError> {
    let (enabled, auto, publish_minute, paused_until, reactions, today): (
        bool,
        bool,
        i16,
        Option<NaiveDate>,
        Reactions,
        NaiveDate,
    ) = sqlx::query_as(
        "select enabled,auto,publish_minute,paused_until,reactions,(now() at time zone 'Europe/Moscow')::date from hub.digest_settings",
    )
    .fetch_one(db)
    .await?;
    let mut rubrics: Vec<RubricPlan> = sqlx::query_as(
        "select code as rubric,mode,weekdays,publish_minute,author,model,topics_target,topics_auto from hub.editorial_rubrics where code=any($1)",
    )
    .bind(planned(kind).map(|r| r.code()).collect::<Vec<_>>())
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
    let stock: Vec<(EditorialRubric, i64, i64)> = sqlx::query_as(
        "select rubric,count(*) filter(where state='approved'),count(*) filter(where state='proposed')
        from hub.editorial_topics where post_id is null group by rubric",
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
    let mut outlook = Vec::new();
    for rubric in planned(kind) {
        let (days, minute) = rubric.standard();
        let (approved, proposed) = stock
            .iter()
            .find(|s| s.0 == rubric)
            .map_or((0, 0), |s| (s.1, s.2));
        let search = if rubric.themed() {
            last_search(db, rubric).await?.map(|s| s.state)
        } else {
            None
        };
        outlook.push(RubricOutlook {
            rubric,
            needs_model: rubric.written(),
            stock: rubric.themed().then_some(approved),
            proposed: rubric.themed().then_some(proposed),
            search,
            today: states.iter().find(|s| s.0 == rubric).map(|s| s.1),
            standard_weekdays: days.to_vec(),
            standard_minute: minute,
        });
    }
    Ok(ChannelSchedule {
        plan: SchedulePlan {
            digest: (kind == EditorialChannel::Anime).then_some(DigestPlan {
                mode: match (enabled, auto) {
                    (false, _) => EditorialMode::Manual,
                    (true, false) => EditorialMode::Moderated,
                    (true, true) => EditorialMode::Auto,
                },
                publish_minute,
            }),
            paused_until,
            reactions,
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
fn planned(channel: EditorialChannel) -> impl Iterator<Item = EditorialRubric> {
    EditorialRubric::ALL
        .iter()
        .copied()
        .filter(move |r| r.channel() == channel && *r != channel.note())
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
    if plan
        .digest
        .as_ref()
        .is_some_and(|d| !DIGEST_TIME.contains(&d.publish_minute))
    {
        return Err(bad());
    }
    let mut seen = Vec::new();
    for r in &mut plan.rubrics {
        if r.rubric == r.rubric.channel().note()
            || seen.contains(&r.rubric)
            || !valid_time(r.publish_minute)
            || !(1..=10).contains(&r.topics_target)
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
        "update hub.digest_settings set enabled=coalesce($1,enabled),auto=coalesce($2,auto),publish_minute=coalesce($3,publish_minute),
         paused_until=$4,reactions=$5",
    )
    .bind(plan.digest.as_ref().map(|d| d.mode != EditorialMode::Manual))
    .bind(plan.digest.as_ref().map(|d| d.mode == EditorialMode::Auto))
    .bind(plan.digest.as_ref().map(|d| d.publish_minute))
    .bind(plan.paused_until)
    .bind(plan.reactions)
    .execute(&mut *tx)
    .await?;
    for r in &plan.rubrics {
        sqlx::query(
            "update hub.editorial_rubrics set mode=$2,weekdays=$3,publish_minute=$4,author=$5,model=$6,topics_target=$7,topics_auto=$8,checked_at=null,topics_after=null where code=$1",
        )
        .bind(r.rubric)
        .bind(r.mode)
        .bind(&r.weekdays)
        .bind(r.publish_minute)
        .bind(&r.author)
        .bind(&r.model)
        .bind(r.topics_target)
        .bind(r.topics_auto)
        .execute(&mut *tx)
        .await?;
        if r.topics_auto {
            // темы, которые ещё ждали решения, тоже идут в запас
            sqlx::query("update hub.editorial_topics set state='approved',decided_at=now() where rubric=$1 and state='proposed'")
                .bind(r.rubric)
                .execute(&mut *tx)
                .await?;
        }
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
    channel_digest::wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}
