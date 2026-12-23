//! ИИ-чат маскота на сайте (R16): пользователь спрашивает, маскот выбранного характера отвечает по его дневнику. Модель одна на весь сайт
//! и выбирается администратором в арене (`arena.site_model`; не выбрана — первая подключённая). Доступ и дневной лимит ходов — фича тарифа
//! `recommend.ai_turns_day` (до выкатки Pro есть только у владельца). Разговор не хранится: клиент присылает последние ходы.
//!
//! Модель называет тайтлы словами, а карточки собирает код: в конце ответа она перечисляет оригинальные названия служебной строкой, сервер
//! её убирает и находит названия в нашем каталоге (только видимые тайтлы). Названия, которых в каталоге нет, остаются в тексте без карточки.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::{
    error::ApiError,
    services::{
        arena::{Mascot, context},
        catalog::{
            self,
            brief::{TitleBrief, TitleBriefRow},
        },
        entitlements,
        llm::{ChatRequest, Llm, ModelSpec, Role, Turn},
    },
};

/// Фича тарифа: доступ и дневной лимит ходов.
pub const FEATURE: &str = "recommend.ai_turns_day";
/// Сколько прошлых ходов клиент может прислать (по одному сообщению пользователя и маскота на ход).
pub const MAX_HISTORY: usize = 12;
pub const MAX_TEXT_CHARS: usize = 1000;
/// Сколько карточек показываем под ответом.
const MAX_PICKS: usize = 6;
const PICKS_MARK: &str = "ТАЙТЛЫ:";
/// Служебное правило ответа: строка с названиями для карточек.
const PICKS_RULE: &str = "В самом конце ответа отдельной последней строкой перечисли оригинальные названия всех тайтлов, которые ты советуешь, \
в том порядке, в каком они в ответе: «ТАЙТЛЫ: Название 1 | Название 2». Эту строку пользователь не увидит: по ней сервис покажет карточки. \
Если ничего не советуешь, эту строку не пиши. Год и оригинальное название в самом тексте не нужны: они на карточках.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AiRole {
    User,
    Assistant,
}

/// Прошлый ход разговора.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AiTurn {
    pub role: AiRole,
    pub text: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AiAsk {
    /// Вопрос пользователя, до 1000 знаков.
    pub text: String,
    /// Характер маскота; не задан — первый из `personas` состояния.
    #[serde(default)]
    pub persona: Option<Mascot>,
    /// Последние ходы разговора (не больше 12 сообщений), старые первыми.
    #[serde(default)]
    pub history: Vec<AiTurn>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AiReply {
    /// Ответ маскота без служебной строки с названиями.
    pub text: String,
    /// Названные тайтлы, найденные в каталоге, в порядке ответа.
    pub picks: Vec<TitleBrief>,
    pub latency_ms: i64,
    /// Сколько ходов осталось сегодня; `null` — без ограничения.
    pub remaining: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AiStatus {
    /// Можно ли спрашивать: есть подключённая модель и фича тарифа включена.
    pub available: bool,
    /// Почему недоступно: `plan` — нужен тариф с ИИ-подбором, `model` — не подключена ни одна модель; `null` — доступно.
    pub reason: Option<String>,
    pub personas: Vec<Mascot>,
    pub limit: Option<i64>,
    pub remaining: Option<i64>,
    /// Сколько последних сообщений разговора принимает вопрос (`history`).
    pub max_history: usize,
    /// Предел длины вопроса в знаках.
    pub max_text_chars: usize,
}

/// Модель сайта: до явного выбора берём первую. При удалении выбранной модели не передаём дневник другому поставщику.
pub async fn site_model<'a>(db: &PgPool, llm: &'a Llm) -> Result<Option<&'a ModelSpec>, ApiError> {
    let chosen: Option<String> =
        sqlx::query_scalar("select model from arena.site_model where id = 1")
            .fetch_optional(db)
            .await?;
    let cfg = llm.config();
    Ok(match chosen {
        Some(id) => cfg.model(&id),
        None => cfg.models.first(),
    })
}

pub async fn status(db: &PgPool, llm: &Llm, user_id: i64) -> Result<AiStatus, ApiError> {
    let feature = entitlements::feature(db, user_id, FEATURE).await?;
    let enabled = feature.as_ref().is_some_and(|f| f.enabled);
    let has_model = site_model(db, llm).await?.is_some();
    let reason = if !has_model {
        Some("model")
    } else if !enabled {
        Some("plan")
    } else {
        None
    };
    Ok(AiStatus {
        available: reason.is_none(),
        reason: reason.map(str::to_string),
        personas: Mascot::ALL.to_vec(),
        limit: feature.as_ref().and_then(|f| f.limit),
        remaining: feature.as_ref().and_then(|f| f.remaining),
        max_history: MAX_HISTORY,
        max_text_chars: MAX_TEXT_CHARS,
    })
}

fn validate(req: &AiAsk) -> Result<String, ApiError> {
    let text = req.text.trim();
    if text.is_empty() || text.chars().count() > MAX_TEXT_CHARS {
        return Err(ApiError::invalid(format!(
            "text must be 1..{MAX_TEXT_CHARS} characters"
        )));
    }
    if req.history.len() > MAX_HISTORY
        || req
            .history
            .iter()
            .any(|t| t.text.trim().is_empty() || t.text.chars().count() > 8000)
    {
        return Err(ApiError::invalid("history is too long or has empty turns"));
    }
    Ok(text.to_string())
}

/// Ответ маскота на вопрос пользователя. Ход списывается до запроса к модели и возвращается, если модель не ответила.
pub async fn ask(db: &PgPool, llm: &Llm, user_id: i64, req: &AiAsk) -> Result<AiReply, ApiError> {
    let text = validate(req)?;
    let Some(model) = site_model(db, llm).await? else {
        return Err(ApiError::Conflict(
            "no model is configured for the site".into(),
        ));
    };
    let used = entitlements::consume(db, user_id, FEATURE, None).await?;
    let mut system = context::build(db, user_id, req.persona.unwrap_or_default()).await?;
    // служебное правило ставим перед напоминанием о роли: последним модель читает, кто она
    system.insert(system.len().saturating_sub(1), PICKS_RULE.to_string());
    let mut turns: Vec<Turn> = req
        .history
        .iter()
        .map(|t| Turn {
            role: match t.role {
                AiRole::User => Role::User,
                AiRole::Assistant => Role::Assistant,
            },
            text: t.text.clone(),
        })
        .collect();
    turns.push(Turn {
        role: Role::User,
        text,
    });
    let chat = ChatRequest {
        system,
        turns,
        max_tokens: llm.config().max_output_tokens,
        effort: None,
    };
    let reply = match llm.tagged("site").chat(model, &chat).await {
        Ok(r) => r,
        Err(e) => {
            // модель не ответила — ход не засчитываем
            let mut conn = db.acquire().await?;
            entitlements::release_conn(&mut conn, user_id, FEATURE, 1).await?;
            tracing::warn!(error = %e, "ai chat: the model did not answer");
            return Err(ApiError::SourceUnavailable(
                "the model did not answer, try again".into(),
            ));
        }
    };
    let (text, names) = split_picks(&reply.text);
    Ok(AiReply {
        text,
        picks: find_picks(db, &names).await?,
        latency_ms: reply.latency_ms,
        remaining: used.remaining,
    })
}

/// Отделяет служебную строку с названиями от текста ответа.
fn split_picks(reply: &str) -> (String, Vec<String>) {
    let mut lines: Vec<&str> = reply.trim_end().lines().collect();
    let Some(pos) = lines
        .iter()
        .rposition(|l| l.trim_start().starts_with(PICKS_MARK))
    else {
        return (reply.trim().to_string(), Vec::new());
    };
    let names = lines[pos]
        .trim_start()
        .trim_start_matches(PICKS_MARK)
        .split('|')
        .map(|n| n.trim().trim_matches(['«', '»', '"']).to_string())
        .filter(|n| !n.is_empty())
        .take(MAX_PICKS * 2)
        .collect();
    lines.remove(pos);
    (lines.join("\n").trim().to_string(), names)
}

#[derive(FromRow)]
struct PickRow {
    #[sqlx(flatten)]
    title: TitleBriefRow,
}

/// Названия → видимые тайтлы каталога (лучшее совпадение локального поиска), без повторов, в порядке ответа.
async fn find_picks(db: &PgPool, names: &[String]) -> Result<Vec<TitleBrief>, ApiError> {
    let mut ids: Vec<i64> = Vec::new();
    for name in names {
        if ids.len() >= MAX_PICKS {
            break;
        }
        let Ok(found) = catalog::admin_search(db, name, 1).await else {
            continue;
        };
        if let Some(hit) = found.first()
            && !ids.contains(&hit.id)
        {
            ids.push(hit.id);
        }
    }
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<PickRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        " from catalog.titles t where t.id = any($1) and ",
        visible!("t")
    ))
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut briefs: Vec<TitleBrief> = rows.into_iter().map(|r| r.title.into()).collect();
    briefs.sort_by_key(|b| ids.iter().position(|id| *id == b.id));
    Ok(briefs)
}

/// Выбор модели сайта администратором: одна из подключённых.
pub async fn set_site_model(
    db: &PgPool,
    llm: &Llm,
    admin_id: i64,
    model: &str,
) -> Result<(), ApiError> {
    if llm.config().model(model).is_none() {
        return Err(ApiError::invalid(format!(
            "model {model} is not configured"
        )));
    }
    sqlx::query(
        "insert into arena.site_model (id, model, updated_by) values (1, $1, $2)
         on conflict (id) do update set model = excluded.model, updated_by = excluded.updated_by, updated_at = now()",
    )
    .bind(model)
    .bind(admin_id)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_service_line_is_split_off_and_names_are_cleaned() {
        let (text, names) = split_picks(
            "Вот что посмотреть.\n1. Рубеж Шангри-Ла\nТАЙТЛЫ: «Shangri-La Frontier» | Solo Leveling |  \n",
        );
        assert_eq!(text, "Вот что посмотреть.\n1. Рубеж Шангри-Ла");
        assert_eq!(names, ["Shangri-La Frontier", "Solo Leveling"]);
        let (text, names) = split_picks("Подходящего не нашлось.");
        assert_eq!((text.as_str(), names.len()), ("Подходящего не нашлось.", 0));
    }
}
