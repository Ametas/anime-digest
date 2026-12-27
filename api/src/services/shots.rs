//! Кадры из аниме и их выбор моделью. Одно место для проверки моделей в админке (`arena::frames`) и слайдов канала (`editorial::slides`): они спрашивают
//! одинаково, поэтому итоги проверки говорят и о постах.

use std::{
    collections::HashSet,
    hash::{BuildHasher, RandomState},
    sync::Arc,
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use image::{ImageReader, Limits, codecs::jpeg::JpegEncoder, imageops::FilterType};
use serde::{Deserialize, Serialize};

use super::{
    images,
    llm::{ChatRequest, Llm, ModelSpec, Picture, Role, Turn, json_object},
    providers::{ProvidersConfig, Screenshot},
};

/// Источник кадров.
pub(crate) const SOURCE: &str = "shikimori";
/// Сколько кадров тайтла показываем модели.
pub(crate) const FRAMES: usize = 12;
/// Сколько лучших кадров просим у модели.
pub(crate) const BEST: usize = 3;
/// Меньше кадров выбирать не из чего.
pub(crate) const MIN_FRAMES: usize = 6;
/// Размер кадра для модели: видно лица и смаз, а запрос из двенадцати кадров остаётся около мегабайта.
const SIDE: (u32, u32) = (960, 540);
/// Запас под размышления: у части моделей они не выключаются и входят в ответ.
const MAX_TOKENS: u32 = 32_000;
/// Дольше ответа не ждём.
pub(crate) const PATIENCE: Duration = Duration::from_secs(300);

/// Кадр: снимок записи источника.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Shot {
    pub id: String,
    /// Полный размер.
    pub url: String,
    /// Уменьшенный, для сетки.
    pub preview: String,
}

/// Кадр и его уменьшенная копия в base64.
pub(crate) type Loaded = (Shot, Arc<str>);

/// Адрес API источника из настроек: картинкам с него доверяем.
pub(crate) fn base(config: &ProvidersConfig) -> Option<String> {
    config.settings(SOURCE).map(|s| s.base_url.clone())
}

/// Кадры через равные промежутки, не больше [`FRAMES`]: подряд идущие часто из одной сцены.
pub(crate) fn spread(shots: &[Screenshot]) -> Vec<Shot> {
    let count = shots.len().min(FRAMES);
    (0..count)
        .map(|i| &shots[i * shots.len() / count])
        .map(|s| Shot {
            id: s.id.clone(),
            url: s.url.clone(),
            preview: s.preview.clone(),
        })
        .collect()
}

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
fn read(text: &str, shown: &[&Shot]) -> Result<(Vec<String>, Vec<String>), String> {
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

/// Картинки для модели: скачаны, уменьшены, порядок прежний. Недоступный кадр пропускаем.
pub(crate) async fn pictures(shots: &[Shot], base: Option<&str>) -> Vec<Loaded> {
    let Ok(client) = images::client(Duration::from_secs(20)) else {
        return Vec::new();
    };
    let tasks: Vec<_> = shots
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
    for (frame, task) in shots.iter().zip(tasks) {
        if let Ok(Some(data)) = task.await {
            out.push((frame.clone(), data.into()));
        }
    }
    out
}

/// Ответ модели о кадрах тайтла.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Choice {
    /// Лучшие, первый — самый удачный.
    pub best: Vec<String>,
    /// Показывать нельзя.
    pub unfit: Vec<String>,
    pub latency_ms: i64,
}

/// Спрашивает модель, какие кадры лучшие. Порядок каждый раз случайный: иначе место в списке подменяло бы выбор.
pub(crate) async fn choose(
    llm: &Llm,
    model: &ModelSpec,
    effort: Option<String>,
    title: &str,
    mut frames: Vec<Loaded>,
) -> Result<Choice, String> {
    let order = RandomState::new();
    frames.sort_by_key(|(f, _)| order.hash_one(&f.id));
    let shown: Vec<&Shot> = frames.iter().map(|(f, _)| f).collect();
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
    Ok(Choice {
        best,
        unfit,
        latency_ms: reply.latency_ms,
    })
}

/// Кто выбрал кадр.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picked {
    /// Обе модели назвали его среди лучших.
    Both,
    Main,
    Second,
}

/// Кадр для слайда по ответам двух моделей. Главная решает, вторая подтверждает её выбор, заменяет, если та не ответила, и вместе с ней снимает кадры,
/// которые показывать нельзя: хватает одного голоса.
pub(crate) fn decide(main: Option<&Choice>, second: Option<&Choice>) -> Option<(String, Picked)> {
    let banned: HashSet<&String> = [main, second]
        .into_iter()
        .flatten()
        .flat_map(|c| &c.unfit)
        .collect();
    let fit = |c: Option<&Choice>| -> Vec<String> {
        c.into_iter()
            .flat_map(|c| &c.best)
            .filter(|id| !banned.contains(id))
            .cloned()
            .collect()
    };
    let (main, second) = (fit(main), fit(second));
    if let Some(both) = main.iter().find(|id| second.contains(id)) {
        return Some((both.clone(), Picked::Both));
    }
    let first = |list: &[String], by| list.first().map(|id| (id.clone(), by));
    first(&main, Picked::Main).or_else(|| first(&second, Picked::Second))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_spread_over_the_whole_list_without_repeats() {
        for n in [0, 3, 12, 13, 40, 75] {
            let shots: Vec<Screenshot> = (0..n)
                .map(|i| Screenshot {
                    id: i.to_string(),
                    url: String::new(),
                    preview: String::new(),
                })
                .collect();
            let ids: Vec<usize> = spread(&shots)
                .iter()
                .map(|f| f.id.parse().unwrap())
                .collect();
            assert_eq!(ids.len(), n.min(FRAMES));
            assert!(ids.windows(2).all(|w| w[0] < w[1]), "{n}: {ids:?}");
            assert!(n < FRAMES || ids[FRAMES - 1] >= n * 10 / 12, "{n}: {ids:?}");
        }
    }

    #[test]
    fn the_main_model_decides_and_either_can_ban() {
        let choice = |best: &[&str], unfit: &[&str]| Choice {
            best: best.iter().map(|s| s.to_string()).collect(),
            unfit: unfit.iter().map(|s| s.to_string()).collect(),
            latency_ms: 0,
        };
        let pick =
            |main: Option<Choice>, second: Option<Choice>| decide(main.as_ref(), second.as_ref());
        let got = |id: &str, by| Some((id.to_string(), by));
        let (a, b) = (choice(&["1", "2", "3"], &[]), choice(&["3", "2", "9"], &[]));
        // совпали на 2 и 3: первым у главной стоит 2
        assert_eq!(
            pick(Some(a.clone()), Some(b.clone())),
            got("2", Picked::Both)
        );
        assert_eq!(
            pick(Some(a.clone()), Some(choice(&["8"], &[]))),
            got("1", Picked::Main)
        );
        assert_eq!(pick(Some(a.clone()), None), got("1", Picked::Main));
        assert_eq!(pick(None, Some(b)), got("3", Picked::Second));
        // запрет второй модели сильнее выбора главной
        assert_eq!(
            pick(Some(a.clone()), Some(choice(&["8"], &["1"]))),
            got("2", Picked::Main)
        );
        assert_eq!(
            pick(Some(a), Some(choice(&["8"], &["1", "2", "3"]))),
            got("8", Picked::Second)
        );
        assert_eq!(pick(None, None), None);
    }

    #[test]
    fn numbers_become_frames_and_invented_ones_are_dropped() {
        let frames: Vec<Shot> = ["x", "y", "z"]
            .map(|id| Shot {
                id: id.into(),
                url: String::new(),
                preview: String::new(),
            })
            .to_vec();
        let shown: Vec<&Shot> = frames.iter().rev().collect();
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
