//! Вопрос маскоту как фоновая работа. Модель думает до нескольких минут, а прокси перед сайтом рвёт долгий запрос, и у телефона пропадает связь. Поэтому
//! вопрос принимается сразу, отвечает отдельная задача, а страница забирает готовое по номеру. Номер придумывает страница: повтор того же вопроса
//! после обрыва присоединяется к начатому и второй ход не тратит.
//!
//! Ответ лежит в Redis [`KEEP_SECS`] и исчезает сам: переписку не храним. Незаконченные вопросы записаны рядом (`open`): кто снял отметку, тот и
//! отвечает за ход, поэтому вернуть его дважды нельзя, а после перезапуска API видно, кому его вернуть.

use redis::aio::ConnectionManager;
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use super::ai_chat::{self, AiAsk, AiReply, FEATURE};
use crate::{error::ApiError, services::entitlements, state::AppState};

/// Сколько ответ ждёт страницу. Дольше самого долгого ответа модели.
pub const KEEP_SECS: i64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AiAnswerStatus {
    Pending,
    Done,
    /// Модель не ответила, ход возвращён. Тот же вопрос с тем же номером можно задать снова.
    Failed,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AiAnswer {
    pub id: Uuid,
    pub status: AiAnswerStatus,
    /// Ответ маскота; есть только у `done`.
    pub reply: Option<AiReply>,
}

impl AiAnswer {
    fn json(id: Uuid, status: AiAnswerStatus, reply: Option<AiReply>) -> Result<String, ApiError> {
        serde_json::to_string(&Self { id, status, reply }).map_err(ApiError::internal)
    }
}

/// Один вопрос в Redis.
struct Slot {
    redis: ConnectionManager,
    prefix: String,
    user_id: i64,
    id: Uuid,
}

impl Slot {
    fn new(redis: &ConnectionManager, prefix: &str, user_id: i64, id: Uuid) -> Self {
        Self {
            redis: redis.clone(),
            prefix: prefix.to_string(),
            user_id,
            id,
        }
    }

    fn key(&self) -> String {
        format!("{}ai:q:{}:{}", self.prefix, self.user_id, self.id)
    }

    fn field(&self) -> String {
        format!("{}:{}", self.user_id, self.id)
    }

    /// Занимает номер. Вопрос уже идёт или отвечен — возвращает его состояние; неудавшийся начинается заново.
    async fn take(&mut self) -> Result<Option<String>, ApiError> {
        const SCRIPT: &str = "local now = redis.call('GET', KEYS[1])
            if now and now ~= ARGV[2] then return now end
            redis.call('SET', KEYS[1], ARGV[1], 'EX', tonumber(ARGV[3]))
            redis.call('HSET', KEYS[2], ARGV[4], 1)
            return false";
        redis::Script::new(SCRIPT)
            .key(self.key())
            .key(open_key(&self.prefix))
            .arg(AiAnswer::json(self.id, AiAnswerStatus::Pending, None)?)
            .arg(AiAnswer::json(self.id, AiAnswerStatus::Failed, None)?)
            .arg(KEEP_SECS)
            .arg(self.field())
            .invoke_async(&mut self.redis)
            .await
            .map_err(ApiError::internal)
    }

    async fn read(&mut self) -> Result<Option<String>, ApiError> {
        redis::cmd("GET")
            .arg(self.key())
            .query_async(&mut self.redis)
            .await
            .map_err(ApiError::internal)
    }

    async fn write(&mut self, answer: String) -> Result<(), ApiError> {
        redis::cmd("SET")
            .arg(self.key())
            .arg(answer)
            .arg("EX")
            .arg(KEEP_SECS)
            .query_async(&mut self.redis)
            .await
            .map_err(ApiError::internal)
    }

    /// Снимает отметку «идёт»; `true` — снял именно этот вызов.
    async fn close(&mut self) -> Result<bool, ApiError> {
        let removed: i64 = redis::cmd("HDEL")
            .arg(open_key(&self.prefix))
            .arg(self.field())
            .query_async(&mut self.redis)
            .await
            .map_err(ApiError::internal)?;
        Ok(removed == 1)
    }

    /// Вопрос не принят (например, кончился лимит): номер снова свободен.
    async fn drop_question(&mut self) -> Result<(), ApiError> {
        self.close().await?;
        redis::cmd("DEL")
            .arg(self.key())
            .query_async(&mut self.redis)
            .await
            .map_err(ApiError::internal)
    }

    /// Ответа не будет: ход возвращаем до того, как страница увидит отказ и спросит остаток.
    async fn fail(&mut self, db: &PgPool) -> Result<(), ApiError> {
        if self.close().await? {
            let mut conn = db.acquire().await?;
            entitlements::release_conn(&mut conn, self.user_id, FEATURE, 1).await?;
        }
        self.write(AiAnswer::json(self.id, AiAnswerStatus::Failed, None)?)
            .await
    }

    async fn done(&mut self, reply: AiReply) -> Result<(), ApiError> {
        self.write(AiAnswer::json(self.id, AiAnswerStatus::Done, Some(reply))?)
            .await?;
        self.close().await?;
        Ok(())
    }
}

fn open_key(prefix: &str) -> String {
    format!("{prefix}ai:open")
}

/// Принимает вопрос и возвращает его состояние (JSON [`AiAnswer`]). Приём идёт своей задачей: если страница отключится посреди него, ход не останется
/// списанным без ответа.
pub async fn ask(state: &AppState, user_id: i64, req: AiAsk) -> Result<String, ApiError> {
    let state = state.clone();
    tokio::spawn(async move { accept(state, user_id, req).await })
        .await
        .map_err(ApiError::internal)?
}

async fn accept(state: AppState, user_id: i64, req: AiAsk) -> Result<String, ApiError> {
    let llm = state.models().await?;
    let mut slot = Slot::new(&state.redis, &state.config.rate.prefix, user_id, req.id);
    let question = ai_chat::check(&state.db, &llm, req).await?;
    if let Some(known) = slot.take().await? {
        return Ok(known);
    }
    let used = match entitlements::consume(&state.db, user_id, FEATURE, None).await {
        Ok(used) => used,
        Err(e) => {
            slot.drop_question().await?;
            return Err(e);
        }
    };
    let pending = AiAnswer::json(slot.id, AiAnswerStatus::Pending, None)?;
    tokio::spawn(async move {
        let work = {
            let state = state.clone();
            // своя задача: паника в ответе не должна оставить вопрос вечно «идущим»
            tokio::spawn(async move {
                let secret = &state.config.payload_secret;
                ai_chat::answer(&state.db, &llm, secret, user_id, question, used.remaining).await
            })
        };
        let saved = match work.await.map_err(ApiError::internal).flatten() {
            Ok(reply) => slot.done(reply).await,
            Err(e) => {
                tracing::warn!(error = ?e, "ai chat: no answer, the turn is returned");
                slot.fail(&state.db).await
            }
        };
        if let Err(e) = saved {
            tracing::error!(error = ?e, "ai chat: cannot store the answer");
        }
    });
    Ok(pending)
}

/// Состояние вопроса (JSON [`AiAnswer`]). Чужой, неизвестный и истёкший номер не различаются.
pub async fn get(state: &AppState, user_id: i64, id: Uuid) -> Result<String, ApiError> {
    Slot::new(&state.redis, &state.config.rate.prefix, user_id, id)
        .read()
        .await?
        .ok_or_else(|| ApiError::NotFound("question not found".into()))
}

/// При запуске: вопросы, оборванные прошлым перезапуском. Ответа на них не будет, ходы возвращаем.
pub async fn fail_interrupted(
    db: &PgPool,
    redis: &ConnectionManager,
    prefix: &str,
) -> Result<usize, ApiError> {
    let open: Vec<String> = redis::cmd("HKEYS")
        .arg(open_key(prefix))
        .query_async(&mut redis.clone())
        .await
        .map_err(ApiError::internal)?;
    let mut failed = 0;
    for field in open {
        let Some((Ok(user_id), Ok(id))) = field
            .split_once(':')
            .map(|(user, id)| (user.parse(), id.parse()))
        else {
            continue;
        };
        Slot::new(redis, prefix, user_id, id).fail(db).await?;
        failed += 1;
    }
    Ok(failed)
}
