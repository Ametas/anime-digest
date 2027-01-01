//! Разбор ответов AniLiberty: релизы, франшизы, расписание и последние серии.

use super::*;

/// Оценка зрителей AniLiberty (`rating.average`, шкала 0–10). Без голосов оценки нет: пустой рейтинг не должен выглядеть как «0».
pub(super) fn site_score(el: &Value) -> Option<f64> {
    let votes = el.pointer("/rating/votes").and_then(Value::as_i64)?;
    el.pointer("/rating/average")
        .and_then(Value::as_f64)
        .filter(|x| votes > 0 && *x > 0.0 && *x <= 10.0)
}

/// Список релизов: либо массив (поиск), либо `{data: [...], meta: {pagination}}` (каталог, пакет, последние).
pub fn parse_release_list(json: &Value, origin: &str) -> Result<Page<SourceTitle>, ProviderError> {
    let (list, has_more) = match json {
        Value::Array(a) => (a, false),
        Value::Object(_) => {
            let list = json.get("data").and_then(Value::as_array).ok_or_else(|| {
                ProviderError::Unavailable("anilibria: no data in response".into())
            })?;
            let cur = json
                .pointer("/meta/pagination/current_page")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            let total = json
                .pointer("/meta/pagination/total_pages")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            (list, cur < total)
        }
        _ => {
            return Err(ProviderError::Unavailable(
                "anilibria: unexpected response shape".into(),
            ));
        }
    };
    let mut page = Page {
        has_more,
        ..Page::default()
    };
    for el in list {
        match parse_release(el, origin) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: el.get("id").map(|v| v.to_string()),
                error,
                payload: strip_streams(el),
            }),
        }
    }
    Ok(page)
}

/// Ответ `GET /anime/franchises/release/{id}`: массив франшиз (у релиза обычно одна, у релиза без франшизы массив пуст). Берётся первая; её
/// `franchise_releases[]` идут в порядке `sort_order` (порядок просмотра), каждый несёт полный релиз, который разбирается как обычная запись:
/// отдельный пакетный запрос не нужен. Релиз, который не разобрался, пропускается (в карантин живой запрос не пишет).
pub fn parse_franchise(json: &Value, origin: &str) -> Result<Franchise, String> {
    let list = json
        .as_array()
        .ok_or("anilibria: franchises is not a list")?;
    let Some(first) = list.first() else {
        return Ok(Franchise::default());
    };
    let items = first
        .get("franchise_releases")
        .and_then(Value::as_array)
        .ok_or("anilibria: no franchise_releases")?;
    let mut sorted: Vec<&Value> = items.iter().collect();
    sorted.sort_by_key(|i| {
        i.get("sort_order")
            .and_then(Value::as_i64)
            .unwrap_or(i64::MAX)
    });
    let mut out = Franchise {
        key: first
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .map(str::to_string),
        name: first
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string),
        ..Franchise::default()
    };
    for (n, item) in sorted.into_iter().enumerate() {
        let Some(release) = item.get("release") else {
            continue;
        };
        let Ok(title) = parse_release(release, origin) else {
            continue;
        };
        out.members.push(FranchiseMember {
            external_id: title.external_id.clone(),
            // у AniLiberty нет «главной» работы: вес убывает по порядку просмотра, название франшизы берётся из `name`
            weight: -(n as i64),
            at: None,
        });
        out.records.push(title);
    }
    Ok(out)
}

/// Копия фрагмента для карантина без полей, которые нельзя хранить (потоки, торренты, плееры).
pub(super) fn strip_streams(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| {
                    let k = k.to_lowercase();
                    !(k.contains("hls")
                        || k.contains("torrent")
                        || k.contains("magnet")
                        || k.contains("player")
                        || k.contains("rutube")
                        || k.contains("youtube")
                        || k.contains("episodes"))
                })
                .map(|(k, v)| (k.clone(), strip_streams(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(strip_streams).collect()),
        other => other.clone(),
    }
}

pub fn parse_release(el: &Value, origin: &str) -> Result<SourceTitle, String> {
    let id = el
        .get("id")
        .and_then(Value::as_i64)
        .filter(|i| *i > 0)
        .ok_or("release without id")?;
    let main = s(el, "/name/main");
    let english = s(el, "/name/english");
    let orig = english
        .or(main)
        .ok_or_else(|| format!("release {id} without name"))?;
    let mut names = Vec::new();
    if let Some(ru) = main {
        names.push(NameEntry {
            name: ru.into(),
            kind: NameKind::Main,
            lang: Some("ru".into()),
        });
    }
    names.push(NameEntry {
        name: orig.into(),
        kind: NameKind::Orig,
        lang: None,
    });
    // alternative — одна строка со значениями через запятую
    if let Some(alt) = s(el, "/name/alternative") {
        for syn in alt.split(',').map(str::trim).filter(|x| !x.is_empty()) {
            names.push(NameEntry {
                name: syn.into(),
                kind: NameKind::Synonym,
                lang: None,
            });
        }
    }
    let is_ongoing = el.get("is_ongoing").and_then(Value::as_bool);
    // Флаг записи — как у источника (`R18_PLUS` и `is_adult`). Считается ли он голосом «18+», решает единственное место правила — `merge::adult_vote`
    // (AniLiberty голосом не считается: этим рейтингом помечают и этти, и насилие).
    let age_value = s(el, "/age_rating/value");
    let adult = match (
        el.pointer("/age_rating/is_adult").and_then(Value::as_bool),
        age_value,
    ) {
        (Some(true), _) | (_, Some("R18_PLUS")) => Some(true),
        (Some(false), _) => Some(false),
        _ => None,
    };
    let mut cross_ids = Vec::new();
    for (ptr, provider) in [("/shikimori/id", "shikimori"), ("/mal/id", "mal")] {
        if let Some(n) = el.pointer(ptr).and_then(Value::as_i64).filter(|n| *n > 0) {
            cross_ids.push(CrossId {
                provider: provider.into(),
                id: n.to_string(),
            });
        }
    }
    let genres = el
        .get("genres")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(|g| {
                    Some(GenreEntry {
                        key: g.get("id").and_then(Value::as_i64)?.to_string(),
                        name_ru: s(g, "/name").map(str::to_string),
                        name_en: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SourceTitle {
        provider: "anilibria".into(),
        external_id: id.to_string(),
        names,
        kind: s(el, "/type/value").and_then(canonical_kind),
        // is_ongoing — «выходит в стране производства»: японский статус; озвучка (`is_in_production`) к нему не относится.
        release_status: is_ongoing.map(|o| {
            if o {
                ReleaseStatus::Ongoing
            } else {
                ReleaseStatus::Released
            }
        }),
        episodes_total: el
            .get("episodes_total")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from(n).ok()),
        episodes_aired: None,
        duration_min: el
            .get("average_duration_of_episode")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .and_then(|n| i32::try_from(n).ok()),
        aired_on: None,
        year: el
            .get("year")
            .and_then(Value::as_i64)
            .filter(|y| (1900..=2100).contains(y))
            .and_then(|y| i32::try_from(y).ok()),
        next_episode_at: None,
        next_episode: None,
        score: site_score(el),
        description: s(el, "/description")
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        poster_url: s(el, "/poster/src")
            .or_else(|| s(el, "/poster/optimized/src"))
            .map(|p| absolute(origin, p)),
        age_rating: age_value.map(str::to_string),
        adult,
        genres,
        popularity: None,
        cross_ids,
        franchise: None,
        url: None,
        ..SourceTitle::default()
    })
}

pub(super) fn dub_event(release_id: i64, episode: &Value) -> Option<ScheduleEvent> {
    let ordinal = episode
        .get("ordinal")
        .and_then(Value::as_f64)
        .filter(|o| *o >= 0.0)?;
    let at = s(episode, "/published_at")
        .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
        .map(|d| d.with_timezone(&Utc))?;
    Some(ScheduleEvent {
        provider: "anilibria".into(),
        external_id: release_id.to_string(),
        kind: ScheduleKind::DubRu,
        episode: ordinal,
        at,
        precision: TimePrecision::Exact,
    })
}

/// `/anime/schedule/week` → события `dub_ru` по уже опубликованным эпизодам. Будущие эпизоды без точного времени не придумываем.
pub fn parse_schedule(json: &Value) -> Result<Vec<ScheduleEvent>, ProviderError> {
    let list = json
        .as_array()
        .ok_or_else(|| ProviderError::Unavailable("anilibria: schedule is not an array".into()))?;
    Ok(list
        .iter()
        .filter_map(|i| {
            let rid = i.pointer("/release/id").and_then(Value::as_i64)?;
            dub_event(
                rid,
                i.get("published_release_episode")
                    .filter(|e| !e.is_null())?,
            )
        })
        .collect())
}

/// Последние релизы: у каждого `latest_episode` с номером и временем публикации.
pub fn parse_latest_events(json: &Value) -> Vec<ScheduleEvent> {
    let list = match json {
        Value::Array(a) => a.as_slice(),
        _ => json
            .get("data")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]),
    };
    list.iter()
        .filter_map(|r| {
            dub_event(
                r.get("id").and_then(Value::as_i64)?,
                r.get("latest_episode").filter(|e| !e.is_null())?,
            )
        })
        .collect()
}
