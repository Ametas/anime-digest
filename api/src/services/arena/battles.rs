//! Диалоги арены: создание пары, ход, оценка, чтение. Названия моделей и расходы отдаются только после оценки.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool, types::Json};
use utoipa::ToSchema;

use super::{ArenaStatus, MAX_PROMPT_CHARS, MAX_TURNS, Mascot, context, settings};
use crate::{
    error::ApiError,
    services::{
        catalog::language::RUSSIAN,
        llm::{ChatRequest, Llm, LlmError, ModelSpec, Reply, Role, Turn, Usage},
    },
};

/// Ответ одной стороны.
#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaSide {
    pub text: Option<String>,
    /// Ошибка поставщика (вместо ответа): сбой одной стороны ход не отменяет.
    pub error: Option<String>,
}

/// Расходы стороны за один ход (раскрываются после оценки).
#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaSideCost {
    pub usage: Option<Usage>,
    pub latency_ms: Option<i32>,
    /// Доллары; `null` — цена модели неизвестна.
    pub cost: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaTurn {
    pub idx: i32,
    pub prompt: String,
    pub a: ArenaSide,
    pub b: ArenaSide,
    /// Расходы по сторонам; только у оценённого диалога.
    pub cost_a: Option<ArenaSideCost>,
    pub cost_b: Option<ArenaSideCost>,
    pub created_at: DateTime<Utc>,
}

/// Названия моделей: после оценки, а у одиночного диалога сразу (сравнивать не с чем).
#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaReveal {
    pub model_a: String,
    /// `null` у одиночного диалога.
    pub model_b: Option<String>,
    /// Усилие Claude у сторон (`null` — умолчание модели или у модели нет такой настройки).
    pub effort_a: Option<String>,
    pub effort_b: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaBattle {
    pub id: i64,
    pub created_at: DateTime<Utc>,
    pub turns: Vec<ArenaTurn>,
    /// Одиночный диалог: подключена одна модель, отвечает только сторона «A», оценка — `good` или `bad`.
    pub solo: bool,
    /// Сравнение: `a`, `b`, `tie` (одинаково хороши) или `bad` (обе плохие); одиночный диалог: `good` или `bad`; `null` — оценки ещё нет.
    pub vote: Option<String>,
    pub reveal: Option<ArenaReveal>,
    /// Диалог можно продолжить: оценки нет и лимит ходов не исчерпан.
    pub can_continue: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaBattleListItem {
    pub id: i64,
    pub created_at: DateTime<Utc>,
    pub first_prompt: String,
    pub turns: i64,
    pub vote: Option<String>,
    pub model_a: Option<String>,
    pub model_b: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ArenaBattleList {
    pub items: Vec<ArenaBattleListItem>,
}

#[derive(FromRow)]
struct BattleRow {
    id: i64,
    model_a: String,
    /// `None` — одиночный диалог.
    model_b: Option<String>,
    effort_a: Option<String>,
    effort_b: Option<String>,
    system_text: String,
    vote: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(FromRow)]
struct TurnRow {
    idx: i32,
    prompt: String,
    reply_a: Option<String>,
    reply_b: Option<String>,
    error_a: Option<String>,
    error_b: Option<String>,
    usage_a: Option<Json<Usage>>,
    usage_b: Option<Json<Usage>>,
    latency_a_ms: Option<i32>,
    latency_b_ms: Option<i32>,
    cost_a: Option<f64>,
    cost_b: Option<f64>,
    created_at: DateTime<Utc>,
}

/// Колонки хода. Макрос, а не const: sqlx принимает только литералы SQL.
macro_rules! turn_cols {
    () => {
        "idx, prompt, reply_a, reply_b, error_a, error_b, usage_a, usage_b, latency_a_ms, latency_b_ms, cost_a::float8 as cost_a, cost_b::float8 as cost_b, created_at"
    };
}

fn check_prompt(text: &str) -> Result<String, ApiError> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_PROMPT_CHARS {
        return Err(ApiError::invalid(format!(
            "text must be 1..{MAX_PROMPT_CHARS} characters"
        )));
    }
    Ok(text.to_string())
}

pub async fn turns_left_today(db: &PgPool, llm: &Llm, owner_id: i64) -> Result<i64, ApiError> {
    let used: i64 = sqlx::query_scalar(
        "select count(*) from arena.turns t join arena.battles b on b.id = t.battle_id
         where b.owner_id = $1 and t.created_at > now() - interval '1 day'",
    )
    .bind(owner_id)
    .fetch_one(db)
    .await?;
    Ok((llm.config().arena_daily_turns - used).max(0))
}

pub async fn status(db: &PgPool, llm: &Llm, owner_id: i64) -> Result<ArenaStatus, ApiError> {
    let models = llm.config().models.len();
    Ok(ArenaStatus {
        ready: models >= 1,
        solo: models == 1,
        models,
        turns_left_today: turns_left_today(db, llm, owner_id).await?,
        max_turns_per_battle: MAX_TURNS,
        personas: Mascot::ALL.to_vec(),
    })
}

/// Модели диалога из подключённых: `chosen` пусто — из всех, иначе только из перечисленных (неизвестная — 400). Одна модель — одиночный диалог,
/// две и больше — случайная пара (кто окажется «A», тоже решает случайность).
fn choose<'a>(
    models: &'a [ModelSpec],
    chosen: &[String],
    r1: u64,
    r2: u64,
) -> Result<(&'a ModelSpec, Option<&'a ModelSpec>), ApiError> {
    if let Some(unknown) = chosen.iter().find(|c| !models.iter().any(|m| &m.id == *c)) {
        return Err(ApiError::invalid(format!(
            "model {unknown} is not configured"
        )));
    }
    let pool: Vec<ModelSpec> = models
        .iter()
        .filter(|m| chosen.is_empty() || chosen.contains(&m.id))
        .cloned()
        .collect();
    let by_id = |id: &str| {
        models
            .iter()
            .find(|m| m.id == id)
            .expect("model from the list")
    };
    match pool.as_slice() {
        [] => Err(ApiError::Conflict(
            "the arena needs a configured model: set the API keys in .env".into(),
        )),
        // одна модель — одиночный диалог без сравнения
        [only] => Ok((by_id(&only.id), None)),
        _ => {
            let (a, b) = pick_pair(&pool, r1, r2)
                .ok_or_else(|| ApiError::internal(anyhow::anyhow!("no model pair")))?;
            Ok((by_id(&a.id), Some(by_id(&b.id))))
        }
    }
}

/// Пара разных моделей по двум случайным числам; какая окажется «A», тоже решает случайность.
pub(super) fn pick_pair(
    models: &[ModelSpec],
    r1: u64,
    r2: u64,
) -> Option<(&ModelSpec, &ModelSpec)> {
    let n = models.len() as u64;
    if n < 2 {
        return None;
    }
    let a = (r1 % n) as usize;
    let mut b = (r2 % (n - 1)) as usize;
    if b >= a {
        b += 1;
    }
    Some((&models[a], &models[b]))
}

fn random_u64() -> Result<u64, ApiError> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| ApiError::internal(anyhow::anyhow!("random: {e}")))?;
    Ok(u64::from_le_bytes(bytes))
}

/// История одной стороны: её собственные прошлые ответы. Если прошлый ход у неё не удался, продолжить её диалог нельзя.
fn history(past: &[TurnRow], side_a: bool, prompt: &str) -> Result<Vec<Turn>, String> {
    let mut turns = Vec::new();
    for t in past {
        let reply = if side_a { &t.reply_a } else { &t.reply_b };
        let Some(reply) = reply else {
            return Err(format!(
                "в ходе {} эта сторона не ответила, продолжить её диалог нельзя",
                t.idx
            ));
        };
        turns.push(Turn {
            role: Role::User,
            text: t.prompt.clone(),
        });
        turns.push(Turn {
            role: Role::Assistant,
            text: reply.clone(),
        });
    }
    turns.push(Turn {
        role: Role::User,
        text: prompt.to_string(),
    });
    Ok(turns)
}

async fn run_side(
    llm: &Llm,
    model: &ModelSpec,
    system: &[String],
    effort: Option<&str>,
    turns: Result<Vec<Turn>, String>,
) -> Result<Reply, String> {
    let turns = turns?;
    let req = ChatRequest {
        pictures: Vec::new(),
        system: system.to_vec(),
        turns,
        max_tokens: llm.config().max_output_tokens,
        effort: effort.map(str::to_string),
    };
    llm.tagged("arena")
        .chat(model, &req)
        .await
        .map_err(|e: LlmError| e.to_string())
}

/// Один ход: оба запроса идут параллельно, результат (или ошибка) каждой стороны сохраняется. У одиночного диалога — только сторона «A».
async fn play_turn(
    db: &PgPool,
    llm: &Llm,
    battle: &BattleRow,
    past: &[TurnRow],
    prompt: &str,
) -> Result<(), ApiError> {
    let cfg = llm.config();
    let gone = || ApiError::Conflict("a model of this battle is no longer configured".into());
    let ma = cfg.model(&battle.model_a).ok_or_else(gone)?;
    let mb = match &battle.model_b {
        Some(id) => Some(cfg.model(id).ok_or_else(gone)?),
        None => None,
    };
    // Системная часть хранится одним текстом; блоки (роль, профиль) кэшируются у поставщика по отдельности.
    let blocks: Vec<String> = battle
        .system_text
        .split(context::BLOCK_SEPARATOR)
        .map(str::to_string)
        .collect();
    let (ra, rb) = tokio::join!(
        run_side(
            llm,
            ma,
            &blocks,
            battle.effort_a.as_deref(),
            history(past, true, prompt)
        ),
        async {
            match mb {
                Some(mb) => Some(
                    run_side(
                        llm,
                        mb,
                        &blocks,
                        battle.effort_b.as_deref(),
                        history(past, false, prompt),
                    )
                    .await,
                ),
                None => None,
            }
        },
    );
    let part = |r: &Result<Reply, String>, model: &ModelSpec| match r {
        Ok(reply) => (
            Some(reply.text.clone()),
            None,
            Some(Json(reply.usage)),
            Some(i32::try_from(reply.latency_ms).unwrap_or(i32::MAX)),
            reply.usage.cost(model.price),
        ),
        Err(e) => (None, Some(e.clone()), None, None, None),
    };
    let (ta, ea, ua, la, ca) = part(&ra, ma);
    // у одиночного диалога стороны «B» нет: ни ответа, ни ошибки
    let (tb, eb, ub, lb, cb) = match (&rb, mb) {
        (Some(rb), Some(mb)) => part(rb, mb),
        _ => (None, None, None, None, None),
    };
    sqlx::query(
        "insert into arena.turns (battle_id, idx, prompt, reply_a, reply_b, error_a, error_b, usage_a, usage_b, latency_a_ms, latency_b_ms, cost_a, cost_b)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::float8::numeric, $13::float8::numeric)",
    )
    .bind(battle.id)
    .bind(i32::try_from(past.len() + 1).map_err(ApiError::internal)?)
    .bind(prompt)
    .bind(ta)
    .bind(tb)
    .bind(ea)
    .bind(eb)
    .bind(ua)
    .bind(ub)
    .bind(la)
    .bind(lb)
    .bind(ca)
    .bind(cb)
    .execute(db)
    .await?;
    Ok(())
}

async fn load_battle(db: &PgPool, owner_id: i64, id: i64) -> Result<BattleRow, ApiError> {
    sqlx::query_as::<_, BattleRow>("select id, model_a, model_b, effort_a, effort_b, system_text, vote, created_at from arena.battles where id = $1 and owner_id = $2")
        .bind(id)
        .bind(owner_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| ApiError::NotFound("battle not found".into()))
}

async fn load_turns(db: &PgPool, battle_id: i64) -> Result<Vec<TurnRow>, ApiError> {
    Ok(sqlx::query_as(concat!(
        "select ",
        turn_cols!(),
        " from arena.turns where battle_id = $1 order by idx"
    ))
    .bind(battle_id)
    .fetch_all(db)
    .await?)
}

fn view(b: &BattleRow, turns: Vec<TurnRow>) -> ArenaBattle {
    let solo = b.model_b.is_none();
    // одиночный диалог не слепой: модель и расходы видны сразу
    let revealed = b.vote.is_some() || solo;
    let cost = |usage: &Option<Json<Usage>>, latency: Option<i32>, cost: Option<f64>| {
        revealed.then(|| ArenaSideCost {
            usage: usage.as_ref().map(|u| u.0),
            latency_ms: latency,
            cost,
        })
    };
    let can_continue = b.vote.is_none() && (turns.len() as i64) < MAX_TURNS;
    ArenaBattle {
        id: b.id,
        created_at: b.created_at,
        solo,
        vote: b.vote.clone(),
        reveal: revealed.then(|| ArenaReveal {
            model_a: b.model_a.clone(),
            model_b: b.model_b.clone(),
            effort_a: b.effort_a.clone(),
            effort_b: b.effort_b.clone(),
        }),
        can_continue,
        turns: turns
            .into_iter()
            .map(|t| ArenaTurn {
                idx: t.idx,
                cost_a: cost(&t.usage_a, t.latency_a_ms, t.cost_a),
                cost_b: cost(&t.usage_b, t.latency_b_ms, t.cost_b),
                a: ArenaSide {
                    text: t.reply_a,
                    error: t.error_a,
                },
                b: ArenaSide {
                    text: t.reply_b,
                    error: t.error_b,
                },
                prompt: t.prompt,
                created_at: t.created_at,
            })
            .collect(),
    }
}

async fn ensure_budget(db: &PgPool, llm: &Llm, owner_id: i64) -> Result<(), ApiError> {
    if turns_left_today(db, llm, owner_id).await? == 0 {
        return Err(ApiError::RateLimited {
            retry_after_secs: 3600,
        });
    }
    Ok(())
}

/// Новый диалог: пара моделей (или одна, если другой нет — одиночный диалог), образ маскота (у обеих сторон один), контекст из дневника
/// владельца, первый ход. Версия промпта диалога — версия образа: сводка считается по образам отдельно.
pub async fn start(
    db: &PgPool,
    llm: &Llm,
    owner_id: i64,
    text: &str,
    persona: Mascot,
    chosen: &[String],
) -> Result<ArenaBattle, ApiError> {
    let prompt = check_prompt(text)?;
    let (a, b) = choose(&llm.config().models, chosen, random_u64()?, random_u64()?)?;
    ensure_budget(db, llm, owner_id).await?;
    let system = context::build(db, owner_id, persona, RUSSIAN)
        .await?
        .join(context::BLOCK_SEPARATOR);
    // усилие обеих сторон фиксируется на диалог: оценка относится именно к нему, и кэш поставщика не сбивается между ходами
    let effort_a = if a.provider.supports_effort() {
        settings::effort_of(db, &a.id).await?
    } else {
        None
    };
    let effort_b = match b {
        Some(b) if b.provider.supports_effort() => settings::effort_of(db, &b.id).await?,
        _ => None,
    };
    let id: i64 = sqlx::query_scalar("insert into arena.battles (owner_id, model_a, model_b, effort_a, effort_b, system_text, prompt_version) values ($1, $2, $3, $4, $5, $6, $7) returning id")
        .bind(owner_id)
        .bind(&a.id)
        .bind(b.map(|b| &b.id))
        .bind(effort_a)
        .bind(effort_b)
        .bind(&system)
        .bind(anime_mascots::chat::version(persona))
        .fetch_one(db)
        .await?;
    let battle = load_battle(db, owner_id, id).await?;
    play_turn(db, llm, &battle, &[], &prompt).await?;
    get(db, owner_id, id).await
}

/// Следующий ход в неоценённом диалоге: каждая сторона продолжает свой собственный разговор.
pub async fn continue_battle(
    db: &PgPool,
    llm: &Llm,
    owner_id: i64,
    id: i64,
    text: &str,
) -> Result<ArenaBattle, ApiError> {
    let prompt = check_prompt(text)?;
    let battle = load_battle(db, owner_id, id).await?;
    if battle.vote.is_some() {
        return Err(ApiError::Conflict("the battle is already rated".into()));
    }
    let past = load_turns(db, id).await?;
    if past.len() as i64 >= MAX_TURNS {
        return Err(ApiError::Conflict(format!(
            "a battle has at most {MAX_TURNS} turns"
        )));
    }
    ensure_budget(db, llm, owner_id).await?;
    play_turn(db, llm, &battle, &past, &prompt).await?;
    get(db, owner_id, id).await
}

/// Оценка диалога: раскрывает модели и закрывает диалог. Сравнение оценивается `a`, `b`, `tie` или `bad`, одиночный диалог — `good` или `bad`.
pub async fn vote(
    db: &PgPool,
    owner_id: i64,
    id: i64,
    vote: &str,
) -> Result<ArenaBattle, ApiError> {
    let solo = load_battle(db, owner_id, id).await?.model_b.is_none();
    let allowed: &[&str] = if solo {
        &["good", "bad"]
    } else {
        &["a", "b", "tie", "bad"]
    };
    if !allowed.contains(&vote) {
        return Err(ApiError::invalid(if solo {
            "a solo battle is rated good or bad"
        } else {
            "vote must be a, b, tie or bad"
        }));
    }
    let done = sqlx::query("update arena.battles set vote = $3, voted_at = now() where id = $1 and owner_id = $2 and vote is null")
        .bind(id)
        .bind(owner_id)
        .bind(vote)
        .execute(db)
        .await?;
    if done.rows_affected() == 0 {
        // нет такого диалога или уже оценён
        load_battle(db, owner_id, id).await?;
        return Err(ApiError::Conflict("the battle is already rated".into()));
    }
    get(db, owner_id, id).await
}

pub async fn get(db: &PgPool, owner_id: i64, id: i64) -> Result<ArenaBattle, ApiError> {
    let battle = load_battle(db, owner_id, id).await?;
    let turns = load_turns(db, id).await?;
    Ok(view(&battle, turns))
}

/// Последние диалоги владельца; модели названы только у оценённых.
pub async fn list(db: &PgPool, owner_id: i64) -> Result<ArenaBattleList, ApiError> {
    #[derive(FromRow)]
    struct Row {
        id: i64,
        created_at: DateTime<Utc>,
        first_prompt: String,
        turns: i64,
        vote: Option<String>,
        model_a: String,
        model_b: Option<String>,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "select b.id, b.created_at, b.vote, b.model_a, b.model_b,
                (select t.prompt from arena.turns t where t.battle_id = b.id order by t.idx limit 1) as first_prompt,
                (select count(*) from arena.turns t where t.battle_id = b.id) as turns
         from arena.battles b where b.owner_id = $1 order by b.id desc limit 50",
    )
    .bind(owner_id)
    .fetch_all(db)
    .await?;
    Ok(ArenaBattleList {
        items: rows
            .into_iter()
            .map(|r| {
                let rated = r.vote.is_some() || r.model_b.is_none();
                ArenaBattleListItem {
                    id: r.id,
                    created_at: r.created_at,
                    first_prompt: r.first_prompt,
                    turns: r.turns,
                    model_a: rated.then_some(r.model_a),
                    model_b: if rated { r.model_b } else { None },
                    vote: r.vote,
                }
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::llm::Provider;

    fn models(n: usize) -> Vec<ModelSpec> {
        (0..n)
            .map(|i| ModelSpec {
                id: format!("m{i}"),
                provider: Provider::Anthropic,
                model: format!("m{i}"),
                price: None,
            })
            .collect()
    }

    #[test]
    fn a_pair_never_repeats_a_model_and_every_ordered_pair_is_reachable() {
        let ms = models(3);
        let mut seen = std::collections::BTreeSet::new();
        for r1 in 0..3 {
            for r2 in 0..2 {
                let (a, b) = pick_pair(&ms, r1, r2).unwrap();
                assert_ne!(a.id, b.id);
                seen.insert((a.id.clone(), b.id.clone()));
            }
        }
        assert_eq!(seen.len(), 6, "{seen:?}");
    }

    #[test]
    fn chosen_models_narrow_the_pair_and_one_chosen_model_is_a_solo_battle() {
        let ms = models(3);
        let (a, b) = choose(&ms, &[], 0, 0).unwrap();
        assert!(b.is_some_and(|b| b.id != a.id));
        let (a, b) = choose(&ms, &["m2".to_string()], 5, 7).unwrap();
        assert_eq!((a.id.as_str(), b.map(|b| b.id.as_str())), ("m2", None));
        for r in 0..4 {
            let (a, b) = choose(&ms, &["m0".to_string(), "m2".to_string()], r, r + 1).unwrap();
            let mut pair = [a.id.as_str(), b.unwrap().id.as_str()];
            pair.sort_unstable();
            assert_eq!(pair, ["m0", "m2"]);
        }
        assert!(choose(&ms, &["nope".to_string()], 0, 0).is_err());
        assert!(choose(&[], &[], 0, 0).is_err());
    }

    #[test]
    fn fewer_than_two_models_give_no_pair() {
        assert!(pick_pair(&models(0), 1, 1).is_none());
        assert!(pick_pair(&models(1), 1, 1).is_none());
    }
}
