//! Опрос моделей: каждая видит кадры каждого тайтла дважды в разном порядке и отвечает номерами. Опрос идёт в фоне; ответ пишется сразу, поэтому
//! после обрыва или сбоя поставщика повторный запуск спрашивает только то, чего не хватает.

use std::{
    collections::HashSet,
    hash::{BuildHasher, RandomState},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use image::{ImageReader, Limits, codecs::jpeg::JpegEncoder, imageops::FilterType};
use sqlx::PgPool;
use tokio::task::JoinSet;

use super::{STALE_SECS, StoredFrame, StoredTitle, row, source_base};
use crate::{
    error::ApiError,
    services::{
        arena::settings::effort_of,
        images,
        llm::{ChatRequest, Llm, ModelSpec, Picture, Role, Turn, json_object},
    },
    state::AppState,
};

/// Сколько лучших кадров просим у модели.
pub const BEST: usize = 3;
const MAX_MODELS: usize = 4;
/// Меньше кадров выбирать не из чего.
const MIN_FRAMES: usize = 6;
/// Размер кадра для модели: видно лица и смаз, а запрос из двенадцати кадров остаётся около мегабайта.
const SIDE: (u32, u32) = (960, 540);
/// Запас под размышления: у части моделей они не выключаются и входят в ответ.
const MAX_TOKENS: u32 = 32_000;
const PATIENCE: Duration = Duration::from_secs(300);

fn prompt(title: &str, frames: usize) -> String {
    format!(
        r#"Выше {frames} пронумерованных кадров из аниме «{title}». Мы делаем пост с советом посмотреть его и ищем кадр, который заинтересует человека, ещё не видевшего это аниме.

Выбери {BEST} лучших кадра. Хороший кадр сразу понятен и выразителен: видно лицо, эмоцию, действие или красивое место, композиция собранная. Плохой — тёмный, пустой, смазанный, снятый со спины или случайный: угол комнаты, деталь, переход между сценами, титры и надписи.

Отдельно перечисли кадры, которые показывать нельзя: нагота, бельё, откровенная поза, кровь, увечья, труп. Таких кадров может не быть.

Сравнивай кадры между собой; порядок номеров ничего не значит. Ответь только JSON:
{{"best": [номера трёх лучших, лучший первым], "unfit": [номера кадров, которые показывать нельзя]}}"#
    )
}

/// Ответ модели: номера → кадры в том порядке, в каком их показали. Выдуманные номера и повторы отбрасываем.
fn read(text: &str, shown: &[&StoredFrame]) -> Result<(Vec<String>, Vec<String>), String> {
    let json = json_object(text)?;
    let list = |key: &str| {
        let mut ids: Vec<String> = Vec::new();
        for v in json[key].as_array().into_iter().flatten() {
            let n = v.as_u64().or_else(|| v.as_str()?.trim().parse().ok());
            let frame = n.and_then(|n| shown.get(usize::try_from(n).ok()?.checked_sub(1)?));
            if let Some(f) = frame.filter(|f| !ids.contains(&f.id)) {
                ids.push(f.id.clone());
            }
        }
        ids
    };
    let mut best = list("best");
    best.truncate(BEST);
    if best.is_empty() {
        return Err("the answer names no frame".into());
    }
    Ok((best, list("unfit")))
}

/// Кадр, уменьшенный для модели, в base64.
fn shrink(data: &[u8]) -> Option<String> {
    let mut reader = ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8000);
    limits.max_image_height = Some(8000);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .ok()?
        .resize(SIDE.0, SIDE.1, FilterType::Triangle);
    let mut out = Vec::new();
    img.to_rgb8()
        .write_with_encoder(JpegEncoder::new_with_quality(&mut out, 82))
        .ok()?;
    Some(BASE64.encode(out))
}

/// Картинки тайтла: скачаны, уменьшены, в порядке набора. Недоступный кадр пропускаем.
async fn pictures(
    title: &StoredTitle,
    base: Option<&str>,
) -> Vec<(StoredFrame, std::sync::Arc<str>)> {
    let Ok(client) = images::client(Duration::from_secs(20)) else {
        return Vec::new();
    };
    let tasks: Vec<_> = title
        .frames
        .iter()
        .map(|f| {
            let (client, src, base) = (client.clone(), f.url.clone(), base.map(str::to_owned));
            tokio::spawn(async move {
                let data = images::fetch_from(client, src, base.as_deref()).await?;
                tokio::task::spawn_blocking(move || shrink(&data))
                    .await
                    .ok()?
            })
        })
        .collect();
    let mut out = Vec::new();
    for (frame, task) in title.frames.iter().zip(tasks) {
        if let Ok(Some(data)) = task.await {
            out.push((frame.clone(), data.into()));
        }
    }
    out
}

struct Outcome {
    best: Vec<String>,
    unfit: Vec<String>,
    latency_ms: i64,
}

async fn one(
    llm: &Llm,
    model: &ModelSpec,
    effort: Option<String>,
    title: &str,
    mut frames: Vec<(StoredFrame, std::sync::Arc<str>)>,
) -> Result<Outcome, String> {
    let order = RandomState::new();
    frames.sort_by_key(|(f, _)| order.hash_one(&f.id));
    let shown: Vec<&StoredFrame> = frames.iter().map(|(f, _)| f).collect();
    let request = ChatRequest {
        system: Vec::new(),
        turns: vec![Turn {
            role: Role::User,
            text: prompt(title, frames.len()),
        }],
        pictures: frames
            .iter()
            .enumerate()
            .map(|(i, (_, data))| Picture {
                label: format!("Кадр {}", i + 1),
                mime: "image/jpeg",
                data: data.clone(),
            })
            .collect(),
        max_tokens: MAX_TOKENS,
        effort,
    };
    let reply = tokio::time::timeout(PATIENCE, llm.chat(model, &request))
        .await
        .map_err(|_| "no answer in five minutes".to_string())?
        .map_err(|e| e.to_string())?;
    let (best, unfit) = read(&reply.text, &shown)?;
    Ok(Outcome {
        best,
        unfit,
        latency_ms: reply.latency_ms,
    })
}

async fn save(
    db: &PgPool,
    test: i64,
    model: &str,
    title: i64,
    pass: i16,
    got: Result<Outcome, String>,
) -> Result<(), ApiError> {
    let (best, unfit, latency, error) = match got {
        Ok(o) => (o.best, o.unfit, Some(o.latency_ms), None),
        Err(e) => (
            vec![],
            vec![],
            None,
            Some(e.chars().take(300).collect::<String>()),
        ),
    };
    let mut tx = db.begin().await?;
    sqlx::query(
        "insert into arena.frame_answers (test_id, model, title_id, pass, best, unfit, latency_ms, error)
         values ($1, $2, $3, $4, $5, $6, $7, $8)
         on conflict (test_id, model, title_id, pass) do update
         set best = excluded.best, unfit = excluded.unfit, latency_ms = excluded.latency_ms, error = excluded.error, created_at = now()",
    )
    .bind(test)
    .bind(model)
    .bind(title)
    .bind(pass)
    .bind(best)
    .bind(unfit)
    .bind(latency)
    .bind(error)
    .execute(&mut *tx)
    .await?;
    sqlx::query("update arena.frame_tests set running_since = now() where id = $1")
        .bind(test)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Модель и то, на что она уже ответила.
struct Asked {
    model: ModelSpec,
    effort: Option<String>,
    /// Тайтл и номер показа.
    done: HashSet<(i64, i16)>,
}

struct Job {
    db: PgPool,
    llm: Llm,
    base: Option<String>,
    test: i64,
    models: Vec<Asked>,
}

async fn run(job: &Job, titles: &[StoredTitle]) -> Result<(), ApiError> {
    for title in titles {
        let left: Vec<_> = job
            .models
            .iter()
            .flat_map(|a| {
                [1i16, 2]
                    .into_iter()
                    .filter(|pass| !a.done.contains(&(title.title_id, *pass)))
                    .map(move |pass| (a.model.clone(), a.effort.clone(), pass))
            })
            .collect();
        if left.is_empty() {
            continue;
        }
        let frames = pictures(title, job.base.as_deref()).await;
        let mut asks = JoinSet::new();
        for (model, effort, pass) in left {
            let (llm, frames, name) = (job.llm.clone(), frames.clone(), title.name.clone());
            asks.spawn(async move {
                let got = if frames.len() < MIN_FRAMES {
                    Err("the source did not give the pictures".to_string())
                } else {
                    one(&llm, &model, effort, &name, frames).await
                };
                (model.id, pass, got)
            });
        }
        while let Some(done) = asks.join_next().await {
            let (model, pass, got) = done.map_err(ApiError::internal)?;
            save(&job.db, job.test, &model, title.title_id, pass, got).await?;
        }
    }
    Ok(())
}

/// Запускает опрос выбранных моделей и сразу возвращается. С первого запуска отметки закрыты; неудавшиеся ответы спрашиваются заново.
pub async fn ask(state: &AppState, id: i64, models: &[String]) -> Result<(), ApiError> {
    let llm = state.models().await?.tagged("arena").within(PATIENCE);
    let ids: HashSet<&String> = models.iter().collect();
    if ids.is_empty() || ids.len() > MAX_MODELS {
        return Err(ApiError::invalid(format!(
            "choose from 1 to {MAX_MODELS} models"
        )));
    }
    let mut chosen = Vec::new();
    for id in ids {
        let model = llm
            .config()
            .model(id)
            .ok_or_else(|| ApiError::NotFound("model is not configured".into()))?
            .clone();
        let effort = effort_of(&state.db, id).await?;
        chosen.push((model, effort));
    }
    let test = row(&state.db, id).await?;
    if !super::ready(&test.marks) {
        return Err(ApiError::Conflict(
            "mark at least one good and one bad frame first".into(),
        ));
    }
    let started = sqlx::query(
        "update arena.frame_tests set asked_at = coalesce(asked_at, now()), running_since = now()
         where id = $1 and (running_since is null or running_since <= now() - make_interval(secs => $2))",
    )
    .bind(id)
    .bind(STALE_SECS)
    .execute(&state.db)
    .await?
    .rows_affected();
    if started == 0 {
        return Err(ApiError::Conflict(
            "the models are already answering".into(),
        ));
    }
    let done: Vec<(String, i64, i16)> = sqlx::query_as(
        "select model, title_id, pass from arena.frame_answers where test_id = $1 and error is null",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    let job = Job {
        db: state.db.clone(),
        llm,
        base: source_base(state),
        test: id,
        models: chosen
            .into_iter()
            .map(|(model, effort)| {
                let done = done
                    .iter()
                    .filter(|d| d.0 == model.id)
                    .map(|d| (d.1, d.2))
                    .collect();
                Asked {
                    model,
                    effort,
                    done,
                }
            })
            .collect(),
    };
    tokio::spawn(async move {
        if let Err(e) = run(&job, &test.titles).await {
            tracing::warn!(test = id, error = ?e, "frame test stopped");
        }
        let _ = sqlx::query("update arena.frame_tests set running_since = null where id = $1")
            .bind(id)
            .execute(&job.db)
            .await;
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_become_frames_and_invented_ones_are_dropped() {
        let frames: Vec<StoredFrame> = ["x", "y", "z"]
            .map(|id| StoredFrame {
                id: id.into(),
                url: String::new(),
                preview: String::new(),
            })
            .to_vec();
        let shown: Vec<&StoredFrame> = frames.iter().rev().collect();
        let (best, unfit) = read(
            "Вот:\n```json\n{\"best\": [1, \"3\", 1, 0, 9], \"unfit\": [2]}\n```",
            &shown,
        )
        .unwrap();
        assert_eq!(
            (best, unfit),
            (vec!["z".into(), "x".into()], vec!["y".to_string()])
        );
        assert!(read(r#"{"best": [], "unfit": [1]}"#, &shown).is_err());
        assert!(read("не знаю", &shown).is_err());
    }

    #[test]
    fn a_frame_is_shrunk_to_a_jpeg_and_garbage_is_skipped() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(1920, 1080)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let small = BASE64.decode(shrink(png.get_ref()).unwrap()).unwrap();
        let img = image::load_from_memory_with_format(&small, image::ImageFormat::Jpeg).unwrap();
        assert_eq!((img.width(), img.height()), SIDE);
        assert_eq!(shrink(b"<html>"), None);
    }
}
