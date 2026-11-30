//! Правило 18+ и скрытых тайтлов. Единственное место, где решается, виден ли тайтл:
//!
//! * при слиянии записей источников ([`super::merge`]) выставляется `catalog.titles.is_adult` — **осторожно: тайтл скрыт, если за 18+
//!   проголосовал хотя бы один источник** (в том числе выключенный, пока его запись хранится);
//! * SQL-предикат `visible!("t")` (см. `services/mod.rs`) исключает такие тайтлы из любых выборок;
//! * [`require_visible`] защищает действия над конкретным тайтлом (добавление в дневник).
//!
//! Голос источника: Shikimori — `isCensored`, рейтинг `rx` или жанр из списка 18+; AniList — `isAdult` или жанр Hentai; MyAnimeList — `nsfw=black`
//! или рейтинг `rx`; AniLiberty голоса не даёт (их `R18_PLUS` ставят и не-хентайным тайтлам). `r_plus` и `gray` («лёгкая нагота», ecchi) по умолчанию не скрываются:
//! под ними много обычных сериалов; `CATALOG_HIDE_R_PLUS=true` включает скрытие.

use sqlx::PgConnection;

use crate::error::ApiError;

/// Жанры 18+: Hentai 12/59, Doujinshi 61, Erotica 539/540, Yaoi 33/65, Yuri 34/75.
pub const ADULT_GENRE_IDS: [i64; 9] = [12, 59, 61, 539, 540, 33, 65, 34, 75];

pub fn is_adult_genre(shikimori_genre_id: i64) -> bool {
    ADULT_GENRE_IDS.contains(&shikimori_genre_id)
}

/// Тайтл исключён флагами 18+ или скрыт — Rust-вариант SQL-условия `excluded!` (флаги прочитаны вместе с записью источника).
/// Единственное место этой проверки: «проверен ли тайтл воркером» (`synced_at`) каждое место решает отдельно.
pub fn is_excluded(is_adult: bool, is_hidden: bool) -> bool {
    is_adult || is_hidden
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
    fn adult_genres_cover_anime_and_manga_ids() {
        for id in ADULT_GENRE_IDS {
            assert!(is_adult_genre(id), "genre {id}");
        }
        // Экшен, романтика, этти: не 18+ по нашему правилу
        for id in [1, 22, 9] {
            assert!(!is_adult_genre(id), "genre {id}");
        }
    }
}
