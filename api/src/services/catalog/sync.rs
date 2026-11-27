//! Сохранение тайтлов Shikimori в каталог: маппинг ответа в строку и идемпотентный upsert.
//!
//! Два уровня данных. Запись «из списка» (`save_list`) даёт только основное и создаётся с `synced_at is null`: она невидима,
//! пока не придут детали (жанры, возрастной рейтинг, длительность, следующая серия). GraphQL отдаёт тайтлы сразу с деталями,
//! поэтому основной путь — `save_detail`: считается `is_adult` и выставляется `synced_at`. `is_hidden` (ручное скрытие админом) синхронизация не трогает.

use anyhow::{Result, bail};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, PgPool};

use super::visibility;
use crate::services::shikimori::{Anime, absolute_url};

#[derive(Debug, Clone, PartialEq)]
pub struct GenreRow {
    pub shikimori_id: i64,
    pub name_ru: String,
    pub name_en: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TitleRow {
    pub shikimori_id: i64,
    pub mal_id: Option<i64>,
    pub name_ru: Option<String>,
    pub name_orig: String,
    pub kind: Option<String>,
    pub release_status: String,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    pub duration_min: Option<i32>,
    pub aired_on: Option<NaiveDate>,
    pub next_episode_at: Option<DateTime<Utc>>,
    pub score: Option<f64>,
    pub description: Option<String>,
    pub poster_url: Option<String>,
    pub age_rating: Option<String>,
    pub members: i32,
    pub is_adult: bool,
    /// (название, вид `main|orig|synonym`, язык)
    pub names: Vec<(String, &'static str, Option<&'static str>)>,
    pub genres: Vec<GenreRow>,
}

fn non_empty(s: &Option<String>) -> Option<String> {
    s.as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn map_common(a: &Anime, base: &str) -> Result<TitleRow> {
    if a.id <= 0 || a.name.trim().is_empty() {
        bail!("anime without id or name");
    }
    let release_status = match a.status.as_str() {
        s @ ("anons" | "ongoing" | "released") => s.to_string(),
        other => bail!("unknown anime status {other:?} (id {})", a.id),
    };
    // 0 серий у Shikimori = «число неизвестно» (так приходят идущие тайтлы вроде «Ван-Пис»).
    let episodes_total = a
        .episodes
        .filter(|n| *n > 0)
        .and_then(|n| i32::try_from(n).ok());
    let score = a
        .score
        .as_deref()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|s| *s > 0.0 && *s <= 10.0);
    let poster_url = a
        .image
        .as_ref()
        .and_then(|i| i.original.as_deref().or(i.preview.as_deref()))
        .filter(|p| !p.contains("missing_original"))
        .map(|p| absolute_url(base, p));
    let name_orig = a.name.trim().to_string();
    let name_ru = non_empty(&a.russian);
    let mut names = Vec::new();
    if let Some(ru) = &name_ru {
        names.push((ru.clone(), "main", Some("ru")));
    }
    names.push((name_orig.clone(), "orig", None));
    Ok(TitleRow {
        shikimori_id: a.id,
        mal_id: None,
        name_ru,
        name_orig,
        kind: non_empty(&a.kind),
        release_status,
        episodes_total,
        episodes_aired: a
            .episodes_aired
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(0)
            .max(0),
        duration_min: None,
        aired_on: a
            .aired_on
            .as_deref()
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()),
        next_episode_at: None,
        score,
        description: None,
        poster_url,
        age_rating: None,
        members: 0,
        is_adult: false,
        names,
        genres: Vec::new(),
    })
}

/// Строка из элемента списка: без деталей, `is_adult` пока неизвестен (запись невидима до деталей).
pub fn map_list(a: &Anime, base: &str) -> Result<TitleRow> {
    map_common(a, base)
}

/// Строка из ответа `GET /api/animes/:id`: с деталями и вычисленным `is_adult`.
pub fn map_detail(a: &Anime, base: &str, hide_r_plus: bool) -> Result<TitleRow> {
    let mut row = map_common(a, base)?;
    row.mal_id = a.myanimelist_id.filter(|id| *id > 0);
    row.duration_min = a
        .duration
        .filter(|d| *d > 0)
        .and_then(|d| i32::try_from(d).ok());
    row.next_episode_at = a
        .next_episode_at
        .as_deref()
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.with_timezone(&Utc));
    row.description = non_empty(&a.description).map(|d| clean_description(&d));
    row.age_rating = non_empty(&a.rating);
    row.members = a
        .rates_statuses_stats
        .iter()
        .map(|s| s.value.max(0))
        .sum::<i64>()
        .min(i64::from(i32::MAX)) as i32;
    row.genres = a
        .genres
        .iter()
        .map(|g| GenreRow {
            shikimori_id: g.id,
            name_ru: g
                .russian
                .clone()
                .filter(|r| !r.trim().is_empty())
                .unwrap_or_else(|| g.name.clone()),
            name_en: g.name.clone(),
        })
        .collect();
    // К рейтингу и жанрам добавляем собственную цензуру Shikimori (`isCensored` из GraphQL): осторожнее, чем рискнуть 18+.
    row.is_adult = a.censored
        || visibility::is_adult(
            a.rating.as_deref(),
            a.genres.iter().map(|g| g.id),
            hide_r_plus,
        );
    // Дополнительные поисковые названия: синонимы, английское и японское.
    let mut seen: Vec<String> = row.names.iter().map(|(n, _, _)| n.clone()).collect();
    let extra = a
        .synonyms
        .iter()
        .map(|n| (n, None))
        .chain(a.english.iter().map(|n| (n, Some("en"))))
        .chain(a.japanese.iter().map(|n| (n, Some("ja"))));
    for (name, lang) in extra {
        if let Some(name) = name.as_deref().map(str::trim).filter(|n| !n.is_empty())
            && !seen.iter().any(|s| s == name)
        {
            seen.push(name.to_string());
            row.names.push((name.to_string(), "synonym", lang));
        }
    }
    Ok(row)
}

/// Описание Shikimori размечено BB-кодами (`[character=1]Имя[/character]`, `[b]…[/b]`): оставляем текст, убираем теги.
pub fn clean_description(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        match after.find(']') {
            Some(end) if end <= 120 && looks_like_tag(&after[1..end]) => rest = &after[end + 1..],
            _ => {
                out.push('[');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

fn looks_like_tag(inner: &str) -> bool {
    let name = inner.strip_prefix('/').unwrap_or(inner);
    let name = name.split('=').next().unwrap_or(name);
    // Имя тега начинается с буквы: `[1]` и `[2024]` в тексте остаются как есть.
    name.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
}

/// Нормализация названия и запроса: регистр, `ё → е`, пробелы. Та же, что у generated-колонки `title_names.name_norm`.
pub fn normalize(s: &str) -> String {
    s.to_lowercase()
        .replace('ё', "е")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

async fn save_names(conn: &mut PgConnection, title_id: i64, row: &TitleRow) -> Result<()> {
    let names: Vec<&str> = row.names.iter().map(|(n, _, _)| n.as_str()).collect();
    sqlx::query("delete from catalog.title_names where title_id = $1 and name <> all($2)")
        .bind(title_id)
        .bind(&names)
        .execute(&mut *conn)
        .await?;
    for (name, kind, lang) in &row.names {
        sqlx::query(
            "insert into catalog.title_names (title_id, name, lang, kind) values ($1, $2, $3, $4)
             on conflict (title_id, name) do update set kind = excluded.kind, lang = excluded.lang",
        )
        .bind(title_id)
        .bind(name)
        .bind(lang)
        .bind(kind)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Сохраняет тайтл из списка: основные поля, имена; жанры, рейтинг и видимость не трогает. Возвращает id тайтла.
pub async fn save_list(db: &PgPool, row: &TitleRow) -> Result<i64> {
    let mut tx = db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "insert into catalog.titles
             (media_type, shikimori_id, name_ru, name_orig, kind, release_status, episodes_total, episodes_aired,
              aired_on, score, poster_url)
         values ('anime', $1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         on conflict (media_type, shikimori_id) do update set
             name_ru = excluded.name_ru, name_orig = excluded.name_orig, kind = excluded.kind,
             release_status = excluded.release_status, episodes_total = excluded.episodes_total,
             episodes_aired = excluded.episodes_aired, aired_on = coalesce(excluded.aired_on, catalog.titles.aired_on),
             score = excluded.score, poster_url = coalesce(excluded.poster_url, catalog.titles.poster_url)
         returning id",
    )
    .bind(row.shikimori_id)
    .bind(&row.name_ru)
    .bind(&row.name_orig)
    .bind(&row.kind)
    .bind(&row.release_status)
    .bind(row.episodes_total)
    .bind(row.episodes_aired)
    .bind(row.aired_on)
    .bind(row.score)
    .bind(&row.poster_url)
    .fetch_one(&mut *tx)
    .await?;
    save_names(&mut tx, id, row).await?;
    tx.commit().await?;
    Ok(id)
}

/// Сохраняет тайтл с деталями: всё из [`save_list`], плюс жанры, рейтинг, `is_adult` и `synced_at`.
pub async fn save_detail(db: &PgPool, row: &TitleRow) -> Result<i64> {
    let mut tx = db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "insert into catalog.titles
             (media_type, shikimori_id, mal_id, name_ru, name_orig, kind, release_status, episodes_total, episodes_aired,
              duration_min, aired_on, next_episode_at, score, description, poster_url, age_rating, members, is_adult, synced_at)
         values ('anime', $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, now())
         on conflict (media_type, shikimori_id) do update set
             mal_id = excluded.mal_id, name_ru = excluded.name_ru, name_orig = excluded.name_orig, kind = excluded.kind,
             release_status = excluded.release_status, episodes_total = excluded.episodes_total,
             episodes_aired = excluded.episodes_aired, duration_min = excluded.duration_min, aired_on = excluded.aired_on,
             next_episode_at = excluded.next_episode_at, score = excluded.score, description = excluded.description,
             poster_url = coalesce(excluded.poster_url, catalog.titles.poster_url), age_rating = excluded.age_rating,
             members = excluded.members, is_adult = excluded.is_adult, synced_at = now()
         returning id",
    )
    .bind(row.shikimori_id)
    .bind(row.mal_id)
    .bind(&row.name_ru)
    .bind(&row.name_orig)
    .bind(&row.kind)
    .bind(&row.release_status)
    .bind(row.episodes_total)
    .bind(row.episodes_aired)
    .bind(row.duration_min)
    .bind(row.aired_on)
    .bind(row.next_episode_at)
    .bind(row.score)
    .bind(&row.description)
    .bind(&row.poster_url)
    .bind(&row.age_rating)
    .bind(row.members)
    .bind(row.is_adult)
    .fetch_one(&mut *tx)
    .await?;
    save_names(&mut tx, id, row).await?;

    let mut genre_ids = Vec::with_capacity(row.genres.len());
    for g in &row.genres {
        let gid: i64 = sqlx::query_scalar(
            "insert into catalog.genres (shikimori_id, name_ru, name_en, is_adult) values ($1, $2, $3, $4)
             on conflict (shikimori_id) do update set name_ru = excluded.name_ru, name_en = excluded.name_en,
                                                      is_adult = excluded.is_adult
             returning id",
        )
        .bind(g.shikimori_id)
        .bind(&g.name_ru)
        .bind(&g.name_en)
        .bind(visibility::is_adult_genre(g.shikimori_id))
        .fetch_one(&mut *tx)
        .await?;
        genre_ids.push(gid);
    }
    sqlx::query("delete from catalog.title_genres where title_id = $1 and genre_id <> all($2)")
        .bind(id)
        .bind(&genre_ids)
        .execute(&mut *tx)
        .await?;
    for gid in &genre_ids {
        sqlx::query(
            "insert into catalog.title_genres (title_id, genre_id) values ($1, $2) on conflict do nothing",
        )
        .bind(id)
        .bind(gid)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::shikimori::{Genre, Image, StatusStat};

    fn base_anime() -> Anime {
        Anime {
            id: 21,
            name: "One Piece".into(),
            russian: Some("Ван-Пис".into()),
            image: Some(Image {
                original: Some("/system/animes/original/21.jpg?1".into()),
                preview: None,
            }),
            kind: Some("tv".into()),
            score: Some("8.72".into()),
            status: "ongoing".into(),
            episodes: Some(0),
            episodes_aired: Some(1180),
            aired_on: Some("1999-10-20".into()),
            ..Anime::default()
        }
    }

    #[test]
    fn zero_episodes_means_unknown_total() {
        let row = map_list(&base_anime(), "https://shikimori.io").unwrap();
        assert_eq!(row.episodes_total, None);
        assert_eq!(row.episodes_aired, 1180);
        assert_eq!(row.score, Some(8.72));
        assert_eq!(
            row.poster_url.as_deref(),
            Some("https://shikimori.io/system/animes/original/21.jpg?1")
        );
        assert_eq!(row.aired_on, NaiveDate::from_ymd_opt(1999, 10, 20));
    }

    #[test]
    fn missing_poster_placeholder_is_not_stored() {
        let mut a = base_anime();
        a.image = Some(Image {
            original: Some("/assets/globals/missing_original.jpg".into()),
            preview: None,
        });
        assert_eq!(map_list(&a, "https://s").unwrap().poster_url, None);
    }

    #[test]
    fn detail_collects_names_genres_members_and_adult_flag() {
        let mut a = base_anime();
        a.synonyms = vec![Some("Большой куш".into()), None, Some("  ".into())];
        a.english = vec![Some("One Piece".into())];
        a.japanese = vec![Some("ONE PIECE".into())];
        a.rating = Some("pg_13".into());
        a.duration = Some(24);
        a.next_episode_at = Some("2026-11-29T17:15:00.000+03:00".into());
        a.genres = vec![Genre {
            id: 1,
            name: "Action".into(),
            russian: Some("Экшен".into()),
        }];
        a.rates_statuses_stats = vec![StatusStat { value: 10 }, StatusStat { value: 5 }];
        a.myanimelist_id = Some(21);
        let row = map_detail(&a, "https://shikimori.io", false).unwrap();
        assert_eq!(row.members, 15);
        assert_eq!(row.duration_min, Some(24));
        assert_eq!(
            row.next_episode_at.unwrap().to_rfc3339(),
            "2026-11-29T14:15:00+00:00"
        );
        assert!(!row.is_adult);
        assert_eq!(row.genres[0].name_ru, "Экшен");
        let names: Vec<&str> = row.names.iter().map(|(n, _, _)| n.as_str()).collect();
        // «One Piece» из english совпадает с name и не дублируется; «ONE PIECE» отличается регистром и остаётся
        assert_eq!(names, ["Ван-Пис", "One Piece", "Большой куш", "ONE PIECE"]);
    }

    #[test]
    fn shikimori_own_censorship_flag_hides_a_title_too() {
        let mut a = base_anime();
        a.rating = Some("pg_13".into());
        a.censored = true;
        assert!(map_detail(&a, "https://s", false).unwrap().is_adult);
        a.censored = false;
        assert!(!map_detail(&a, "https://s", false).unwrap().is_adult);
    }

    #[test]
    fn adult_titles_are_flagged_by_rating_and_by_genre() {
        let mut a = base_anime();
        a.rating = Some("rx".into());
        assert!(map_detail(&a, "https://s", false).unwrap().is_adult);
        a.rating = Some("pg_13".into());
        a.genres = vec![Genre {
            id: 12,
            name: "Hentai".into(),
            russian: None,
        }];
        let row = map_detail(&a, "https://s", false).unwrap();
        assert!(row.is_adult);
        assert_eq!(row.genres[0].name_ru, "Hentai");
    }

    #[test]
    fn broken_items_are_rejected_not_stored() {
        let mut a = base_anime();
        a.status = "weird".into();
        assert!(map_list(&a, "https://s").is_err());
        let mut b = base_anime();
        b.name = " ".into();
        assert!(map_list(&b, "https://s").is_err());
    }

    #[test]
    fn bbcode_is_stripped_from_descriptions() {
        assert_eq!(
            clean_description(
                "Король, [character=4883]Роджер[/character], был [b]первым[/b] [spoiler=x]тут[/spoiler]. [1] и [Это не тег]"
            ),
            "Король, Роджер, был первым тут. [1] и [Это не тег]"
        );
        assert_eq!(clean_description("без тегов"), "без тегов");
    }

    #[test]
    fn normalization_unifies_case_yo_and_spaces() {
        assert_eq!(normalize("  Ёжик   В ТУМАНЕ "), "ежик в тумане");
    }
}
