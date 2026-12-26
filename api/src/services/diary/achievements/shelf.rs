//! Полка достижений для профиля: только полученное, самое редкое сверху. Кому и что видно, решает профиль (`friends::profile`).
//! Секретную награду друг видит по названию и картинке, а её условие — только если эта награда есть и у самого зрителя.
use super::{AchievementMetric, AchievementQuery, AchievementRarity, collection};
use crate::error::ApiError;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use std::collections::HashSet;
use utoipa::ToSchema;

/// Сколько наград показывает полка профиля.
pub const SHELF_LIMIT: usize = 12;

#[derive(Debug, Serialize, ToSchema)]
pub struct ShelfItem {
    pub code: String,
    pub secret: bool,
    /// Чья это награда: её реплика звучит голосом этого маскота. `null` — голосом маскота дня.
    pub mascot: Option<anime_mascots::Mascot>,
    /// Название награды из правила; у обычных `null`: клиент подписывает их по `code`.
    pub title: Option<String>,
    /// Условие награды из правила: у секретной видно владельцу, а у другого человека только если награда есть и у него самого.
    pub condition: Option<String>,
    /// Метрика обычной награды (для подписи условия на клиенте); у секретных `null`.
    pub metric: Option<AchievementMetric>,
    pub goal: i64,
    pub rarity: AchievementRarity,
    /// SVG в base64 без префикса (у награды с загруженной иконкой только рамка).
    pub artwork: &'static str,
    /// Картинка награды с загруженной иконкой: допишите `&size=` (128, 256, 512 или 1024).
    pub artwork_url: Option<String>,
    /// Реплики маскота: только на своей полке.
    pub replies: Option<super::custom::Replies>,
    pub unlocked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Shelf {
    /// Сколько наград получено.
    pub unlocked: i64,
    /// Сколько наград есть всего за всё время (закрытые секреты входят в счёт, но не раскрываются).
    pub total: i64,
    /// До [`SHELF_LIMIT`] полученных: сначала редкие, при равной редкости свежие.
    pub items: Vec<ShelfItem>,
    /// Маскот дня: его голосом звучат реплики наград.
    pub mascot: anime_mascots::Mascot,
}

/// Полка `owner` глазами `viewer` (`None` — владелец смотрит свою).
pub async fn shelf(db: &PgPool, owner: i64, viewer: Option<i64>) -> Result<Shelf, ApiError> {
    let all = collection(db, owner, AchievementQuery { year: None }, false).await?;
    let total = all.items.len() as i64;
    let mine: HashSet<String> = match viewer {
        Some(v) => collection(db, v, AchievementQuery { year: None }, false)
            .await?
            .items
            .into_iter()
            .filter(|a| a.unlocked)
            .filter_map(|a| a.reveal.map(|_| a.code))
            .collect(),
        None => HashSet::new(),
    };
    let mut got: Vec<_> = all.items.into_iter().filter(|a| a.unlocked).collect();
    let unlocked = got.len() as i64;
    got.sort_by_key(|a| {
        (
            std::cmp::Reverse(a.rarity.rank()),
            std::cmp::Reverse(a.unlocked_at),
        )
    });
    let items = got
        .into_iter()
        .take(SHELF_LIMIT)
        .map(|a| {
            let (title, condition, replies) = match a.reveal {
                Some(d) => (
                    Some(d.title),
                    (!a.secret || viewer.is_none() || mine.contains(&a.code))
                        .then_some(d.condition),
                    d.replies.filter(|_| viewer.is_none()),
                ),
                None => (None, None, None),
            };
            ShelfItem {
                secret: a.secret,
                mascot: a.mascot,
                metric: if a.secret { None } else { Some(a.metric) },
                code: a.code,
                title,
                condition,
                goal: a.goal,
                rarity: a.rarity,
                artwork: a.artwork,
                artwork_url: a.artwork_url,
                replies,
                unlocked_at: a.unlocked_at,
            }
        })
        .collect();
    Ok(Shelf {
        unlocked,
        total,
        items,
        mascot: anime_mascots::Mascot::today(chrono::Utc::now()),
    })
}
