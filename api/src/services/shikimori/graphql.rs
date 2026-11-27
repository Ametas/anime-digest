//! GraphQL Shikimori (`/api/graphql`): тайтлы сразу с деталями одним запросом.
//!
//! Схема в документации недоступна, поля сняты интроспекцией живого API. Ограничения: глубина запроса ≤ 5, `limit` ≤ 50.
//! Значения подставляются в текст запроса (а не передаются переменными), потому что типы аргументов у Shikimori не публикуются;
//! строки экранируются как JSON-строки (это допустимый литерал GraphQL), числа и перечисления берутся только из наших констант.

use serde::Deserialize;

use super::{Anime, Genre, Image, ShikiError, StatusStat, absolute_url};

#[derive(Debug, Clone, Default)]
pub struct AnimeQuery {
    /// Выборка по списку id (до 50).
    pub ids: Vec<i64>,
    /// Поиск по названию (русскому, английскому, японскому, синонимам).
    pub search: Option<String>,
    /// `ongoing`, `anons`, `released` или через запятую.
    pub status: Option<&'static str>,
    /// `popularity`, `ranked` и т. п. (перечисление, подставляется как есть).
    pub order: Option<&'static str>,
    pub page: u32,
    pub limit: u32,
    /// `Some(true)` — Shikimori сам не отдаёт 18+; `Some(false)` — отдаёт (нужно, чтобы пометить `is_adult`).
    pub censored: Option<bool>,
}

const FIELDS: &str = "id malId name russian english japanese synonyms kind rating score status episodes episodesAired duration \
    airedOn { date } nextEpisodeAt isCensored poster { originalUrl mainUrl } genres { id name russian kind } description \
    statusesStats { status count }";

pub fn build_query(q: &AnimeQuery) -> String {
    let mut args: Vec<String> = Vec::new();
    if !q.ids.is_empty() {
        let ids: Vec<String> = q.ids.iter().take(50).map(i64::to_string).collect();
        args.push(format!("ids: {}", json_string(&ids.join(","))));
    }
    if let Some(s) = &q.search {
        args.push(format!("search: {}", json_string(s)));
    }
    if let Some(s) = q.status {
        args.push(format!("status: {}", json_string(s)));
    }
    if let Some(o) = q.order {
        args.push(format!("order: {o}"));
    }
    args.push(format!("page: {}", q.page.max(1)));
    args.push(format!("limit: {}", q.limit.clamp(1, 50)));
    if let Some(c) = q.censored {
        args.push(format!("censored: {c}"));
    }
    format!("{{ animes({}) {{ {FIELDS} }} }}", args.join(", "))
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

#[derive(Debug, Deserialize)]
pub struct Response {
    data: Option<Data>,
    errors: Option<Vec<GqlError>>,
}

#[derive(Debug, Deserialize)]
struct GqlError {
    message: String,
}

#[derive(Debug, Deserialize)]
struct Data {
    animes: Option<Vec<GqlAnime>>,
}

#[derive(Debug, Deserialize)]
struct AiredOn {
    date: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Poster {
    original_url: Option<String>,
    main_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GqlGenre {
    id: String,
    name: String,
    russian: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GqlStat {
    count: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct GqlAnime {
    id: String,
    mal_id: Option<String>,
    name: String,
    russian: Option<String>,
    english: Option<String>,
    japanese: Option<String>,
    synonyms: Vec<String>,
    kind: Option<String>,
    rating: Option<String>,
    score: Option<f64>,
    status: Option<String>,
    episodes: Option<i64>,
    episodes_aired: Option<i64>,
    duration: Option<i64>,
    aired_on: Option<AiredOn>,
    next_episode_at: Option<String>,
    is_censored: Option<bool>,
    poster: Option<Poster>,
    genres: Vec<GqlGenre>,
    description: Option<String>,
    statuses_stats: Vec<GqlStat>,
}

impl GqlAnime {
    /// В форму REST-ответа с деталями: дальше работает общий маппинг в каталог.
    fn into_anime(self, base: &str) -> Option<Anime> {
        let id: i64 = self.id.parse().ok()?;
        let poster = self.poster.and_then(|p| p.original_url.or(p.main_url));
        Some(Anime {
            id,
            name: self.name,
            russian: self.russian,
            image: poster.map(|u| Image {
                original: Some(absolute_url(base, &u)),
                preview: None,
            }),
            kind: self.kind,
            score: self.score.map(|s| s.to_string()),
            status: self.status.unwrap_or_default(),
            episodes: self.episodes,
            episodes_aired: self.episodes_aired,
            aired_on: self.aired_on.and_then(|a| a.date),
            english: vec![self.english],
            japanese: vec![self.japanese],
            synonyms: self.synonyms.into_iter().map(Some).collect(),
            rating: self.rating,
            duration: self.duration,
            description: self.description,
            next_episode_at: self.next_episode_at,
            myanimelist_id: self.mal_id.and_then(|m| m.parse().ok()),
            genres: self
                .genres
                .into_iter()
                .filter_map(|g| {
                    Some(Genre {
                        id: g.id.parse().ok()?,
                        name: g.name,
                        russian: g.russian,
                    })
                })
                .collect(),
            rates_statuses_stats: self
                .statuses_stats
                .into_iter()
                .map(|s| StatusStat {
                    value: s.count.unwrap_or(0),
                })
                .collect(),
            censored: self.is_censored.unwrap_or(false),
        })
    }
}

impl Response {
    /// Ошибки GraphQL приходят с HTTP 200: считаем их сбоем источника (пробуем позже), а не пустым результатом.
    pub fn into_animes(self, base: &str) -> Result<Vec<Anime>, ShikiError> {
        if let Some(errors) = self.errors.filter(|e| !e.is_empty()) {
            let msg = errors
                .into_iter()
                .map(|e| e.message)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(ShikiError::Unavailable(format!("graphql: {msg}")));
        }
        let list = self
            .data
            .and_then(|d| d.animes)
            .ok_or_else(|| ShikiError::Unavailable("graphql: empty data".into()))?;
        Ok(list
            .into_iter()
            .filter_map(|a| a.into_anime(base))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_inlines_escaped_arguments_and_caps_the_limit() {
        let q = build_query(&AnimeQuery {
            search: Some("Solo \"Leveling\"\n".into()),
            page: 0,
            limit: 500,
            censored: Some(true),
            ..AnimeQuery::default()
        });
        assert!(q.contains(r#"search: "Solo \"Leveling\"\n""#), "{q}");
        assert!(q.contains("page: 1, limit: 50, censored: true"), "{q}");
        assert!(q.starts_with("{ animes(") && q.ends_with("} }"));
        let q = build_query(&AnimeQuery {
            ids: vec![1, 2, 3],
            status: Some("ongoing,anons"),
            order: Some("popularity"),
            page: 2,
            limit: 50,
            ..AnimeQuery::default()
        });
        assert!(
            q.contains(r#"ids: "1,2,3""#)
                && q.contains(r#"status: "ongoing,anons""#)
                && q.contains("order: popularity"),
            "{q}"
        );
        // не больше 50 id
        let many = build_query(&AnimeQuery {
            ids: (1..=80).collect(),
            ..AnimeQuery::default()
        });
        assert!(many.contains("50") && !many.contains(",51,"), "{many}");
    }

    #[test]
    fn response_maps_into_the_common_anime_shape() {
        let json = r#"{"data":{"animes":[{"id":"52299","malId":"52299","name":"Ore dake Level Up na Ken","russian":"Поднятие уровня в одиночку",
            "english":"Solo Leveling","japanese":"俺だけレベルアップな件","synonyms":["I Level Up Alone"],"kind":"tv","rating":"r","score":8.14,
            "status":"released","episodes":12,"episodesAired":12,"duration":23,"airedOn":{"date":"2024-01-07"},"nextEpisodeAt":null,
            "isCensored":false,"poster":{"originalUrl":"https://shikimori.io/uploads/poster/animes/52299/x.jpeg","mainUrl":null},
            "genres":[{"id":"1","name":"Action","russian":"Экшен","kind":"genre"}],"description":"d",
            "statusesStats":[{"status":"planned","count":10},{"status":"completed","count":5}]}]}}"#;
        let r: Response = serde_json::from_str(json).unwrap();
        let list = r.into_animes("https://shikimori.io").unwrap();
        assert_eq!(list.len(), 1);
        let a = &list[0];
        assert_eq!(
            (a.id, a.russian.as_deref(), a.rating.as_deref()),
            (52299, Some("Поднятие уровня в одиночку"), Some("r"))
        );
        assert_eq!(a.aired_on.as_deref(), Some("2024-01-07"));
        assert_eq!(
            a.rates_statuses_stats.iter().map(|s| s.value).sum::<i64>(),
            15
        );
        assert_eq!(a.english, vec![Some("Solo Leveling".to_string())]);
        assert!(!a.censored);
        assert_eq!(
            a.image.as_ref().and_then(|i| i.original.as_deref()),
            Some("https://shikimori.io/uploads/poster/animes/52299/x.jpeg")
        );
    }

    #[test]
    fn graphql_errors_are_a_source_failure_not_an_empty_result() {
        let r: Response =
            serde_json::from_str(r#"{"errors":[{"message":"Query has depth of 6"}]}"#).unwrap();
        assert!(
            matches!(r.into_animes("https://s"), Err(ShikiError::Unavailable(m)) if m.contains("depth"))
        );
        let r: Response = serde_json::from_str(r#"{"data":{"animes":[]}}"#).unwrap();
        assert!(r.into_animes("https://s").unwrap().is_empty());
        let r: Response = serde_json::from_str(r#"{"data":null}"#).unwrap();
        assert!(r.into_animes("https://s").is_err());
    }
}
