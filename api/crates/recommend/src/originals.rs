//! Первоисточники: манга той же истории, что аниме из дневника. Подбор манги слегка поднимает её саму и учитывает «похожие» на неё — единственное, что известно о
//! читателе, у которого в дневнике только аниме (`docs/manga/recommendations.md`).

use std::collections::HashMap;

use sqlx::PgPool;

use crate::taste::{Affinity, TitleSignal};
use anime_core::error::ApiError;

#[derive(Default)]
pub struct Originals {
    /// История (`story_of!`) → аниме дневника, которое ей соответствует.
    anime: HashMap<i64, String>,
    /// Те же записи дневника, но с номером манги: вход для «похожих».
    pub history: Vec<TitleSignal>,
}

impl Originals {
    /// По записям аниме; то, что не понравилось, не считается. У истории берётся самая известная манга.
    pub async fn load(db: &PgPool, anime: &[TitleSignal]) -> Result<Self, ApiError> {
        let mut best: HashMap<i64, &TitleSignal> = HashMap::new();
        for t in anime.iter().filter(|t| t.affinity != Affinity::Disliked) {
            if let Some(f) = t.franchise {
                let slot = best.entry(f).or_insert(t);
                if (t.signal, -t.title_id) > (slot.signal, -slot.title_id) {
                    *slot = t;
                }
            }
        }
        let rows: Vec<(i64, i64)> = sqlx::query_as(concat!(
            "select distinct on (k.franchise_id) k.franchise_id, t.id
             from catalog.franchise_keys k join catalog.titles t on t.series_key = k.key and t.media_type = 'manga'
             where k.provider = 'shikimori' and k.franchise_id = any($1) and ",
            visible_any!("t"),
            " order by k.franchise_id, t.members desc, t.id"
        ))
        .bind(best.keys().copied().collect::<Vec<_>>())
        .fetch_all(db)
        .await?;
        let mut out = Self::default();
        for (franchise, manga) in rows {
            let t = best[&franchise];
            out.anime.insert(franchise, t.name.clone());
            out.history.push(TitleSignal {
                title_id: manga,
                ..t.clone()
            });
        }
        // порядок строк базы не должен менять, на какое аниме сошлётся объяснение
        out.history.sort_by_key(|t| t.title_id);
        Ok(out)
    }

    /// Аниме дневника с той же историей.
    pub fn of(&self, story: Option<i64>) -> Option<&str> {
        self.anime.get(&story?).map(String::as_str)
    }
}
