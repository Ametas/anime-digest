//! Карточки тайтлов из GraphQL: страница выдачи, одна запись, голос 18+, кадры.

use super::*;

/// Номера манги, связанной так, как названо (`related { relationKind manga { id } }`).
pub(super) fn manga_ids(related: &[Value], kind: &str) -> Vec<String> {
    let mut ids: Vec<String> = related
        .iter()
        .filter(|r| r["relationKind"] == kind)
        .filter_map(|r| s(r.get("manga")?, "id").map(str::to_string))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Убирает 18+ из поиска и списков. Фильтр самого источника (`censored: true`) не годится: он прячет всё с отметкой `isCensored`, а она бывает и у
/// обычных тайтлов («Тетрадь смерти»). Поэтому просим всё и решаем сами, по жанрам ([`adult_vote`]).
pub(super) fn drop_adult(page: &mut Page<SourceTitle>) {
    page.items.retain(|t| t.adult != Some(true));
}

/// Голос «18+»: взрослый жанр (эротика у аниме — по рейтингу, `adult::hidden_by_genres`) или рейтинг `rx`. Отметке `isCensored` верим, только когда судить не по чему: жанров нет вовсе, а у манги ещё и нет
/// оценок (у свежей манхвы жанры — заглушка вроде «приключения, романтика», среди неё бывает хентай). `r_plus` не голос: его учитывает слияние
/// по настройке. Проверено на 2700 тайтлах 25.12.2026: взрослых жанров без отметки нет, отметка без них — у обычных тайтлов.
pub(super) fn adult_vote(
    media: MediaType,
    genres: &[GenreEntry],
    rating: Option<&str>,
    censored: bool,
    rated: bool,
) -> bool {
    let explicit = crate::adult::hidden_by_genres(media, genres, rating);
    let unknown = genres.is_empty() || (!media.is_anime() && !rated);
    explicit || rating == Some("rx") || (censored && unknown)
}

/// Разбор страницы GraphQL: ошибки GraphQL (HTTP 200 с полем `errors`) — сбой источника; битые записи — в `bad`, остальные принимаются.
pub fn parse_page(json: &Value, base: &str) -> Result<Page<SourceTitle>, ProviderError> {
    parse_page_of(MediaType::Anime, json, base)
}

/// Список тайтлов из ответа GraphQL; ошибки запроса и пустое тело — отказ источника.
pub(super) fn graphql_list(media: MediaType, json: &Value) -> Result<&Vec<Value>, ProviderError> {
    if let Some(errors) = json
        .get("errors")
        .and_then(Value::as_array)
        .filter(|e| !e.is_empty())
    {
        let msg = errors
            .iter()
            .filter_map(|e| e.get("message").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(ProviderError::Unavailable(format!("graphql: {msg}")));
    }
    json.pointer(&format!("/data/{}", root(media)))
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::Unavailable("graphql: empty data".into()))
}

pub(super) fn parse_screenshots(list: &[Value]) -> HashMap<String, Vec<Screenshot>> {
    let text = |v: &Value, key: &str| v[key].as_str().map(str::to_owned);
    list.iter()
        .filter_map(|title| {
            let shots = title["screenshots"]
                .as_array()?
                .iter()
                .filter_map(|s| {
                    let url = text(s, "originalUrl")?;
                    Some(Screenshot {
                        id: text(s, "id")?,
                        preview: text(s, "x332Url").unwrap_or_else(|| url.clone()),
                        url,
                    })
                })
                .collect();
            Some((text(title, "id")?, shots))
        })
        .collect()
}

pub fn parse_page_of(
    media: MediaType,
    json: &Value,
    base: &str,
) -> Result<Page<SourceTitle>, ProviderError> {
    let mut page = Page::default();
    for el in graphql_list(media, json)? {
        match parse_title_of(media, el, base) {
            Ok(t) => page.items.push(t),
            Err(error) => page.bad.push(BadRecord {
                external_id: el.get("id").and_then(Value::as_str).map(str::to_string),
                error,
                payload: el.clone(),
            }),
        }
    }
    Ok(page)
}

/// Одна запись GraphQL → нормализованная. Обязательны только `id` и `name`; всё остальное — по возможности.
pub fn parse_title(el: &Value, base: &str) -> Result<SourceTitle, String> {
    parse_title_of(MediaType::Anime, el, base)
}

/// Названия записи: русское, оригинал латиницей, английское, японское и синонимы.
fn names_of(el: &Value, name: &str) -> Vec<NameEntry> {
    let mut names = Vec::new();
    if let Some(ru) = s(el, "russian") {
        names.push(NameEntry {
            name: ru.into(),
            kind: NameKind::Main,
            lang: Some("ru".into()),
        });
    }
    names.push(NameEntry {
        name: name.into(),
        kind: NameKind::Orig,
        lang: None,
    });
    // название русского издания бывает общим на весь сезон («Атака титанов 3» у второй части): такое — не другое имя, а начало нашего
    let licensed = s(el, "licenseNameRu").filter(|n| {
        let main = s(el, "russian").unwrap_or_default();
        !crate::text::normalize(main).starts_with(&crate::text::normalize(n))
    });
    if let Some(n) = licensed {
        names.push(NameEntry {
            name: n.into(),
            kind: NameKind::Synonym,
            lang: Some("ru".into()),
        });
    }
    for (key, lang) in [("english", "en"), ("japanese", "ja")] {
        if let Some(n) = s(el, key).filter(|n| *n != name) {
            names.push(NameEntry {
                name: n.into(),
                kind: NameKind::Synonym,
                lang: Some(lang.into()),
            });
        }
    }
    if let Some(list) = el.get("synonyms").and_then(Value::as_array) {
        for syn in list
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|x| !x.is_empty())
        {
            names.push(NameEntry {
                name: syn.into(),
                kind: NameKind::Synonym,
                lang: None,
            });
        }
    }
    names
}

fn release_status_of(el: &Value) -> Option<ReleaseStatus> {
    match s(el, "status") {
        Some("anons") => Some(ReleaseStatus::Anons),
        Some("ongoing") => Some(ReleaseStatus::Ongoing),
        Some("released") => Some(ReleaseStatus::Released),
        Some("paused") => Some(ReleaseStatus::Paused),
        Some("discontinued") => Some(ReleaseStatus::Discontinued),
        _ => None,
    }
}

fn genres_of(el: &Value) -> Vec<GenreEntry> {
    el.get("genres")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|g| {
                    Some(GenreEntry {
                        key: s(g, "id")?.to_string(),
                        name_ru: s(g, "russian").map(str::to_string),
                        name_en: s(g, "name").map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_title_of(media: MediaType, el: &Value, base: &str) -> Result<SourceTitle, String> {
    let id = s(el, "id").ok_or("title without id")?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(format!("bad title id {id:?}"));
    }
    let name = s(el, "name").ok_or_else(|| format!("title {id} without name"))?;
    let rating = s(el, "rating").filter(|r| *r != "none");
    let censored = el.get("isCensored").and_then(Value::as_bool);
    let genres = genres_of(el);
    let score = el
        .get("score")
        .and_then(Value::as_f64)
        .filter(|x| *x > 0.0 && *x <= 10.0);
    let adult = Some(adult_vote(
        media,
        &genres,
        rating,
        censored == Some(true),
        score.is_some(),
    ));

    // у манги важны продолжения, у аниме — первоисточник; связи у обоих в одном поле
    let related = |of: MediaType| {
        (media == of)
            .then(|| el.get("related").and_then(Value::as_array))
            .flatten()
    };
    Ok(SourceTitle {
        provider: "shikimori".into(),
        external_id: id.to_string(),
        names: names_of(el, name),
        media,
        kind: match media {
            MediaType::Anime => s(el, "kind").and_then(canonical_kind),
            MediaType::Manga => s(el, "kind")
                .filter(|k| MANGA_KINDS.contains(k))
                .map(str::to_string),
        },
        release_status: release_status_of(el),
        episodes_total: positive(el, "episodes"),
        chapters_total: positive(el, "chapters"),
        volumes_total: positive(el, "volumes"),
        episodes_aired: int(el, "episodesAired")
            .and_then(|n| i32::try_from(n).ok())
            .map(|n| n.max(0)),
        duration_min: positive(el, "duration"),
        year: None,
        aired_on: el
            .pointer("/airedOn/date")
            .and_then(Value::as_str)
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()),
        next_episode_at: s(el, "nextEpisodeAt")
            .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
            .map(|d| d.with_timezone(&Utc)),
        // у Shikimori номера следующей серии нет: это вышедшие + 1 (есть, только если известно время)
        next_episode: s(el, "nextEpisodeAt").and_then(|_| {
            int(el, "episodesAired")
                .and_then(|n| i32::try_from(n).ok())
                .map(|n| n.max(0) + 1)
        }),
        score,
        description: s(el, "description")
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        poster_url: el
            .get("poster")
            .and_then(|p| s(p, "originalUrl").or_else(|| s(p, "mainUrl")))
            .filter(|p| !p.contains("missing_original"))
            .map(|p| absolute(base, p)),
        age_rating: rating.map(str::to_string),
        adult,
        genres,
        popularity: el
            .get("statusesStats")
            .and_then(Value::as_array)
            .map(|st| {
                st.iter()
                    .filter_map(|x| x.get("count").and_then(Value::as_i64))
                    .sum::<i64>()
            })
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0),
        cross_ids: s(el, "malId")
            .map(|m| {
                vec![CrossId {
                    provider: "mal".into(),
                    id: m.into(),
                }]
            })
            .unwrap_or_default(),
        franchise: s(el, "franchise").map(str::to_string),
        sequels: related(MediaType::Manga).map(|r| manga_ids(r, "sequel")),
        adapted_from: related(MediaType::Anime).map(|r| manga_ids(r, "adaptation")),
        origin: s(el, "origin").map(str::to_string),
        chapters_id: (media == MediaType::Manga)
            .then(|| el.get("externalLinks").and_then(Value::as_array))
            .flatten()
            .map(|links| {
                let mut ids = links
                    .iter()
                    .filter_map(|l| crate::mangaupdates::series_id_of(s(l, "url")?));
                ids.next().unwrap_or_default()
            }),
        url: Some(match media {
            MediaType::Anime => format!("{base}/animes/{id}"),
            MediaType::Manga => format!("{base}/mangas/{id}"),
        }),
    })
}
