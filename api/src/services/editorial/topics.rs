//! Темы «Мыслей вслух»: предлагает модель, одобряет владелец (кнопкой в теме модерации или в админке). Запас пополняется сам.
use super::*;
use crate::services::channel_voice;

/// Столько свободных тем держим: и предложенных, и одобренных. Больше трёх карточек в чате модерации не копится.
const STOCK: i64 = 3;
/// По просьбе владельца запас можно растянуть до стольких.
const WANTED: i64 = 9;
/// Сколько прошлых тем показываем модели, чтобы она не повторялась.
const MEMORY: i64 = 40;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct EditorialTopic {
    pub id: i64,
    pub question: String,
    /// О чём рассуждать: угол зрения для маскота.
    pub angle: String,
    pub options: Vec<String>,
    /// `proposed` — ждёт решения, `approved` — ждёт своего четверга.
    pub state: String,
}

#[derive(Deserialize)]
struct Idea {
    question: String,
    angle: String,
    options: Vec<String>,
}

const BRIEF: &str = "Ты — редактор телеграм-канала об аниме. Предложи темы для рубрики «Мысли вслух»: ведущий с характером рассуждает на тему, \
а читатели голосуют в опросе. Хорошая тема — спорный, но безобидный вопрос о зрительских привычках, вкусах, жанрах, приёмах и штампах: \
у каждого есть своё мнение, и ответить можно, не зная конкретного тайтла. Плохие темы: политика, религия, реальные люди и студии, 18+, \
вражда между фанатами, пиратство, вопросы с правильным ответом, оценка чужой внешности. Не приводи факты, цифры, даты и названия. \
Вопрос — до ста двадцати знаков. Угол — одно-два предложения: в чём спор и что можно сказать за каждую сторону. \
Вариантов ответа от двух до четырёх, каждый до сорока знаков, с лёгкой иронией, вместе они покрывают основные мнения.";

/// Свободные темы: одобренные первыми, в порядке очереди.
pub async fn topics(db: &PgPool) -> Result<Vec<EditorialTopic>, ApiError> {
    Ok(sqlx::query_as(
        "select id,question,angle,options,state from hub.editorial_topics
        where post_id is null and state<>'rejected' order by state='approved' desc,id",
    )
    .fetch_all(db)
    .await?)
}

/// Просьба предложить ещё тем: их готовит фоновая очередь, ответ модели не ждём.
pub async fn want_topics(db: &PgPool, actor: &str) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    let settings = lock_settings(&mut tx, EditorialRubric::Thoughts).await?;
    if settings.model.is_none() {
        return Err(ApiError::Conflict("editorial model is not selected".into()));
    }
    sqlx::query("update hub.editorial_rubrics set topics_wanted=true where code=$1")
        .bind(EditorialRubric::Thoughts)
        .execute(&mut *tx)
        .await?;
    events::audit(
        &mut tx,
        "admin",
        actor,
        "editorial.topics",
        "rubric",
        "thoughts",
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
    let done = sqlx::query(
        "update hub.editorial_topics set state=$2,decided_at=now()
        where id=$1 and post_id is null and state<>$2 and state<>'rejected'",
    )
    .bind(id)
    .bind(state)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if done {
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
            .bind(EditorialRubric::Thoughts)
            .execute(&mut *tx)
            .await?;
        wake(&mut tx).await?;
    }
    tx.commit().await?;
    Ok(done)
}

/// Тема для выпуска. Боевому нужна одобренная, тесту годится и предложенная.
pub(super) async fn next(
    conn: &mut PgConnection,
    test: bool,
) -> Result<Option<EditorialTopic>, sqlx::Error> {
    sqlx::query_as(
        "select id,question,angle,options,state from hub.editorial_topics
        where post_id is null and (state='approved' or ($1 and state='proposed'))
        order by state='approved' desc,id limit 1",
    )
    .bind(test)
    .fetch_optional(conn)
    .await
}

/// Пополняет запас, когда он кончается. Вызывается фоновой очередью между выпусками; вызов модели не держит транзакцию.
pub async fn propose_topics(db: &PgPool, llm: &Llm) -> anyhow::Result<()> {
    // Срок ставим до вызова: при недоступной модели повторяем раз в час, а не на каждом тике.
    let claim: Option<(String, String, i64)> = sqlx::query_as(
        "with stock as (select count(*) as n from hub.editorial_topics where post_id is null and state<>'rejected')
        update hub.editorial_rubrics set topics_wanted=false,topics_after=now()+interval '1 hour' from stock
        where code=$1 and model is not null
        and ((topics_wanted and n<$3) or (mode<>'manual' and n<$2 and (topics_after is null or topics_after<=now())))
        returning model,prompt,n",
    )
    .bind(EditorialRubric::Thoughts)
    .bind(STOCK)
    .bind(WANTED)
    .fetch_optional(db)
    .await?;
    let Some((model, prompt, stock)) = claim else {
        return Ok(());
    };
    let llm = registry::load(db, llm)
        .await
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let Some(model) = llm.config().model(&model) else {
        return Ok(());
    };
    let known: Vec<String> = sqlx::query_scalar(
        "select case when state='rejected' then question||' (отклонено)' else question end
        from hub.editorial_topics order by id desc limit $1",
    )
    .bind(MEMORY)
    .fetch_all(db)
    .await?;
    let want = if stock < STOCK { STOCK - stock } else { STOCK };
    let Some(answer) = channel_voice::ask(
        &llm,
        model,
        vec![BRIEF.into(), prompt],
        brief(want, &known),
        1500,
    )
    .await
    else {
        return Ok(());
    };
    let ideas = parse(&answer);
    tracing::info!(count = ideas.len(), "editorial topics proposed");
    let mut tx = db.begin().await?;
    for idea in ideas.into_iter().take(want as usize) {
        let topic: Option<EditorialTopic> = sqlx::query_as(
            "insert into hub.editorial_topics(question,angle,options) values($1,$2,$3)
            on conflict do nothing returning id,question,angle,options,state",
        )
        .bind(idea.question)
        .bind(idea.angle)
        .bind(idea.options)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(topic) = topic {
            events::emit(&mut tx, "editorial.topic", None, serde_json::json!(topic)).await?;
        }
    }
    // Ответ пришёл: следующую отклонённую тему можно заменить без часовой паузы.
    sqlx::query(
        "update hub.editorial_rubrics set topics_after=now()+interval '5 minutes' where code=$1",
    )
    .bind(EditorialRubric::Thoughts)
    .execute(&mut *tx)
    .await?;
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

/// Разбор ответа модели: берём массив из текста и оставляем только пригодные темы.
fn parse(answer: &str) -> Vec<Idea> {
    let (Some(from), Some(to)) = (answer.find('['), answer.rfind(']')) else {
        return vec![];
    };
    let raw: Vec<serde_json::Value> = answer
        .get(from..=to)
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    raw.into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .filter_map(tidy)
        .collect()
}

fn tidy(idea: Idea) -> Option<Idea> {
    let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let plain = |s: &str, max: usize| {
        !s.is_empty()
            && s.chars().count() <= max
            && !s.contains(['@', '<', '>', '|', '#'])
            && !s.contains("://")
            && !s.contains(char::is_control)
    };
    let idea = Idea {
        question: line(&idea.question),
        angle: line(&idea.angle),
        options: idea.options.iter().map(|o| line(o)).collect(),
    };
    let mut unique: Vec<String> = idea.options.iter().map(|o| o.to_lowercase()).collect();
    unique.sort_unstable();
    unique.dedup();
    (plain(&idea.question, 200)
        && idea.question.chars().count() >= 10
        && plain(&idea.angle, 400)
        && (2..=6).contains(&idea.options.len())
        && unique.len() == idea.options.len()
        && idea.options.iter().all(|o| plain(o, 100)))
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
        let ideas = parse(answer);
        assert_eq!(ideas.len(), 1);
        assert_eq!(ideas[0].question, "Опенинг: смотреть или проматывать?");
        for junk in ["", "нет массива", "] [", "[не json]"] {
            assert!(parse(junk).is_empty(), "{junk}");
        }
    }
}
