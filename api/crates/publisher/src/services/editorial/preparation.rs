use super::ChannelRules;
use super::*;
use crate::services::{
    bots,
    channel_memory::{self, Echo},
    channel_pose::{self, Issue},
    channel_reaction,
    channel_runtime::{self, Kit},
    channel_voice::{self, Ask, Memory},
    providers::Registry,
};
use chrono::Timelike;

/// Сколько раз за день автосбор может начать выпуск заново, если предыдущий не вышел.
const AUTO_TRIES: i64 = 3;
const QUEUE: &str = "editorial_queue";
/// Как часто проверяем расписание рубрик.
const STEP: chrono::Duration = chrono::Duration::minutes(5);

/// `site` — публичный адрес сайта для ссылок на тайтлы (`https://host`); без него посты выходят без ссылок.
pub async fn run(
    db: PgPool,
    llm: Llm,
    channels: Channels,
    site: Option<String>,
    research: Research,
) {
    // Запас тем пополняется отдельно: модель и Википедия отвечают минутами, а выпуск, который ждёт человек, стоять за ними не должен.
    let mut stock = Kit::new(None);
    let mut editions = Kit::new(site);
    editions.sources = Some(research.sources().clone());
    stock.research = Some(research);
    tokio::join!(
        channel_runtime::run(
            db.clone(),
            llm.clone(),
            editions,
            channels,
            QUEUE,
            refresh,
            prepare
        ),
        channel_runtime::run(
            db,
            llm,
            stock,
            channels,
            QUEUE,
            async |_, _, now| Ok(now + STEP),
            restock
        ),
    );
}

async fn prepare(db: &PgPool, llm: &Llm, kit: &Kit) -> anyhow::Result<bool> {
    prepare_one(db, llm, kit.bin, kit.site.as_deref(), kit.sources.as_ref()).await
}

async fn restock(db: &PgPool, llm: &Llm, kit: &Kit) -> anyhow::Result<bool> {
    if let Some(research) = &kit.research {
        replenish(db, llm, research).await?;
    }
    Ok(false)
}

pub async fn refresh(
    db: &PgPool,
    channels: Channels,
    now: DateTime<Utc>,
) -> anyhow::Result<DateTime<Utc>> {
    let local = now + chrono::Duration::hours(3);
    let day = local.date_naive();
    let mut tx = db.begin().await?;
    recovery::overdue(&mut tx, now).await?;
    recovery::expire(&mut tx, day).await?;
    if channels.anime.or(channels.manga).is_some() {
        let minute = i16::try_from(local.hour() * 60 + local.minute())?;
        let times: std::collections::HashMap<EditorialRubric, i16> =
            sqlx::query_as::<_, (EditorialRubric, i16)>(
                "select code,publish_minute from hub.editorial_rubrics where code=any($1)",
            )
            .bind(EditorialRubric::codes())
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();
        for &rubric in EditorialRubric::ALL {
            let (Some(&end), Some(ch)) = (times.get(&rubric), channels.of(rubric.channel())) else {
                continue;
            };
            if minute >= end {
                let due = sqlx::query_as::<_, (i64, i32)>(
                    "update hub.editorial_versions v set state='publish_ready'
                    from hub.editorial_posts p where p.id=v.id and p.day=$1 and p.channel=$2 and p.rubric=$3 and v.state='approved'
                    returning v.id,v.revision",
                )
                .bind(day)
                .bind(ch)
                .bind(rubric)
                .fetch_all(&mut *tx)
                .await?;
                for (id, rev) in due {
                    delivery::ready(&mut tx, id, rev).await?;
                }
            }
            if (rubric.collect_minute(end)..end).contains(&minute) {
                let settings = sqlx::query_as::<_, EditorialSettings>(
                    "update hub.editorial_rubrics set checked_at=$1
                    where code=$3 and mode in ('moderated','auto')
                    and not exists(select from hub.digest_settings where paused_until>=$2)
                    and extract(isodow from $2::date)::smallint=any(weekdays)
                    and (checked_at is null or checked_at<=$1::timestamptz-interval '15 minutes')
                    and not exists(select from hub.editorial_posts
                        where rubric=$3 and day=$2 and channel is not null and closed_at is null and not forced)
                    and not exists(select from hub.editorial_versions v join hub.editorial_posts p using(id)
                        where p.rubric=$3 and p.day=$2 and p.channel is not null and v.reason='withdrawn')
                    and (select count(*) from hub.editorial_posts
                        where rubric=$3 and day=$2 and channel is not null and not forced)<$4
                    returning mode,model,reader,author,prompt,weekdays,publish_minute",
                )
                .bind(now)
                .bind(day)
                .bind(rubric)
                .bind(AUTO_TRIES)
                .fetch_optional(&mut *tx)
                .await?;
                if let Some(s) = settings {
                    collect_auto(&mut tx, rubric, day, ch, &s).await?;
                }
            }
        }
    }
    delivery::remind(&mut tx, now).await?;
    tx.commit().await?;
    Ok(now + STEP)
}

/// Сколько новостей и своих постов в неделю остаётся сверх постоянной сетки; если новостям назначено больше дней, решает расписание. План — 17–18 публикаций: 7 дайджестов, 7 вечерних рубрик,
/// «Залпом» и две дневные, то есть около двух с половиной постов в день.
const EXTRA_PER_WEEK: i64 = 2;

async fn week_is_full(
    conn: &mut PgConnection,
    channel: EditorialChannel,
    day: NaiveDate,
    planned: usize,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "select count(*)>=$2 from hub.editorial_posts where rubric=any($3) and channel is not null
        and closed_at is null and not forced and date_trunc('week',day)=date_trunc('week',$1::date)",
    )
    .bind(day)
    .bind(EXTRA_PER_WEEK.max(planned as i64))
    .bind([channel.news().code(), channel.note().code()])
    .fetch_one(conn)
    .await
}

async fn collect_auto(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    day: NaiveDate,
    channel: i64,
    s: &EditorialSettings,
) -> Result<(), sqlx::Error> {
    if rubric.is(EditorialRubric::News)
        && week_is_full(conn, rubric.channel(), day, s.weekdays.len()).await?
    {
        return Ok(());
    }
    let made = enqueue(conn, rubric, day, Target::Live(channel), s).await?;
    if let Some(id) = made {
        sqlx::query("update hub.editorial_posts set auto=$2 where id=$1")
            .bind(id)
            .bind(s.mode == EditorialMode::Auto)
            .execute(conn)
            .await?;
    } else if matches!(
        rubric.twin(),
        Some(EditorialRubric::Thoughts | EditorialRubric::Microscope)
    ) {
        // напоминаем раз в день
        let first = sqlx::query(
            "update hub.editorial_rubrics set reminded_on=$2 where code=$1 and reminded_on is distinct from $2",
        )
        .bind(rubric)
        .bind(day)
        .execute(&mut *conn)
        .await?;
        if first.rows_affected() == 1 {
            recovery::remind_rubric(conn, rubric, Loss::Topic).await?;
        }
    }
    Ok(())
}

/// Отдельная модель для чтения, если она выбрана и подключена.
pub(super) fn reader_or(llm: &Llm, reader: Option<&str>, writer: &ModelSpec) -> ModelSpec {
    reader
        .and_then(|id| llm.config().model(id))
        .unwrap_or(writer)
        .clone()
}

#[derive(FromRow)]
pub(crate) struct Job {
    pub id: i64,
    pub revision: i32,
    pub rubric: EditorialRubric,
    started_at: DateTime<Utc>,
    pub author: String,
    pub facts: serde_json::Value,
    pub note: String,
    pub previous: Option<String>,
    /// Текст прошлого поста этого автора в рубрике, включая тесты.
    pub last: Option<String>,
    pub model: Option<String>,
    /// Модель для чтения источников из настроек рубрики.
    pub reader: Option<String>,
    pub prompt: String,
    pub day: NaiveDate,
    /// До канала придёт превью: это всё, кроме «Сразу в канал».
    pub reviewed: bool,
    /// Текст уже готов, собрать надо только слайды («Другие кадры»).
    written: bool,
    /// Пост коллеги, на который автор может ответить.
    #[sqlx(skip)]
    pub echo: Option<Echo>,
    /// Поза маскота на обложке.
    #[sqlx(skip)]
    pub pose: &'static str,
}

#[derive(Default)]
pub(crate) struct Edition {
    pub cover: Option<Vec<u8>>,
    pub plain: String,
    pub rich: String,
    /// Текст писала модель, а не шаблон.
    pub generated: bool,
    /// Реплика модели для памяти автора; без неё в посте стоит запасная.
    pub remark: Option<String>,
    /// Рассуждение модели: по нему видно, ответил ли автор коллеге.
    pub essay: Option<String>,
    /// Снимок, дополненный при подготовке (факты новости).
    pub facts: Option<serde_json::Value>,
}

impl Job {
    pub fn mascot(&self) -> anyhow::Result<Mascot> {
        Mascot::from_name(&self.author).ok_or_else(|| anyhow::anyhow!("unknown author"))
    }

    /// Запасная реплика: меняется и от выпуска к выпуску, и при правке.
    pub fn fallback(&self, author: Mascot) -> &'static str {
        let turn = self.id + i64::from(self.revision);
        lines::fallback(self.rubric, author, turn, self.last.as_deref())
    }

    /// Выбранная в настройках модель, если она настроена.
    pub async fn model(&self, db: &PgPool, llm: &Llm) -> Option<(Llm, ModelSpec)> {
        let llm = registry::load(db, llm).await.ok()?;
        let model = llm.config().model(self.model.as_ref()?)?.clone();
        Some((llm, model))
    }

    /// Модель для чтения источников; отдельная не выбрана или отключена — та же, что пишет пост.
    pub async fn reader(&self, db: &PgPool, llm: &Llm) -> Option<(Llm, ModelSpec)> {
        let (llm, model) = self.model(db, llm).await?;
        let reader = reader_or(&llm, self.reader.as_deref(), &model);
        Some((llm, reader))
    }

    pub fn memory(&self) -> Memory<'_> {
        Memory {
            echo: self.echo.as_ref(),
            today: self.day,
            colleague: None,
        }
    }

    /// Реакция коллеги под готовым постом.
    async fn reaction(
        &self,
        db: &PgPool,
        llm: &Llm,
        text: &str,
        echo: Option<&Echo>,
    ) -> anyhow::Result<channel_reaction::Response> {
        let Some((llm, model)) = self.model(db, llm).await else {
            return Ok(channel_reaction::Response::default());
        };
        let post = channel_reaction::Post {
            author: self.mascot()?,
            topic: self.rubric.topic(),
            text,
            echo,
            // «Итоги» целиком о посте коллеги
            about: self.facts["colleague"].as_str().and_then(Mascot::from_name),
            turn: self.id,
        };
        Ok(channel_reaction::react(db, &llm, &model, post).await?)
    }

    /// Реплика выбранной в настройках модели. `task` — место реплики в посте, `facts` — сводка без названий.
    pub async fn remark(
        &self,
        db: &PgPool,
        llm: &Llm,
        task: &str,
        facts: String,
    ) -> Option<String> {
        let author = self.mascot().ok()?;
        let (llm, model) = self.model(db, llm).await?;
        let recent = channel_voice::recent(db, author).await.ok()?;
        let mut facts = facts;
        if let Some(previous) = &self.previous {
            facts.push_str(&format!(
                "\nПрошлый вариант реплики: «{previous}». Напиши другой."
            ));
        }
        if !self.note.is_empty() {
            facts.push_str(&format!(
                "\nЗамечание редактора (учитывай его в тоне и содержании реплики): {}",
                self.note
            ));
        }
        Ask {
            author,
            task,
            wishes: &self.prompt,
            facts,
            recent: &recent,
            memory: self.memory(),
        }
        .remark(&llm, &model)
        .await
    }
}

/// Слайды, если они рубрике нужны; сбой оставляет пост с одной обложкой.
async fn slides_of(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    sources: Option<&Registry>,
    job: &Job,
) -> slides::Slides {
    let Some(sources) = sources.filter(|_| slides::wanted(job)) else {
        return slides::Slides::default();
    };
    slides::make(db, llm, bin, sources, job)
        .await
        .unwrap_or_else(|err| {
            tracing::error!(id=job.id,error=%err,"channel slides failed");
            slides::Slides::default()
        })
}

pub async fn prepare_one(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<&str>,
    sources: Option<&Registry>,
) -> anyhow::Result<bool> {
    let codes = EditorialRubric::codes();
    let selected = sqlx::query_as::<_, Job>(
        "update hub.editorial_versions v set state='preparing',started_at=now()
        from hub.editorial_posts p where v.id=p.id and (v.id,v.revision)=
        (select q.id,q.revision from hub.editorial_versions q join hub.editorial_posts post using(id) where post.rubric=any($1)
        and (state='queued'
        or (state='preparing' and started_at<now()-interval '8 minutes'))
        order by created_at,q.id limit 1 for update of q skip locked)
        returning v.id,v.revision,v.started_at,v.author,p.rubric,p.facts,v.note,v.model,v.prompt,p.day,not p.forced as reviewed,v.markdown<>'' as written,
        (select r.reader from hub.editorial_rubrics r where r.code=p.rubric) as reader,
        (select old.remark from hub.editorial_versions old where old.id=v.id and old.revision=v.revision-1) as previous,
        (select c.caption from hub.editorial_versions c join hub.editorial_posts cp using(id)
            where cp.rubric=p.rubric and c.author=v.author and c.caption<>'' and (c.id,c.revision)<>(v.id,v.revision)
            order by c.created_at desc,c.id desc limit 1) as last",
    )
    .bind(codes)
    .fetch_optional(db)
    .await?;
    let Some(mut job) = selected else {
        return Ok(false);
    };
    if job.written {
        let slides = slides_of(db, llm, bin, sources, &job).await;
        let mut tx = db.begin().await?;
        let updated = sqlx::query(
            "update hub.editorial_versions set state='ready',slides=$4,slides_note=$5
            where id=$1 and revision=$2 and started_at=$3 and state='preparing'",
        )
        .bind(job.id)
        .bind(job.revision)
        .bind(job.started_at)
        .bind(slides.images)
        .bind(slides.note)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 1 {
            delivery::ready(&mut tx, job.id, job.revision).await?;
        }
        tx.commit().await?;
        return Ok(true);
    }
    let app = bots::hub_app(db).await?;
    if job.rubric.talkative()
        && let Ok(author) = job.mascot()
    {
        job.echo = channel_memory::echo(db, author, job.day, job.rubric.channel()).await?;
    }
    if let Ok(author) = job.mascot() {
        job.pose = channel_pose::pick(db, author, Issue::Edition(job.id, job.rubric)).await?;
        sqlx::query("update hub.editorial_versions set pose=$3 where id=$1 and revision=$2")
            .bind(job.id)
            .bind(job.revision)
            .bind(job.pose)
            .execute(db)
            .await?;
    }
    let mut loss = Loss::Preparation;
    let started = std::time::Instant::now();
    let (edition, slides) = tokio::join!(
        job.rubric
            .prepare(db, llm, bin, (site, app.as_deref()), &job),
        slides_of(db, llm, bin, sources, &job)
    );
    let edition = edition.unwrap_or_else(|err| {
        tracing::error!(id=job.id,error=%err,"editorial preparation failed");
        if err.is::<thoughts::NoVoice>() {
            loss = Loss::Voice;
        }
        Edition::default()
    });
    let ready = edition.cover.is_some();
    let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    tracing::info!(
        id = job.id,
        rubric = job.rubric.code(),
        ready,
        ms,
        "editorial edition prepared"
    );
    // модель решает сама: ответом считаем только текст, где коллега назван
    let said = edition.remark.as_deref().or(edition.essay.as_deref());
    let echo = job
        .echo
        .take()
        // тёзка в фактах — не коллега
        .filter(|e| {
            !e.author
                .mentioned(&edition.facts.as_ref().unwrap_or(&job.facts).to_string())
        })
        .filter(|e| said.is_some_and(|t| e.author.mentioned(t)));
    let response = if ready && edition.generated {
        job.reaction(db, llm, &edition.plain, echo.as_ref()).await?
    } else {
        channel_reaction::Response::default()
    };
    let rich = response.reaction.iter().fold(edition.rich, |text, r| {
        format!("{text}\n\n{}", r.markdown())
    });
    let mut tx = db.begin().await?;
    let updated = sqlx::query(
        "update hub.editorial_versions
        set state=(select case when p.forced then 'publish_ready' else 'ready' end from hub.editorial_posts p where p.id=$1),
        cover=$4,caption=$5,markdown=$6,remark=$7,generated=$8,echo=$9,reaction=$10,reaction_verdict=$11,
        slides=$12,slides_note=$13
        where id=$1 and revision=$2 and started_at=$3 and state='preparing'",
    )
    .bind(job.id)
    .bind(job.revision)
    .bind(job.started_at)
    .bind(&edition.cover)
    .bind(edition.plain)
    .bind(rich)
    .bind(edition.remark)
    .bind(edition.generated)
    .bind(echo.map(sqlx::types::Json))
    .bind(response.reaction.map(sqlx::types::Json))
    .bind(response.verdict.map(sqlx::types::Json))
    .bind(slides.images)
    .bind(slides.note)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 1 {
        if let Some(facts) = edition.facts {
            sqlx::query("update hub.editorial_posts set facts=$2 where id=$1")
                .bind(job.id)
                .bind(facts)
                .execute(&mut *tx)
                .await?;
        }
        if ready {
            delivery::ready(&mut tx, job.id, job.revision).await?;
        } else {
            recovery::fail(&mut tx, job.id, job.revision, loss).await?;
        }
    }
    tx.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::llm::LlmConfig;

    #[test]
    fn a_missing_reader_falls_back_to_the_writer() {
        let vars = [
            ("ANTHROPIC_API_KEY", "k"),
            ("ARENA_ANTHROPIC_MODELS", "smart,cheap"),
        ];
        let get = |k: &str| {
            vars.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        };
        let llm = Llm::new(LlmConfig::from_vars(&get).unwrap());
        let smart = llm.config().model("smart").unwrap();
        let pick = |id| reader_or(&llm, id, smart).id;
        assert_eq!(pick(Some("cheap")), "cheap");
        assert_eq!(pick(Some("removed")), "smart");
        assert_eq!(pick(None), "smart");
    }
}
