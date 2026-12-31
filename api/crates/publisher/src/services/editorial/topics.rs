//! Запас тем рубрик: предлагает модель, одобряет владелец (кнопкой в теме модерации или в админке). Пополняется сам.
//! «Мысли вслух» живут одним вопросом, «Под микроскопом» и «Особенности» — ещё и фактами из статьи (`research.rs`).
use super::ChannelRules;
use super::facts::{EditorialFact, json_items};
use super::research::{self, Research};
use super::search::{self, EditorialSearchStep, EditorialSearchTrouble, Progress};
use super::*;
use crate::services::channel_voice::{self, Silence};

/// Сколько тем добавить по просьбе владельца, когда запас и так полон, и до скольких его можно растянуть.
const EXTRA: i64 = 3;
const WANTED: i64 = 15;
/// Сколько прошлых тем показываем модели, чтобы она не повторялась: при трёх темах в неделю это больше года.
const MEMORY: i64 = 200;
/// С такого сходства вопрос считается прежним, даже если модель его перефразировала. Доля общих троек букв.
const ALIKE: f32 = 0.55;

/// Рубрики, у которых есть запас тем.
const RUBRICS: [EditorialRubric; 6] = [
    EditorialRubric::Thoughts,
    EditorialRubric::Microscope,
    EditorialRubric::Details,
    EditorialRubric::MangaThoughts,
    EditorialRubric::MangaMicroscope,
    EditorialRubric::MangaDetails,
];

fn thoughts() -> EditorialRubric {
    EditorialRubric::Thoughts
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct EditorialTopic {
    pub id: i64,
    // значения по умолчанию — для снимков выпусков, сделанных до появления фактов
    #[serde(default = "thoughts")]
    #[schema(required = true)]
    pub rubric: EditorialRubric,
    pub question: String,
    /// О чём рассуждать: угол зрения для маскота.
    pub angle: String,
    pub options: Vec<String>,
    /// `proposed` — ждёт решения, `approved` — ждёт своего дня.
    pub state: String,
    /// Факты с цитатами; у «Мыслей вслух» их нет.
    #[serde(default)]
    #[schema(required = true)]
    #[sqlx(json)]
    pub facts: Vec<EditorialFact>,
    /// Статья, из которой взяты факты.
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub title_id: Option<i64>,
}

macro_rules! topic_cols {
    () => {
        "id,rubric,question,angle,options,state,facts,source,title_id"
    };
}

#[derive(Deserialize)]
struct Idea {
    question: String,
    angle: String,
    options: Vec<String>,
}

const BRIEF: &str = "Ты — редактор телеграм-канала об аниме. Предложи темы для рубрики «Мысли вслух»: ведущий с характером спорит на тему вслух, а читатели голосуют в опросе. Хорошая тема — спорный, но безобидный вопрос о зрительских привычках, вкусах, жанрах, приёмах и штампах: \
у каждого есть своё мнение, и ответить можно, не зная конкретного тайтла. Плохие темы: политика, религия, реальные люди и студии, 18+, \
вражда между фанатами, пиратство, вопросы с правильным ответом, оценка чужой внешности. Не приводи факты, цифры, даты и названия. \
Вопрос — до ста двадцати знаков. Угол — одно-два предложения: в чём спор и что можно сказать за каждую сторону. \
Вариантов ответа от двух до четырёх, каждый до сорока знаков, с лёгкой иронией, вместе они покрывают основные мнения.";

/// Свободные темы рубрики: одобренные первыми, в порядке очереди.
pub async fn topics(db: &PgPool, rubric: EditorialRubric) -> Result<Vec<EditorialTopic>, ApiError> {
    Ok(sqlx::query_as(concat!(
        "select ",
        topic_cols!(),
        " from hub.editorial_topics where rubric=$1 and post_id is null and state in ('proposed','approved')
        order by state='approved' desc,id"
    ))
    .bind(rubric)
    .fetch_all(db)
    .await?)
}

/// Просьба предложить ещё тем: их готовит фоновая очередь, ответ модели не ждём.
pub async fn want_topics(
    db: &PgPool,
    rubric: EditorialRubric,
    actor: &str,
) -> Result<(), ApiError> {
    if !RUBRICS.contains(&rubric) {
        return Err(ApiError::invalid("the rubric has no topics"));
    }
    let mut tx = db.begin().await?;
    let settings = lock_settings(&mut tx, rubric).await?;
    if settings.model.is_none() {
        return Err(ApiError::Conflict("editorial model is not selected".into()));
    }
    let stock: i64 = sqlx::query_scalar(
        "select count(*) from hub.editorial_topics
        where rubric=$1 and post_id is null and state in ('proposed','approved')",
    )
    .bind(rubric)
    .fetch_one(&mut *tx)
    .await?;
    if stock >= WANTED {
        return Err(ApiError::Conflict("enough topics already".into()));
    }
    sqlx::query("update hub.editorial_rubrics set topics_wanted=true where code=$1")
        .bind(rubric)
        .execute(&mut *tx)
        .await?;
    // идущий поиск не сбрасываем: просьба выполнится следующим проходом
    let running = last_search(db, rubric)
        .await?
        .is_some_and(|s| s.state == EditorialSearchState::Running);
    if !running {
        let queued = EditorialSearch::new(EditorialSearchState::Queued);
        search::save(&mut tx, rubric, &queued).await?;
    }
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.topics",
        "rubric",
        rubric.code(),
        None,
        None,
    )
    .await?;
    wake(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Решение владельца. Одобренную тему можно отклонить, пока её не взял выпуск. `false` — темы нет или она уже решена так же.
pub async fn decide_topic(
    db: &PgPool,
    actor: &str,
    id: i64,
    approve: bool,
) -> Result<bool, ApiError> {
    let mut tx = db.begin().await?;
    let state = if approve { "approved" } else { "rejected" };
    let rubric: Option<EditorialRubric> = sqlx::query_scalar(
        "update hub.editorial_topics set state=$2,decided_at=now()
        where id=$1 and post_id is null and state<>$2 and state in ('proposed','approved') returning rubric",
    )
    .bind(id)
    .bind(state)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(rubric) = rubric {
        events::audit(
            &mut tx,
            "admin",
            actor,
            "editorial.topic",
            "topic",
            &id.to_string(),
            None,
            Some(serde_json::json!({ "state": state })),
        )
        .await?;
        // отклонённую тему заменит новая, а одобренная могла понадобиться прямо сейчас
        sqlx::query("update hub.editorial_rubrics set checked_at=null where code=$1")
            .bind(rubric)
            .execute(&mut *tx)
            .await?;
        wake(&mut tx).await?;
    }
    tx.commit().await?;
    Ok(rubric.is_some())
}

/// Тема для выпуска. Боевому нужна одобренная, тесту годится и предложенная.
pub(super) async fn next(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    test: bool,
) -> Result<Option<EditorialTopic>, sqlx::Error> {
    sqlx::query_as(concat!(
        "select ",
        topic_cols!(),
        " from hub.editorial_topics where rubric=$1 and post_id is null
        and (state='approved' or ($2 and state='proposed'))
        and (title_id is null or exists(select from catalog.titles t where t.id=title_id and ",
        visible_any!("t"),
        ")) order by state='approved' desc,id limit 1"
    ))
    .bind(rubric)
    .bind(test)
    .fetch_optional(conn)
    .await
}

/// Прошлые темы для модели, чтобы она не повторялась.
pub(super) async fn known(
    db: &PgPool,
    rubric: EditorialRubric,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select case when state='rejected' then question||' (отклонено)' else question end
        from hub.editorial_topics where rubric=$1 order by id desc limit $2",
    )
    .bind(rubric)
    .bind(MEMORY)
    .fetch_all(db)
    .await
}

/// Была ли уже такая тема: сверяем со всеми прошлыми, а не только с теми, что видит модель. Отклонённые и вышедшие тоже считаются.
pub(super) async fn repeated(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    question: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "select exists(select from hub.editorial_topics where rubric=$1 and similarity(lower(question),lower($2))>=$3)",
    )
    .bind(rubric)
    .bind(question)
    .bind(ALIKE)
    .fetch_one(conn)
    .await
}

/// Разбирали ли уже эту статью под другим вопросом.
pub(super) async fn read_before(
    db: &PgPool,
    rubric: EditorialRubric,
    source: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "select exists(select from hub.editorial_topics where rubric=$1 and source=$2)",
    )
    .bind(rubric)
    .bind(source)
    .fetch_one(db)
    .await
}

pub(super) struct NewTopic {
    pub rubric: EditorialRubric,
    pub question: String,
    pub angle: String,
    pub options: Vec<String>,
    pub state: &'static str,
    pub facts: Vec<EditorialFact>,
    pub source: Option<String>,
    pub title_id: Option<i64>,
}

/// Кладёт тему в запас; предложенную показывает владельцу. Повтор вопроса пропускаем.
/// `false` — такая уже есть.
pub(super) async fn insert(conn: &mut PgConnection, t: NewTopic) -> Result<bool, sqlx::Error> {
    let topic: Option<EditorialTopic> = sqlx::query_as(concat!(
        "insert into hub.editorial_topics(rubric,question,angle,options,state,facts,source,title_id)
        values($1,left($2,200),$3,$4,$5,$6,$7,$8) on conflict do nothing returning ",
        topic_cols!()
    ))
    .bind(t.rubric)
    .bind(t.question)
    .bind(t.angle)
    .bind(t.options)
    .bind(t.state)
    .bind(serde_json::json!(t.facts))
    .bind(t.source)
    .bind(t.title_id)
    .fetch_optional(&mut *conn)
    .await?;
    let added = topic.is_some();
    if let Some(topic) = topic.filter(|t| t.state == "proposed") {
        let mut data = serde_json::json!(topic);
        data["topic"] = topic.rubric.topic().into();
        events::emit(conn, "editorial.topic", None, data).await?;
    }
    Ok(added)
}

/// Право пополнить запас рубрики и всё, что для этого нужно.
pub(super) struct Claim {
    pub llm: Llm,
    /// Предлагает темы и выбирает из фактов историю; она же потом пишет пост.
    pub model: ModelSpec,
    /// Читает статьи и выписывает факты.
    pub reader: ModelSpec,
    pub prompt: String,
    /// Сколько тем не хватает.
    pub want: i64,
    /// Темы идут в запас без решения владельца.
    pub auto: bool,
}

/// `None` — пополнять не нужно. `Some(Err)` — нужно, но выбранной модели больше нет.
async fn claim(
    db: &PgPool,
    llm: &Llm,
    rubric: EditorialRubric,
) -> anyhow::Result<Option<Result<Claim, EditorialSearchTrouble>>> {
    // Срок ставим до вызова: при недоступной модели или статье повторяем раз в час, а не на каждом тике.
    let row: Option<(String, Option<String>, String, i64, i64, bool)> = sqlx::query_as(
        "with stock as (select count(*) as n from hub.editorial_topics
            where rubric=$1 and post_id is null and state in ('proposed','approved'))
        update hub.editorial_rubrics set topics_wanted=false,topics_after=now()+interval '1 hour' from stock
        where code=$1 and model is not null
        and ((topics_wanted and n<$2) or (mode<>'manual' and n<topics_target and (topics_after is null or topics_after<=now())))
        returning model,reader,prompt,n,topics_target::bigint,topics_auto",
    )
    .bind(rubric)
    .bind(WANTED)
    .fetch_optional(db)
    .await?;
    let Some((model, reader, prompt, stock, target, auto)) = row else {
        return Ok(None);
    };
    let llm = registry::load(db, llm)
        .await
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let found = llm.config().model(&model).cloned();
    let missing = || EditorialSearchTrouble {
        step: EditorialSearchStep::Ideas,
        cause: Silence::Missing,
        detail: String::new(),
        model: model.clone(),
    };
    Ok(Some(found.ok_or_else(missing).map(|model| Claim {
        want: if stock < target {
            target - stock
        } else {
            EXTRA
        },
        auto,
        reader: preparation::reader_or(&llm, reader.as_deref(), &model),
        llm,
        model,
        prompt,
    })))
}

/// Пополняет запасы, когда они кончаются. Вызывается фоновой очередью между выпусками; ни модель, ни Википедия не держат транзакцию.
pub async fn replenish(db: &PgPool, llm: &Llm, research: &Research) -> anyhow::Result<()> {
    for rubric in RUBRICS {
        let Some(claim) = claim(db, llm, rubric).await? else {
            continue;
        };
        let mut progress = Progress::start(db, rubric).await?;
        let done = match claim {
            Err(missing) => Err(missing.into()),
            Ok(claim) if rubric.is(EditorialRubric::Microscope) => {
                research::microscope(db, rubric, &claim, research, &mut progress).await
            }
            Ok(claim) if rubric.is(EditorialRubric::Details) => {
                research::details(db, rubric, &claim, research, &mut progress).await
            }
            Ok(claim) => propose_thoughts(db, rubric, &claim, &mut progress).await,
        };
        if let Err(err) = &done {
            tracing::warn!(rubric=rubric.code(),error=%err,"editorial topics are not replenished");
        }
        if !progress.finish(done).await? {
            // сбой или ничего не подошло: следующая попытка через час, иначе опрашивали бы Википедию без конца
            continue;
        }
        // Нашлось: отклонённую тему можно заменить без часовой паузы.
        sqlx::query("update hub.editorial_rubrics set topics_after=now()+interval '5 minutes' where code=$1")
            .bind(rubric)
            .execute(db)
            .await?;
    }
    Ok(())
}

async fn propose_thoughts(
    db: &PgPool,
    rubric: EditorialRubric,
    claim: &Claim,
    progress: &mut Progress<'_>,
) -> anyhow::Result<()> {
    let known = known(db, rubric).await?;
    let system = vec![
        rubric.channel().pick(BRIEF, manga_tasks::THOUGHTS).into(),
        claim.prompt.clone(),
    ];
    let text = brief(claim.want, &known);
    let answer =
        channel_voice::ask_within(research::PATIENCE, &claim.llm, &claim.model, system, text)
            .await
            .map_err(|s| EditorialSearchStep::Ideas.trouble(s))?;
    let ideas = json_items(&answer).into_iter().filter_map(tidy);
    let mut tx = db.begin().await?;
    let mut missing = claim.want;
    for idea in ideas {
        if missing <= 0 {
            break;
        }
        if repeated(&mut tx, rubric, &idea.question).await? {
            tracing::info!(question = %idea.question, "editorial topic is a repeat");
            continue;
        }
        let topic = NewTopic {
            rubric,
            question: idea.question,
            angle: idea.angle,
            options: idea.options,
            state: if claim.auto { "approved" } else { "proposed" },
            facts: vec![],
            source: None,
            title_id: None,
        };
        if insert(&mut tx, topic).await? {
            progress.add(1);
            missing -= 1;
        }
    }
    tx.commit().await?;
    Ok(())
}

fn brief(want: i64, known: &[String]) -> String {
    let mut text = format!(
        "Нужно тем: {want}. Ответь только массивом JSON без пояснений: [{{\"question\":\"…\",\"angle\":\"…\",\"options\":[\"…\",\"…\"]}}]."
    );
    if !known.is_empty() {
        text.push_str("\nЭти темы уже были, не повторяй ни их, ни похожие; от отклонённых держись подальше и по духу:");
        for q in known {
            text.push_str(&format!("\n— {q}"));
        }
    }
    text
}

/// Строка для заголовка или варианта: без разметки, ссылок и управляющих символов, в пределах длины.
pub(super) fn plain_line(s: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&s.chars().count())
        && !s.contains(['@', '<', '>', '|', '#'])
        && !s.contains("://")
        && !s.contains(char::is_control)
}

fn tidy(idea: Idea) -> Option<Idea> {
    let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let idea = Idea {
        question: line(&idea.question),
        angle: line(&idea.angle),
        options: idea.options.iter().map(|o| line(o)).collect(),
    };
    let mut unique: Vec<String> = idea.options.iter().map(|o| o.to_lowercase()).collect();
    unique.sort_unstable();
    unique.dedup();
    (plain_line(&idea.question, 10, 200)
        && plain_line(&idea.angle, 1, 400)
        && (2..=6).contains(&idea.options.len())
        && unique.len() == idea.options.len()
        && idea.options.iter().all(|o| plain_line(o, 1, 100)))
    .then_some(idea)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_usable_topics_survive_the_answer() {
        let answer = r#"Вот темы:
```json
[{"question":"Опенинг: смотреть или  проматывать?","angle":"Ритуал против нетерпения.","options":["Смотрю всегда","Проматываю"]},
 {"question":"Один вариант — не опрос","angle":"x","options":["Да"]},
 {"question":"Одинаковые варианты ответа?","angle":"x","options":["Да","да"]},
 {"question":"Ссылка https://example.org внутри","angle":"x","options":["Да","Нет"]},
 {"question":42}]
```"#;
        let ideas: Vec<Idea> = json_items(answer).into_iter().filter_map(tidy).collect();
        assert_eq!(ideas.len(), 1);
        assert_eq!(ideas[0].question, "Опенинг: смотреть или проматывать?");
    }
}
