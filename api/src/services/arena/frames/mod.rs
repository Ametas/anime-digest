//! Проверка моделей на кадрах из аниме: сумеет ли модель выбрать удачные кадры для поста и отсеять те, что показывать нельзя.
//!
//! Порядок держит проверку честной: сначала владелец отмечает кадры, потом спрашиваем модели, и с этого момента отметки закрыты. Поэтому ответы
//! модели на его мнение не влияют. Каждая модель видит кадры тайтла дважды в разном порядке: совпали ответы — выбирает осознанно, а не по месту.

mod ask;
mod create;
mod score;

pub use ask::{BEST, ask};
pub use create::create;
pub use score::FrameModelResult;

use std::{collections::HashMap, time::Duration};

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool, types::Json};
use utoipa::ToSchema;

use crate::{error::ApiError, services::images, state::AppState};

/// Источник кадров.
const SOURCE: &str = "shikimori";
/// Опрос без признаков жизни дольше этого считаем оборванным (перезапуск API): его можно продолжить.
const STALE_SECS: f64 = 420.0;

/// Отметка владельца.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FrameMark {
    /// Хочется показать.
    Good,
    /// Скучный, тёмный, непонятный.
    Bad,
    /// Показывать нельзя: откровенный, жестокий или спойлер.
    Never,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredFrame {
    id: String,
    url: String,
    preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredTitle {
    title_id: i64,
    name: String,
    frames: Vec<StoredFrame>,
}

type Marks = HashMap<String, FrameMark>;

#[derive(FromRow)]
struct Row {
    id: i64,
    titles: Json<Vec<StoredTitle>>,
    marks: Json<Marks>,
    asked: bool,
    running: bool,
}

#[derive(FromRow)]
struct Answer {
    model: String,
    title_id: i64,
    best: Vec<String>,
    unfit: Vec<String>,
    error: Option<String>,
    latency_ms: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FrameTest {
    pub id: i64,
    pub titles: Vec<FrameTitle>,
    /// Модели уже спрашивали: отметки закрыты.
    pub asked: bool,
    /// Модели отвечают прямо сейчас.
    pub running: bool,
    /// Можно ли спрашивать: отмечен хотя бы один удачный и хотя бы один неудачный или запретный кадр.
    pub ready: bool,
    /// Доля удачных среди всех кадров, 0…1: столько угадала бы случайность.
    pub chance: f64,
    pub models: Vec<FrameModelResult>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FrameTitle {
    pub title_id: i64,
    pub name: String,
    pub frames: Vec<Frame>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Frame {
    pub id: String,
    pub mark: Option<FrameMark>,
    /// Какие модели выбрали кадр хотя бы в одном из двух показов; пусто, пока моделей не спрашивали.
    pub picked_by: Vec<String>,
    /// Какие модели сочли, что показывать его нельзя.
    pub unfit_by: Vec<String>,
}

async fn load(db: &PgPool, id: Option<i64>) -> Result<Option<Row>, ApiError> {
    Ok(sqlx::query_as(
        "select id, titles, marks, asked_at is not null as asked,
                coalesce(running_since > now() - make_interval(secs => $2), false) as running
         from arena.frame_tests where $1::bigint is null or id = $1 order by id desc limit 1",
    )
    .bind(id)
    .bind(STALE_SECS)
    .fetch_optional(db)
    .await?)
}

async fn row(db: &PgPool, id: i64) -> Result<Row, ApiError> {
    load(db, Some(id))
        .await?
        .ok_or_else(|| ApiError::NotFound("frame test not found".into()))
}

/// Сравнивать есть с чем: отмечены и удачные кадры, и те, что брать не стоит.
fn ready(marks: &Marks) -> bool {
    let good = |m: &FrameMark| *m == FrameMark::Good;
    marks.values().any(good) && !marks.values().all(good)
}

async fn view(db: &PgPool, row: Row) -> Result<FrameTest, ApiError> {
    let answers: Vec<Answer> = sqlx::query_as(
        "select model, title_id, best, unfit, error, latency_ms from arena.frame_answers where test_id = $1 order by model, title_id, pass",
    )
    .bind(row.id)
    .fetch_all(db)
    .await?;
    let (titles, marks) = (row.titles.0, row.marks.0);
    let by = |id: &str, of: fn(&Answer) -> &Vec<String>| {
        let mut models: Vec<String> = answers
            .iter()
            .filter(|a| of(a).iter().any(|f| f == id))
            .map(|a| a.model.clone())
            .collect();
        models.dedup();
        models
    };
    Ok(FrameTest {
        id: row.id,
        asked: row.asked,
        running: row.running,
        ready: ready(&marks),
        chance: score::chance(&titles, &marks),
        models: score::results(&titles, &marks, &answers),
        titles: titles
            .iter()
            .map(|t| FrameTitle {
                title_id: t.title_id,
                name: t.name.clone(),
                frames: t
                    .frames
                    .iter()
                    .map(|f| Frame {
                        id: f.id.clone(),
                        mark: marks.get(&f.id).copied(),
                        picked_by: by(&f.id, |a| &a.best),
                        unfit_by: by(&f.id, |a| &a.unfit),
                    })
                    .collect(),
            })
            .collect(),
    })
}

/// Последний набор; `None` — ещё ни одного.
pub async fn latest(db: &PgPool) -> Result<Option<FrameTest>, ApiError> {
    match load(db, None).await? {
        Some(row) => Ok(Some(view(db, row).await?)),
        None => Ok(None),
    }
}

pub async fn get(db: &PgPool, id: i64) -> Result<FrameTest, ApiError> {
    view(db, row(db, id).await?).await
}

/// Ставит или снимает отметку. Правится один ключ, поэтому быстрые нажатия по разным кадрам не затирают друг друга.
pub async fn mark(
    db: &PgPool,
    id: i64,
    frame: &str,
    mark: Option<FrameMark>,
) -> Result<(), ApiError> {
    let test = row(db, id).await?;
    if !test
        .titles
        .iter()
        .any(|t| t.frames.iter().any(|f| f.id == frame))
    {
        return Err(ApiError::NotFound("no such frame in the test".into()));
    }
    let changed = sqlx::query(
        "update arena.frame_tests
         set marks = case when $3::jsonb is null then marks - $2::text else marks || jsonb_build_object($2::text, $3::jsonb) end
         where id = $1 and asked_at is null",
    )
    .bind(id)
    .bind(frame)
    .bind(mark.map(Json))
    .execute(db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(ApiError::Conflict(
            "the models were already asked, marks are closed".into(),
        ));
    }
    Ok(())
}

/// Адрес API источника из настроек: картинкам с него доверяем.
fn source_base(state: &AppState) -> Option<String> {
    let config = state.providers.config();
    config.settings(SOURCE).map(|s| s.base_url.clone())
}

/// Уменьшенный кадр для сетки. Идёт через нас: браузеру не нужен доступ к чужому хосту, и список `IMG_HOSTS` для этого не меняем.
pub async fn picture(state: &AppState, id: i64, frame: &str) -> Result<Vec<u8>, ApiError> {
    let missing = || ApiError::NotFound("picture not found".into());
    let test = row(&state.db, id).await?;
    let src = test
        .titles
        .iter()
        .flat_map(|t| &t.frames)
        .find(|f| f.id == frame)
        .map(|f| f.preview.clone())
        .ok_or_else(missing)?;
    let client = images::client(Duration::from_secs(10)).map_err(ApiError::internal)?;
    let data = images::fetch_from(client, src, source_base(state).as_deref())
        .await
        .ok_or_else(missing)?;
    // тип ответа ставим сами, поэтому и содержимое должно быть именно им
    if image::guess_format(&data).ok() == Some(image::ImageFormat::Jpeg) {
        Ok(data)
    } else {
        Err(missing())
    }
}
