//! Правило 18+ и скрытых тайтлов. Единственное место, где решается, виден ли тайтл:
//!
//! * при слиянии записей источников ([`super::merge`]) выставляется `catalog.titles.is_adult` — **осторожно: тайтл скрыт, если за 18+
//!   проголосовал хотя бы один источник** (в том числе выключенный, пока его запись хранится);
//! * SQL-предикат `visible!("t")` (см. `services/mod.rs`) исключает такие тайтлы из любых выборок;
//! * [`require_visible`] защищает действия над конкретным тайтлом (добавление в дневник).
//!
//! Голос источника: Shikimori — рейтинг `rx`, жанр из списка 18+ или `isCensored` (у аниме — если рейтинг не обычный: «Тетрадь смерти» помечена, но не хентай); AniList — `isAdult` или жанр Hentai; MyAnimeList — `nsfw=black`
//! или рейтинг `rx`; AniLiberty голоса не даёт (их `R18_PLUS` ставят и не-хентайным тайтлам). `r_plus` и `gray` («лёгкая нагота», ecchi) по умолчанию не скрываются:
//! под ними много обычных сериалов; `CATALOG_HIDE_R_PLUS=true` включает скрытие.

use sqlx::PgConnection;

use crate::{error::ApiError, services::providers::MediaType};

// Жанры 18+ по id Shikimori: список живёт рядом с разбором записей источника (крейт провайдеров его использует), здесь — тот же список.
pub use anime_providers::adult::{ADULT_GENRE_IDS, is_adult_genre};

/// Тайтл исключён флагами 18+ или скрыт — Rust-вариант SQL-условия `excluded!` (флаги прочитаны вместе с записью источника).
/// Единственное место этой проверки: «проверен ли тайтл воркером» (`synced_at`) каждое место решает отдельно.
pub fn is_excluded(is_adult: bool, is_hidden: bool) -> bool {
    is_adult || is_hidden
}

/// Что нужно знать о видимом тайтле перед действием над ним.
#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct TitleFacts {
    pub id: i64,
    /// Колонка `media_type`.
    pub media_type: String,
    pub chapters_total: Option<i32>,
    pub volumes_total: Option<i32>,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    pub release_status: String,
}

impl TitleFacts {
    pub fn media(&self) -> MediaType {
        MediaType::from_column(&self.media_type)
    }

    /// Сколько глав или томов в закончившейся манге. Пока она выходит (или приостановлена), число у источника отстаёт или пустое, поэтому
    /// потолка нет: иначе у выходящей нельзя было бы отметить ни одной главы.
    fn finished(&self, total: Option<i32>) -> Option<i32> {
        matches!(self.release_status.as_str(), "released" | "discontinued")
            .then_some(total)
            .flatten()
            .filter(|t| *t > 0)
    }

    /// Последний том закончившейся манги; `None` — неизвестен или это аниме. Он же потолок для томов.
    pub fn last_volume(&self) -> Option<i32> {
        match self.media() {
            MediaType::Manga => self.finished(self.volumes_total),
            MediaType::Anime => None,
        }
    }

    /// Максимальный прогресс, который можно отметить; `None` — потолка нет.
    ///
    /// * известное число серий — оно; у идущего тайтла дополнительно не больше числа вышедших (невышедшее не посмотреть);
    /// * число серий неизвестно (идущий или анонс) — число вышедших;
    /// * анонс — 0: смотреть пока нечего;
    /// * ничего не известно (вышедший тайтл без данных) — потолка нет.
    ///
    /// У манги прогресс — главы: потолок есть только у закончившейся, у анонса он 0.
    pub fn ceiling(&self) -> Option<i32> {
        if self.media() == MediaType::Manga {
            return match self.release_status.as_str() {
                "anons" => Some(0),
                _ => self.finished(self.chapters_total),
            };
        }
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

    /// Номер последней серии (у манги — главы), если он известен: его достижение завершает запись.
    pub fn last_episode(&self) -> Option<i32> {
        if self.media() == MediaType::Manga {
            return self.finished(self.chapters_total);
        }
        self.episodes_total.filter(|t| *t > 0)
    }
}

macro_rules! facts_of {
    ($visible:expr) => {
        concat!(
            "select t.id, t.media_type, t.episodes_total, t.episodes_aired, t.chapters_total, t.volumes_total, t.release_status
             from catalog.titles t where t.id = $1 and ",
            $visible
        )
    };
}

/// Аниме, которое можно показывать и добавлять. 18+, скрытый, ещё не проверенный и несуществующий тайтл — одинаково `404`,
/// чтобы нельзя было отличить «скрыт» от «нет». Манга — тоже `404`: подписки на серии, озвучка и источники к ней не относятся.
pub async fn require_visible(
    conn: &mut PgConnection,
    title_id: i64,
) -> Result<TitleFacts, ApiError> {
    one(conn, facts_of!(visible!("t")), title_id).await
}

/// То же для аниме и манги: запись дневника.
pub async fn require_visible_any(
    conn: &mut PgConnection,
    title_id: i64,
) -> Result<TitleFacts, ApiError> {
    one(conn, facts_of!(visible_any!("t")), title_id).await
}

async fn one(
    conn: &mut PgConnection,
    sql: &'static str,
    title_id: i64,
) -> Result<TitleFacts, ApiError> {
    sqlx::query_as(sql)
        .bind(title_id)
        .fetch_optional(conn)
        .await?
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

    #[test]
    fn manga_has_a_ceiling_only_when_it_is_finished() {
        let manga = |status: &str, chapters, volumes| TitleFacts {
            media_type: "manga".into(),
            release_status: status.into(),
            chapters_total: chapters,
            volumes_total: volumes,
            ..Default::default()
        };
        let berserk = manga("ongoing", None, None);
        assert_eq!((berserk.ceiling(), berserk.last_episode()), (None, None));
        // у приостановленной число глав — сколько вышло на сегодня, а не сколько всего
        let vagabond = manga("paused", Some(327), Some(37));
        assert_eq!((vagabond.ceiling(), vagabond.last_volume()), (None, None));
        for status in ["released", "discontinued"] {
            let done = manga(status, Some(33), Some(7));
            assert_eq!((done.ceiling(), done.last_episode()), (Some(33), Some(33)));
            assert_eq!(done.last_volume(), Some(7));
        }
        assert_eq!(manga("anons", None, None).ceiling(), Some(0));
    }
}
