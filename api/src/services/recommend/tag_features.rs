//! Признаки тайтлов по тегам каталога для вкуса и порядка подбора: флаг — ключ тега, уровень — ключ с корзиной «low»/«high» (`vocab::feature_key`).
//! Теги берутся из `catalog.current_title_tags` (самый свежий успешный боевой прогон, версия словаря кода). Тайтл без разметки — пустой список.

use std::collections::HashMap;

use sqlx::PgPool;

use crate::{
    error::ApiError,
    services::tags::vocab::{self, VOCAB_VERSION},
};

/// Признаки по тайтлам; у неразмеченных записи нет.
pub async fn of_titles(db: &PgPool, ids: &[i64]) -> Result<HashMap<i64, Vec<String>>, ApiError> {
    let rows: Vec<(i64, String, Option<i16>)> = sqlx::query_as(
        "select title_id, tag, level from catalog.current_title_tags where title_id = any($1) and vocab_version = $2 order by title_id, tag",
    )
    .bind(ids)
    .bind(VOCAB_VERSION)
    .fetch_all(db)
    .await?;
    let mut out: HashMap<i64, Vec<String>> = HashMap::new();
    for (title, tag, level) in rows {
        out.entry(title)
            .or_default()
            .push(vocab::feature_key(&tag, level));
    }
    Ok(out)
}
