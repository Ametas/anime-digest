//! Правило 18+ и скрытых тайтлов. Единственное место, где решается, виден ли тайтл:
//!
//! * при загрузке деталей [`is_adult`] выставляет `catalog.titles.is_adult`;
//! * SQL-предикат `visible!("t")` (см. `services/mod.rs`) исключает такие тайтлы из любых выборок;
//! * [`require_visible`] защищает действия над конкретным тайтлом (добавление в дневник).
//!
//! Как определяем 18+: цензура самого Shikimori (`isCensored`), рейтинг `rx` или жанр из списка Shikimori (Hentai, Erotica, Yaoi, Yuri, Doujinshi; id взяты из исходников
//! Shikimori, `app/models/genre.rb`, для аниме и манги). `r_plus` («лёгкая нагота») по умолчанию не скрывается:
//! под ним много обычных сериалов; `CATALOG_HIDE_R_PLUS=true` включает скрытие.

use sqlx::PgConnection;

use crate::error::ApiError;

/// Жанры 18+: Hentai 12/59, Doujinshi 61, Erotica 539/540, Yaoi 33/65, Yuri 34/75.
pub const ADULT_GENRE_IDS: [i64; 9] = [12, 59, 61, 539, 540, 33, 65, 34, 75];

pub fn is_adult_genre(shikimori_genre_id: i64) -> bool {
    ADULT_GENRE_IDS.contains(&shikimori_genre_id)
}

/// 18+ по рейтингу и жанрам Shikimori.
pub fn is_adult(
    rating: Option<&str>,
    genre_ids: impl IntoIterator<Item = i64>,
    hide_r_plus: bool,
) -> bool {
    match rating {
        Some("rx") => return true,
        Some("r_plus") if hide_r_plus => return true,
        _ => {}
    }
    genre_ids.into_iter().any(is_adult_genre)
}

/// Что нужно знать о видимом тайтле перед действием над ним.
#[derive(Debug, Clone)]
pub struct TitleFacts {
    pub id: i64,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    pub release_status: String,
}

impl TitleFacts {
    /// Максимальный прогресс, который можно отметить; `None` — потолка нет.
    ///
    /// * известное число серий — оно; у идущего тайтла дополнительно не больше числа вышедших (невышедшее не посмотреть);
    /// * число серий неизвестно (идущий или анонс) — число вышедших;
    /// * анонс — 0: смотреть пока нечего;
    /// * ничего не известно (вышедший тайтл без данных) — потолка нет.
    pub fn ceiling(&self) -> Option<i32> {
        let aired = self.episodes_aired.max(0);
        let total = self.episodes_total.filter(|t| *t > 0);
        match (self.release_status.as_str(), total) {
            ("anons", _) => Some(aired),
            ("ongoing", Some(t)) if aired > 0 => Some(t.min(aired)),
            ("ongoing", None) => Some(aired),
            (_, Some(t)) => Some(t),
            (_, None) if aired > 0 => Some(aired),
            (_, None) => None,
        }
    }

    /// Номер последней серии, если число серий известно: его достижение завершает запись.
    pub fn last_episode(&self) -> Option<i32> {
        self.episodes_total.filter(|t| *t > 0)
    }
}

/// Тайтл, который можно показывать и добавлять. 18+, скрытый, ещё не проверенный и несуществующий тайтл — одинаково `404`,
/// чтобы нельзя было отличить «скрыт» от «нет».
pub async fn require_visible(
    conn: &mut PgConnection,
    title_id: i64,
) -> Result<TitleFacts, ApiError> {
    let row: Option<(i64, Option<i32>, i32, String)> = sqlx::query_as(concat!(
        "select t.id, t.episodes_total, t.episodes_aired, t.release_status from catalog.titles t where t.id = $1 and ",
        visible!("t")
    ))
    .bind(title_id)
    .fetch_optional(conn)
    .await?;
    row.map(
        |(id, episodes_total, episodes_aired, release_status)| TitleFacts {
            id,
            episodes_total,
            episodes_aired,
            release_status,
        },
    )
    .ok_or_else(|| ApiError::NotFound("title not found".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rx_rating_is_adult() {
        assert!(is_adult(Some("rx"), [], false));
        assert!(!is_adult(Some("pg_13"), [1, 2], false));
        assert!(!is_adult(None, [], false));
    }

    #[test]
    fn adult_genres_are_adult_for_anime_and_manga_ids() {
        for id in ADULT_GENRE_IDS {
            assert!(is_adult(Some("pg_13"), [1, id], false), "genre {id}");
        }
        // Экшен, романтика, этти: не 18+ по нашему правилу
        assert!(!is_adult(Some("r"), [1, 22, 9], false));
    }

    #[test]
    fn r_plus_is_hidden_only_by_flag() {
        assert!(!is_adult(Some("r_plus"), [], false));
        assert!(is_adult(Some("r_plus"), [], true));
    }
}
