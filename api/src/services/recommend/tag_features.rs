//! Признаки тайтлов по тегам каталога для вкуса и порядка подбора: флаг — ключ тега, уровень — ключ с корзиной «low»/«high» (`vocab::feature_key`) для профиля, объяснений
//! и фильтров и порядковый признак точного уровня (`vocab::level_feature`) для сходства. Теги берутся из `catalog.current_title_tags` (самый свежий успешный
//! боевой прогон, версия словаря кода). Тайтл без разметки — пустые списки.

use std::collections::HashMap;

use sqlx::PgPool;

use crate::{
    error::ApiError,
    services::tags::vocab::{self, VOCAB_VERSION},
};

/// Теги одного тайтла в двух видах.
#[derive(Debug, Default, Clone)]
pub struct TitleTags {
    /// Флаги и корзины уровней.
    pub tags: Vec<String>,
    /// Порядковые признаки точных уровней.
    pub levels: Vec<String>,
}

/// Теги по тайтлам; у неразмеченных записи нет.
pub async fn of_titles(db: &PgPool, ids: &[i64]) -> Result<HashMap<i64, TitleTags>, ApiError> {
    of_titles_in(db, ids, VOCAB_VERSION).await
}

/// То же для словаря заданной версии.
pub async fn of_titles_in(
    db: &PgPool,
    ids: &[i64],
    vocab_version: &str,
) -> Result<HashMap<i64, TitleTags>, ApiError> {
    let rows: Vec<(i64, String, Option<i16>)> = sqlx::query_as(
        "select title_id, tag, level from catalog.current_title_tags where title_id = any($1) and vocab_version = $2 order by title_id, tag",
    )
    .bind(ids)
    .bind(vocab_version)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<i64, TitleTags> = HashMap::new();
    for (title, tag, level) in rows {
        let entry = out.entry(title).or_default();
        entry.tags.push(vocab::feature_key(&tag, level));
        if let Some(l) = level {
            entry.levels.push(vocab::level_feature(&tag, l));
        }
    }
    Ok(out)
}
