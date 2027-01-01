//! Новости, расписание, франшизы и похожие тайтлы.

use super::*;

/// Ответ `/api/topics?forum=news` → записи, привязанные к тайтлам вида `media`. Остальные, в том числе о ранобэ и без привязки, пропускаем.
pub fn parse_news(json: &Value, media: MediaType, base: &str) -> Result<Vec<NewsItem>, String> {
    let list = json.as_array().ok_or("news is not an array")?;
    Ok(list
        .iter()
        .filter(|t| t["linked_type"] == linked_type(media))
        .filter_map(|t| {
            let id = t["id"].as_i64()?;
            Some(NewsItem {
                id,
                title: t["topic_title"].as_str()?.trim().to_owned(),
                body: clean_description(t["body"].as_str()?),
                tags: t["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_lowercase))
                    .collect(),
                external_id: t["linked_id"].as_i64()?.to_string(),
                comments: t["comments_count"]
                    .as_i64()
                    .and_then(|n| n.try_into().ok())
                    .unwrap_or(0),
                url: format!("{base}/forum/news/{id}"),
                at: DateTime::parse_from_rfc3339(t["created_at"].as_str()?)
                    .ok()?
                    .with_timezone(&Utc),
            })
        })
        .collect())
}

/// Вид тайтла, как его называет новостной раздел.
pub(super) fn linked_type(media: MediaType) -> &'static str {
    match media {
        MediaType::Anime => "Anime",
        MediaType::Manga => "Manga",
    }
}

/// Идентификаторы Shikimori: цифры, у части записей без аналога в MAL — с буквенным префиксом. Остальное отбрасывается.
/// Ответ GraphQL `animes { id kind related { relationKind anime { id } } }` → тайтлы для разбора основной истории: вид и соседи по `sequel`/`prequel`.
pub fn parse_story_nodes(json: &Value) -> Result<Vec<story::StoryNode>, String> {
    let list = json
        .pointer("/data/animes")
        .and_then(Value::as_array)
        .ok_or("shikimori: no animes in relations response")?;
    Ok(list
        .iter()
        .filter_map(|a| {
            let id = a.get("id").and_then(Value::as_str)?.to_string();
            let chain = a
                .get("related")
                .and_then(Value::as_array)
                .map(|rel| {
                    rel.iter()
                        .filter(|r| {
                            matches!(
                                r.get("relationKind").and_then(Value::as_str),
                                Some("sequel" | "prequel")
                            )
                        })
                        .filter_map(|r| r.pointer("/anime/id").and_then(Value::as_str))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            // подчинён другому тайтлу (пересказ полной истории): сам называет её `full_story` или `parent_story`
            let side = a
                .get("related")
                .and_then(Value::as_array)
                .is_some_and(|rel| {
                    rel.iter().any(|r| {
                        matches!(
                            r.get("relationKind").and_then(Value::as_str),
                            Some("full_story" | "parent_story")
                        )
                    })
                });
            Some(story::StoryNode {
                id,
                kind: a.get("kind").and_then(Value::as_str).map(str::to_string),
                chain,
                side,
            })
        })
        .collect())
}

/// Ответ `GET /api/animes/{id}/similar`: массив тайтлов, берём их id по порядку.
pub(super) fn parse_similar(json: &Value) -> Result<Vec<String>, String> {
    let items = json.as_array().ok_or("similar: not an array")?;
    Ok(items
        .iter()
        .filter_map(|x| match x.get("id")? {
            Value::Number(n) => Some(n.to_string()),
            Value::String(s) => Some(s.clone()),
            _ => None,
        })
        .collect())
}

/// Ответ `GET /api/animes/{id}/franchise`: `nodes[]` с `id`, `weight`, `date`; участники в порядке выхода (по дате, затем по идентификатору).
pub fn parse_franchise(json: &Value) -> Result<Franchise, String> {
    let nodes = json
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or("shikimori: no nodes in franchise")?;
    let mut members: Vec<FranchiseMember> = nodes
        .iter()
        .filter_map(|n| {
            let id = n.get("id").and_then(Value::as_i64).filter(|i| *i > 0)?;
            Some(FranchiseMember {
                external_id: id.to_string(),
                weight: n.get("weight").and_then(Value::as_i64).unwrap_or(0),
                at: n.get("date").and_then(Value::as_i64),
            })
        })
        .collect();
    members.sort_by_key(|m| {
        (
            m.at.unwrap_or(i64::MAX),
            m.external_id.parse::<i64>().unwrap_or(0),
        )
    });
    Ok(Franchise {
        members,
        ..Franchise::default()
    })
}

/// REST-календарь содержит ближайшие серии. Часовой пояс берём из ISO 8601.
pub(super) fn parse_calendar(value: &Value) -> Result<Vec<ScheduleEvent>, ProviderError> {
    let entries = value
        .as_array()
        .ok_or_else(|| ProviderError::BadResponse("calendar: expected array".into()))?;
    let events: Vec<_> = entries
        .iter()
        .filter_map(|row| {
            let id = row["anime"]["id"].as_u64()?;
            let episode = row["next_episode"].as_f64()?;
            if id == 0 || !(0.01..100000.0).contains(&episode) {
                return None;
            }
            Some(ScheduleEvent {
                provider: "shikimori".into(),
                external_id: id.to_string(),
                episode,
                kind: ScheduleKind::AirJp,
                precision: TimePrecision::Exact,
                at: row["next_episode_at"]
                    .as_str()?
                    .parse::<DateTime<Utc>>()
                    .ok()?,
            })
        })
        .collect();
    if events.is_empty() && !entries.is_empty() {
        return Err(ProviderError::BadResponse(
            "calendar: no valid events".into(),
        ));
    }
    Ok(events)
}

#[test]
pub(super) fn calendar_preserves_episode_and_offset() {
    let rows=parse_calendar(&json!([{},{"anime":{"id":61578},"next_episode":11,"next_episode_at":"2026-12-19T18:55:00+03:00"}])).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].external_id, "61578");
    assert_eq!(rows[0].episode, 11.);
    assert_eq!(rows[0].at.to_rfc3339(), "2026-12-19T15:55:00+00:00");
    assert!(parse_calendar(&json!([{}])).is_err());
}
