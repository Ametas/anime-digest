//! Ручная разметка пилота (когда API поставщика недоступен): инструкция и карточки порций копируются в чат с любой моделью, ответ вставляется обратно и
//! разбирается тем же строгим парсером по словарю. Результат сохраняется как прогон с моделью `manual:<метка>`: он виден оценке и подбору, но пакет через API
//! переразметит те же тайтлы (см. `batch::pending`), так что ручной результат можно потом подтвердить настоящей моделью.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::{
    batch::{self, Scope},
    prompt, runs,
};
use anime_core::error::ApiError;
use anime_providers::MediaType;

/// Сколько карточек отдаём за раз.
pub const MAX_CARDS: i64 = 100;
const DEFAULT_CARDS: i64 = 40;
/// Длина метки модели в названии прогона.
const LABEL_CHARS: usize = 24;

#[derive(Debug, Serialize, ToSchema)]
pub struct ManualInstructions {
    /// Текст, который вставляется в чат один раз перед первой порцией: системные правила разметки и словарь, плюс формат ответа для порции.
    pub text: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ManualCards {
    /// Сколько тайтлов выборки ещё не размечено (с учётом уже внесённых вручную).
    pub remaining: i64,
    /// Сколько карточек в этой порции.
    pub count: i64,
    /// Карточки подряд: каждая начинается со строки `### <id>`.
    pub text: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ManualImport {
    /// Версия словаря (`v2` или `v3`); `null` — действующая.
    pub vocab_version: Option<String>,
    /// Раздел, к которому относится ответ; без значения — аниме.
    #[serde(default)]
    pub media: MediaType,
    /// Короткая метка модели для названия прогона (`gpt`): буквы, цифры, `-`, `_`, `.`.
    pub label: Option<String>,
    /// Ответ модели: по одному JSON-объекту `{"id": 123, "unknown": false, "tags": ["…"]}` в строке (допустимы блок кода и массив).
    pub text: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ManualImportResult {
    pub run_id: i64,
    /// Сколько тайтлов сохранено.
    pub stored: i64,
    /// Сколько тегов отброшено как чужие словарю (опечатки, выдумки модели).
    pub dropped_tags: i64,
    /// Номера, которых нет среди видимых тайтлов, и повторы одного номера.
    pub skipped_ids: i64,
    /// Строк ответа, которые не удалось разобрать.
    pub bad_lines: i64,
}

/// Инструкция для чата: правила и словарь версии, затем описание формата порции.
pub fn instructions(
    vocab_version: Option<&str>,
    media: MediaType,
) -> Result<ManualInstructions, ApiError> {
    let scope = Scope::parse(vocab_version, None, media)?;
    let system = prompt::system_blocks_compact_in(scope.vocab, media).join("\n");
    Ok(ManualInstructions {
        text: format!("{system}\n\n{}", prompt::PORTION_FORMAT),
    })
}

/// Следующая порция карточек выборки, ещё не размеченных; после внесения ответа порция сдвигается сама.
pub async fn next_cards(
    db: &PgPool,
    owner: i64,
    scope: &Scope,
    limit: Option<i64>,
) -> Result<ManualCards, ApiError> {
    let take = limit.unwrap_or(DEFAULT_CARDS);
    if !(1..=MAX_CARDS).contains(&take) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_CARDS}")));
    }
    let all = batch::pending(db, scope, owner, i64::MAX, true, false).await?;
    let ids: Vec<i64> = all.iter().take(take as usize).copied().collect();
    let mut titles = runs::inputs(db, &ids).await?;
    // порядок выдачи — как в выборке (самые популярные первыми)
    titles.sort_by_key(|t| ids.iter().position(|i| *i == t.id));
    let text = prompt::cards_text(&titles);
    Ok(ManualCards {
        remaining: i64::try_from(all.len()).unwrap_or(i64::MAX),
        count: i64::try_from(titles.len()).unwrap_or(i64::MAX),
        text,
    })
}

/// Достаёт из ответа модели JSON-объекты: массив целиком либо по объекту в строке (блоки кода и запятые в конце строк допустимы).
pub(super) fn objects(text: &str) -> (Vec<Value>, i64) {
    let cleaned: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("```"))
        .collect::<Vec<_>>()
        .join("\n");
    if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(cleaned.trim()) {
        let (ok, bad): (Vec<Value>, Vec<Value>) = items.into_iter().partition(Value::is_object);
        return (ok, bad.len() as i64);
    }
    let (mut ok, mut bad) = (Vec::new(), 0);
    for line in cleaned.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match serde_json::from_str::<Value>(line.trim_end_matches(',')) {
            Ok(v) if v.is_object() => ok.push(v),
            _ => bad += 1,
        }
    }
    (ok, bad)
}

fn label_of(label: Option<&str>) -> Result<String, ApiError> {
    let label = label
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .unwrap_or("gpt");
    if label.chars().count() > LABEL_CHARS
        || !label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    {
        return Err(ApiError::invalid(
            "label must be up to 24 letters, digits, '-', '_' or '.'",
        ));
    }
    Ok(format!("manual:{label}"))
}

/// Номер тайтла из объекта ответа (число или строка).
pub(super) fn id_of(v: &Value) -> Option<i64> {
    let id = v.get("id")?;
    id.as_i64().or_else(|| id.as_str()?.trim().parse().ok())
}

/// Теги одного объекта ответа по словарю версии: разобранное и сколько тегов отброшено как чужие словарю. `Err` — объект не читается.
pub(super) fn item_parsed(version: &str, item: &Value) -> Result<(prompt::Parsed, usize), String> {
    let tags: Vec<&str> = item
        .get("tags")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let unknown = item
        .get("unknown")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let compact = serde_json::json!({"unknown": unknown, "tags": tags}).to_string();
    let parsed = prompt::parse_compact_in(version, &compact)?;
    let dropped = tags.len().saturating_sub(parsed.tags.len());
    Ok((parsed, dropped))
}

/// Разбирает ответ модели по словарю версии и сохраняет прогон `manual:<метка>`.
pub async fn import(
    db: &PgPool,
    owner: i64,
    req: &ManualImport,
) -> Result<ManualImportResult, ApiError> {
    let scope = Scope::parse(req.vocab_version.as_deref(), None, req.media)?;
    let model = label_of(req.label.as_deref())?;
    let (items, bad_lines) = objects(&req.text);
    let ids: Vec<i64> = items.iter().filter_map(id_of).collect();
    let visible: Vec<i64> = sqlx::query_scalar(concat!(
        "select t.id from catalog.titles t where t.id = any($1) and ",
        visible_media!("t", "$2")
    ))
    .bind(&ids)
    .bind(scope.media.as_str())
    .fetch_all(db)
    .await?;
    let mut seen = std::collections::HashSet::new();
    let (mut parsed, mut skipped, mut dropped) = (Vec::new(), 0_i64, 0_i64);
    for item in &items {
        let Some(id) = id_of(item).filter(|id| visible.contains(id) && seen.insert(*id)) else {
            skipped += 1;
            continue;
        };
        match item_parsed(scope.vocab, item) {
            Ok((p, lost)) => {
                dropped += lost as i64;
                parsed.push((id, p));
            }
            Err(_) => skipped += 1,
        }
    }
    if parsed.is_empty() {
        return Err(ApiError::invalid("no titles could be read from the text"));
    }
    let run_id: i64 = sqlx::query_scalar(
        "insert into catalog.tag_runs (model, vocab_version, mode, planned, started_by) values ($1, $2, 'batch', $3, $4) returning id",
    )
    .bind(&model)
    .bind(scope.vocab)
    .bind(i32::try_from(parsed.len()).map_err(ApiError::internal)?)
    .bind(owner)
    .fetch_one(db)
    .await?;
    for (id, p) in &parsed {
        runs::store(db, run_id, *id, false, p, None, None).await?;
    }
    sqlx::query("update catalog.tag_runs set status = 'done', finished_at = now() where id = $1")
        .bind(run_id)
        .execute(db)
        .await?;
    Ok(ManualImportResult {
        run_id,
        stored: parsed.len() as i64,
        dropped_tags: dropped,
        skipped_ids: skipped,
        bad_lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_arrays_and_code_blocks_are_all_read_and_garbage_is_counted() {
        let lines = "```json\n{\"id\": 1, \"tags\": [\"a\"]},\n{\"id\": \"2\", \"unknown\": true, \"tags\": []}\nя не понял\n```";
        let (ok, bad) = objects(lines);
        assert_eq!((ok.len(), bad), (2, 1));
        assert_eq!(id_of(&ok[0]), Some(1));
        assert_eq!(id_of(&ok[1]), Some(2));
        let (ok, bad) = objects("[{\"id\": 3, \"tags\": []}, 5]");
        assert_eq!((ok.len(), bad), (1, 1));
    }

    #[test]
    fn the_label_is_short_and_plain() {
        assert_eq!(label_of(None).unwrap(), "manual:gpt");
        assert_eq!(label_of(Some(" gpt-6.2 ")).unwrap(), "manual:gpt-6.2");
        assert!(label_of(Some("a b")).is_err() && label_of(Some(&"x".repeat(25))).is_err());
    }
}
