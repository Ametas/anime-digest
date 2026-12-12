//! Метрики качества разметки: что видно без ручной проверки (доля «неизвестно», доля тегов «по памяти», стоимость), что даёт проверка владельца
//! (точность), согласованность двух прогонов (одна модель дважды или две модели) и предсказание оценок владельца: помогают ли теги угадывать, что
//! ему понравится, лучше, чем одни жанры источников. Последнее — объективный тест пользы тегов, без ручного труда.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::vocab;
use crate::{error::ApiError, services::recommend::taste};

/// Теги с уверенностью ниже этой в проверку предсказания оценок не идут.
const FEATURE_CONFIDENCE: f32 = 0.5;
/// Сглаживание веса признака (как у веса жанра в профиле вкуса).
const SMOOTHING: f64 = 2.0;
/// Меньше тайтлов — корреляция ничего не значит.
const MIN_SAMPLES: usize = 8;
/// Признак, встретившийся реже, не обобщается (одно-два совпадения — шум): в прогноз он не входит ни у тегов, ни у жанров.
const MIN_FEATURE_COUNT: f64 = 3.0;
const MISSING_SHOWN: i64 = 30;

#[derive(Debug, Serialize, ToSchema)]
pub struct TagPrecision {
    pub tag: String,
    pub ru: String,
    pub ok: i64,
    pub wrong: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MissingNote {
    pub title: String,
    pub missing: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagAgreement {
    pub with_run: i64,
    /// Тайтлов, размеченных в обоих прогонах.
    pub common_titles: i64,
    /// Среднее по тайтлам пересечение флагов двух прогонов (1 — одинаковы).
    pub flags_jaccard: Option<f64>,
    /// Доля уровней, которые в обоих прогонах поставлены одинаково.
    pub level_exact: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagPredictability {
    /// Тайтлов прогона с оценкой владельца.
    pub rated_titles: i64,
    /// Корреляция предсказанного и настоящего отношения владельца по жанрам источников.
    pub genres_corr: Option<f64>,
    /// То же по тегам модели. Выше жанров — теги дают пользу.
    pub tags_corr: Option<f64>,
}

/// Причина ошибки тайтлов прогона и сколько тайтлов она задела.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorReason {
    pub reason: String,
    pub count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagRunMetrics {
    /// Размечено без ошибок.
    pub titles: i64,
    pub failed: i64,
    /// Самые частые причины ошибок (по началу текста ошибки), чаще первыми.
    pub error_reasons: Vec<ErrorReason>,
    /// Из них «данных мало».
    pub unknown: i64,
    pub avg_tags: Option<f64>,
    /// Доля тегов, поставленных по памяти, а не по описанию.
    pub memory_share: Option<f64>,
    pub cost: f64,
    pub cost_per_title: Option<f64>,
    /// Доля входных токенов, прочитанных из кэша: ноль на втором и дальше тайтлах значит, что кэш не сработал (префикс короче минимума модели или портится).
    pub cache_share: Option<f64>,
    /// Среднее токенов на тайтл: входных (без кэша) и выходных (с размышлениями модели).
    pub avg_input_tokens: Option<f64>,
    pub avg_output_tokens: Option<f64>,
    pub reviewed_titles: i64,
    pub tags_reviewed: i64,
    /// Доля верных среди проверенных тегов.
    pub precision: Option<f64>,
    /// По тегам, самые частые ошибки первыми.
    pub precision_by_tag: Vec<TagPrecision>,
    pub missing_notes: Vec<MissingNote>,
    pub agreement: Option<TagAgreement>,
    pub predictability: Option<TagPredictability>,
}

/// Корреляция Пирсона; `None`, если у одного из рядов нет разброса.
pub fn pearson(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let n = xs.len() as f64;
    if xs.len() != ys.len() || xs.len() < 2 {
        return None;
    }
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in xs.iter().zip(ys) {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx).powi(2);
        syy += (y - my).powi(2);
    }
    (sxx > 1e-12 && syy > 1e-12).then(|| sxy / (sxx * syy).sqrt())
}

/// Предсказание «каждый тайтл по остальным»: вес признака — сглаженное среднее отношения владельца к тайтлам с этим признаком (без самого
/// тайтла), прогноз — среднее весов признаков тайтла; возвращает корреляцию прогнозов с настоящим отношением.
///
/// Оговорка: на чистом шуме корреляция получается не нулевой, а отрицательной (убрали тайтл с высоким отношением — среднее по его признакам упало),
/// и тем сильнее, чем реже признаки. Поэтому числа теги/жанры сравниваем между собой, а не с нулём; ложного плюса на шуме быть не должно.
pub fn loo_correlation(samples: &[(f64, Vec<String>)]) -> Option<f64> {
    if samples.len() < MIN_SAMPLES {
        return None;
    }
    let mut totals: HashMap<&str, (f64, f64)> = HashMap::new();
    for (signal, features) in samples {
        for f in features {
            let e = totals.entry(f.as_str()).or_default();
            e.0 += signal;
            e.1 += 1.0;
        }
    }
    let predicted: Vec<f64> = samples
        .iter()
        .map(|(signal, features)| {
            let weights: Vec<f64> = features
                .iter()
                .filter_map(|f| {
                    let (sum, count) = totals[f.as_str()];
                    (count >= MIN_FEATURE_COUNT).then(|| (sum - signal) / (count - 1.0 + SMOOTHING))
                })
                .collect();
            if weights.is_empty() {
                return 0.0;
            }
            weights.iter().sum::<f64>() / weights.len() as f64
        })
        .collect();
    let actual: Vec<f64> = samples.iter().map(|(s, _)| *s).collect();
    pearson(&predicted, &actual)
}

#[derive(FromRow)]
struct Totals {
    titles: i64,
    failed: i64,
    unknown: i64,
    cost: f64,
    input: i64,
    output: i64,
    cache_read: i64,
    cache_write: i64,
}

async fn agreement(db: &PgPool, run_id: i64, other: i64) -> Result<TagAgreement, ApiError> {
    #[derive(FromRow)]
    struct TagRow {
        run_id: i64,
        title_id: i64,
        tag: String,
        level: Option<i16>,
    }
    let rows: Vec<TagRow> = sqlx::query_as(
        "select t.run_id, t.title_id, t.tag, t.level from catalog.title_tags t
         where t.run_id = any($1) and exists (select 1 from catalog.tag_run_titles a where a.run_id = $2 and a.title_id = t.title_id and a.error is null and not a.unknown)
           and exists (select 1 from catalog.tag_run_titles b where b.run_id = $3 and b.title_id = t.title_id and b.error is null and not b.unknown)",
    )
    .bind([run_id, other].to_vec())
    .bind(run_id)
    .bind(other)
    .fetch_all(db)
    .await?;
    let common: i64 = sqlx::query_scalar(
        "select count(*) from catalog.tag_run_titles a join catalog.tag_run_titles b on b.title_id = a.title_id and b.run_id = $2
         where a.run_id = $1 and a.error is null and not a.unknown and b.error is null and not b.unknown",
    )
    .bind(run_id)
    .bind(other)
    .fetch_one(db)
    .await?;
    // название → (флаги, уровни) по прогонам
    type Side = (BTreeSet<String>, BTreeMap<String, i16>);
    let mut by_title: BTreeMap<i64, (Side, Side)> = BTreeMap::new();
    for r in rows {
        let e = by_title.entry(r.title_id).or_default();
        let side = if r.run_id == run_id {
            &mut e.0
        } else {
            &mut e.1
        };
        match r.level {
            Some(l) => {
                side.1.insert(r.tag, l);
            }
            None => {
                side.0.insert(r.tag);
            }
        }
    }
    let (mut jac, mut jac_n, mut lv_same, mut lv_n) = (0.0, 0, 0, 0);
    for (a, b) in by_title.values() {
        let union = a.0.union(&b.0).count();
        if union > 0 {
            jac += a.0.intersection(&b.0).count() as f64 / union as f64;
            jac_n += 1;
        }
        for (tag, l) in &a.1 {
            if let Some(m) = b.1.get(tag) {
                lv_n += 1;
                lv_same += i64::from(l == m);
            }
        }
    }
    Ok(TagAgreement {
        with_run: other,
        common_titles: common,
        flags_jaccard: (jac_n > 0).then(|| jac / f64::from(jac_n)),
        level_exact: (lv_n > 0).then(|| lv_same as f64 / lv_n as f64),
    })
}

async fn predictability(
    db: &PgPool,
    run_id: i64,
    owner: i64,
) -> Result<Option<TagPredictability>, ApiError> {
    let profile = taste::load(db, owner).await?;
    let signals: HashMap<i64, f64> = profile
        .titles
        .iter()
        .map(|t| (t.title_id, t.signal))
        .collect();
    if signals.is_empty() {
        return Ok(None);
    }
    let ids: Vec<i64> = sqlx::query_scalar("select title_id from catalog.tag_run_titles where run_id = $1 and error is null and not unknown")
        .bind(run_id)
        .fetch_all(db)
        .await?
        .into_iter()
        .filter(|id| signals.contains_key(id))
        .collect();
    let genres: Vec<(i64, i64)> = sqlx::query_as(
        "select title_id, genre_id from catalog.title_genres where title_id = any($1)",
    )
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let tags: Vec<(i64, String, Option<i16>)> = sqlx::query_as("select title_id, tag, level from catalog.title_tags where run_id = $1 and title_id = any($2) and (confidence is null or confidence >= $3)")
        .bind(run_id)
        .bind(&ids)
        .bind(FEATURE_CONFIDENCE)
        .fetch_all(db)
        .await?;
    let (mut g, mut t): (HashMap<i64, Vec<String>>, HashMap<i64, Vec<String>>) =
        (HashMap::new(), HashMap::new());
    for (title, genre) in genres {
        g.entry(title).or_default().push(format!("g{genre}"));
    }
    for (title, tag, level) in tags {
        t.entry(title)
            .or_default()
            .push(level.map_or(tag.clone(), |l| {
                format!("{tag}:{}", if l >= 2 { "high" } else { "low" })
            }));
    }
    let build = |features: &HashMap<i64, Vec<String>>| -> Vec<(f64, Vec<String>)> {
        ids.iter()
            .map(|id| (signals[id], features.get(id).cloned().unwrap_or_default()))
            .collect()
    };
    Ok(Some(TagPredictability {
        rated_titles: ids.len() as i64,
        genres_corr: loo_correlation(&build(&g)),
        tags_corr: loo_correlation(&build(&t)),
    }))
}

pub async fn run_metrics(
    db: &PgPool,
    owner: i64,
    run_id: i64,
    compare: Option<i64>,
) -> Result<TagRunMetrics, ApiError> {
    let totals: Totals = sqlx::query_as(
        "select count(*) filter (where error is null) as titles, count(*) filter (where error is not null) as failed,
                count(*) filter (where unknown) as unknown, coalesce(sum(cost), 0)::float8 as cost,
                coalesce(sum((usage->>'input')::bigint), 0)::bigint as input, coalesce(sum((usage->>'output')::bigint), 0)::bigint as output,
                coalesce(sum((usage->>'cache_read')::bigint), 0)::bigint as cache_read, coalesce(sum((usage->>'cache_write')::bigint), 0)::bigint as cache_write
         from catalog.tag_run_titles where run_id = $1",
    )
    .bind(run_id)
    .fetch_one(db)
    .await?;
    let (tag_count, sourced, memory): (i64, i64, i64) = sqlx::query_as("select count(*), count(*) filter (where source is not null), count(*) filter (where source = 'memory') from catalog.title_tags where run_id = $1")
        .bind(run_id)
        .fetch_one(db)
        .await?;
    let reasons: Vec<(String, i64)> = sqlx::query_as(
        "select left(error, 100) as reason, count(*) from catalog.tag_run_titles where run_id = $1 and error is not null group by 1 order by 2 desc, 1 limit 5",
    )
    .bind(run_id)
    .fetch_all(db)
    .await?;
    let by_tag: Vec<(String, i64, i64)> = sqlx::query_as(
        "select tag, count(*) filter (where verdict = 'ok'), count(*) filter (where verdict = 'wrong') from catalog.tag_reviews where run_id = $1 group by tag",
    )
    .bind(run_id)
    .fetch_all(db)
    .await?;
    let reviewed_titles: i64 =
        sqlx::query_scalar("select count(*) from catalog.tag_review_notes where run_id = $1")
            .bind(run_id)
            .fetch_one(db)
            .await?;
    let missing: Vec<(String, String)> = sqlx::query_as(
        "select coalesce(t.name_ru, t.name_orig), n.missing from catalog.tag_review_notes n join catalog.titles t on t.id = n.title_id
         where n.run_id = $1 and n.missing is not null order by n.created_at desc limit $2",
    )
    .bind(run_id)
    .bind(MISSING_SHOWN)
    .fetch_all(db)
    .await?;
    let (ok, wrong) = by_tag
        .iter()
        .fold((0, 0), |(o, w), (_, a, b)| (o + a, w + b));
    let mut precision_by_tag: Vec<TagPrecision> = by_tag
        .into_iter()
        .map(|(tag, ok, wrong)| TagPrecision {
            ru: vocab::find(&tag).map_or_else(|| tag.clone(), |d| d.ru.to_string()),
            tag,
            ok,
            wrong,
        })
        .collect();
    precision_by_tag.sort_by(|a, b| {
        b.wrong
            .cmp(&a.wrong)
            .then((b.ok + b.wrong).cmp(&(a.ok + a.wrong)))
            .then(a.tag.cmp(&b.tag))
    });
    let tagged = totals.titles - totals.unknown;
    Ok(TagRunMetrics {
        titles: totals.titles,
        failed: totals.failed,
        error_reasons: reasons
            .into_iter()
            .map(|(reason, count)| ErrorReason { reason, count })
            .collect(),
        unknown: totals.unknown,
        avg_tags: (tagged > 0).then(|| tag_count as f64 / tagged as f64),
        memory_share: (sourced > 0).then(|| memory as f64 / sourced as f64),
        cost: totals.cost,
        cost_per_title: (totals.titles + totals.failed > 0)
            .then(|| totals.cost / (totals.titles + totals.failed) as f64),
        cache_share: {
            let all_input = totals.input + totals.cache_read + totals.cache_write;
            (all_input > 0).then(|| totals.cache_read as f64 / all_input as f64)
        },
        avg_input_tokens: (totals.titles > 0).then(|| totals.input as f64 / totals.titles as f64),
        avg_output_tokens: (totals.titles > 0).then(|| totals.output as f64 / totals.titles as f64),
        reviewed_titles,
        tags_reviewed: ok + wrong,
        precision: (ok + wrong > 0).then(|| ok as f64 / (ok + wrong) as f64),
        precision_by_tag,
        missing_notes: missing
            .into_iter()
            .map(|(title, missing)| MissingNote { title, missing })
            .collect(),
        agreement: match compare {
            Some(other) if other != run_id => Some(agreement(db, run_id, other).await?),
            _ => None,
        },
        predictability: predictability(db, run_id, owner).await?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(signal: f64, f: &[&str]) -> (f64, Vec<String>) {
        (signal, f.iter().map(|x| x.to_string()).collect())
    }

    #[test]
    fn pearson_needs_spread_and_sees_a_line() {
        assert_eq!(
            pearson(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.0]).map(|v| (v * 100.0).round()),
            Some(100.0)
        );
        assert_eq!(pearson(&[1.0, 1.0, 1.0], &[1.0, 2.0, 3.0]), None);
        assert_eq!(pearson(&[1.0], &[1.0]), None);
    }

    #[test]
    fn a_feature_that_explains_taste_gives_a_high_leave_one_out_correlation() {
        // любимое: признак a; нелюбимое: признак b
        let mut samples = Vec::new();
        for i in 0..6 {
            samples.push(s(0.8 - f64::from(i) * 0.02, &["a", "common"]));
            samples.push(s(-0.7 + f64::from(i) * 0.02, &["b", "common"]));
        }
        let c = loo_correlation(&samples).unwrap();
        assert!(c > 0.9, "{c}");
    }

    #[test]
    fn noise_features_do_not_predict_and_a_small_sample_is_refused() {
        let noise: Vec<(f64, Vec<String>)> = (0..12)
            .map(|i| {
                s(
                    if i % 2 == 0 { 0.7 } else { -0.7 },
                    &[if i % 4 < 2 { "x" } else { "y" }],
                )
            })
            .collect();
        let c = loo_correlation(&noise);
        // шум не даёт ложного плюса (отрицательное значение — ожидаемый эффект «каждый по остальным»)
        assert!(c.is_none_or(|v| v < 0.3), "{c:?}");
        assert!(loo_correlation(&noise[..5]).is_none());
    }
}
