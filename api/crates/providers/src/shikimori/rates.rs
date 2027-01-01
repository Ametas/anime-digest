//! Строки публичных списков пользователей (`anime_rates`, `manga_rates`).

use super::*;

/// Запись списка пользователя (REST `anime_rates`).
pub fn parse_rate(row: &Value) -> Result<ListEntry, String> {
    parse_rate_of(MediaType::Anime, row)
}

/// То же для раздела: у манги (`manga_rates`, в том же списке и ранобэ) прогресс — главы, тома отдельно.
pub fn parse_rate_of(media: MediaType, row: &Value) -> Result<ListEntry, String> {
    let id = row[media.as_str()]
        .get("id")
        .and_then(|v| {
            v.as_i64()
                .map(|n| n.to_string())
                .or_else(|| v.as_str().map(str::to_string))
        })
        .ok_or("rate without a title id")?;
    let status = match row.get("status").and_then(Value::as_str) {
        Some("planned") => ListStatus::Planned,
        Some("watching" | "rewatching") => ListStatus::Watching,
        Some("completed") => ListStatus::Completed,
        Some("on_hold") => ListStatus::OnHold,
        Some("dropped") => ListStatus::Dropped,
        other => return Err(format!("unknown rate status {other:?}")),
    };
    let score = row.get("score").and_then(Value::as_i64).unwrap_or(0);
    let count = |key: &str| int(row, key).unwrap_or(0).clamp(0, i32::MAX as i64) as i32;
    Ok(ListEntry {
        external_id: id,
        status,
        progress: count(match media {
            MediaType::Anime => "episodes",
            MediaType::Manga => "chapters",
        }),
        volumes: if media.is_anime() {
            0
        } else {
            count("volumes")
        },
        rating: (1..=10).contains(&score).then_some(score as i16),
        note: row
            .get("text")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        adult: None,
    })
}
