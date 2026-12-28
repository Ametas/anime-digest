//! Профиль человека (`docs/profile-design.md`): имя, итоги дневника, что смотрит сейчас, любимое, жанры, лента и число общих друзей. Свой профиль виден целиком; чужой
//! (друга) ровно настолько, насколько он разрешил (`friends::access::Level`): итоги и «смотрит сейчас» с уровня `list`, оценки и любимое с `ratings`, лента с `history`.
//! Закрытое не обозначается `null` или нулём: блока в ответе просто нет. Никнейма, Telegram-данных и тарифа друга нет (правило друзей).

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    access::{self, Level},
    profile_settings::{self, ProfileSettings},
    view::{self, FriendEvent},
};
use crate::{
    error::ApiError,
    services::{
        catalog::{
            brief::{TitleBrief, TitleBriefRow},
            language,
        },
        diary::achievements::shelf::{Shelf, shelf},
        entitlements,
        providers::MediaType,
    },
};

const WATCHING: i64 = 6;
const FAVORITES: i64 = 5;
const GENRES: i64 = 5;
const ACTIVITY: i64 = 6;

#[derive(Debug, Serialize, ToSchema)]
pub struct ProfileStats {
    /// Тайтлов в дневнике (видимых).
    pub titles: i64,
    pub completed: i64,
    pub watching: i64,
    /// Отмеченных серий всего; у манги — глав.
    pub episodes: i64,
    /// Оценённых тайтлов и средняя оценка (только с уровня `ratings`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rated: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub average_rating: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProfileWatching {
    pub title: TitleBrief,
    pub progress: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProfileFavorite {
    pub title: TitleBrief,
    pub rating: i16,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProfileGenre {
    pub name: String,
    /// Доля от самого частого жанра, 1…100.
    pub percent: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PersonProfile {
    /// Свой профиль (виден целиком).
    pub is_self: bool,
    /// Что человек разрешил вам смотреть: `none`, `list`, `ratings`, `history` (у своего — `history`).
    pub access: Level,
    /// Имя у друзей: его alias, иначе имя из Telegram, иначе «Без имени».
    pub name: String,
    /// С какого времени человек на сайте.
    pub member_since: DateTime<Utc>,
    /// Платный тариф: только у своего профиля.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pro: Option<bool>,
    /// Общих друзей с вами: только у чужого профиля.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mutual_friends: Option<i64>,
    /// Итоги дневника (с уровня `list`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<ProfileStats>,
    pub watching: Vec<ProfileWatching>,
    pub favorites: Vec<ProfileFavorite>,
    pub genres: Vec<ProfileGenre>,
    pub activity: Vec<FriendEvent>,
    /// Полка достижений: у себя целиком, у друга с уровня `list` и если владелец её не скрыл.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub achievements: Option<Shelf>,
}

#[derive(FromRow)]
struct Head {
    name: String,
    member_since: DateTime<Utc>,
}

#[derive(FromRow)]
struct Totals {
    titles: i64,
    completed: i64,
    watching: i64,
    episodes: i64,
    rated: i64,
    average: Option<f64>,
}

#[derive(FromRow)]
struct WatchingRow {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    progress: i32,
}

#[derive(FromRow)]
struct FavoriteRow {
    #[sqlx(flatten)]
    title: TitleBriefRow,
    rating: i16,
}

async fn head(db: &PgPool, user: i64) -> Result<Head, ApiError> {
    sqlx::query_as(concat!(
        "select ",
        person_name!("s.alias", "u.display_name"),
        " as name, u.created_at as member_since
         from hub.users u left join friends.settings s on s.user_id = u.id
         where u.id = $1 and u.status = 'active'"
    ))
    .bind(user)
    .fetch_optional(db)
    .await?
    .ok_or_else(super::friend_not_found)
}

async fn totals(db: &PgPool, user: i64, media: MediaType) -> Result<Totals, ApiError> {
    Ok(sqlx::query_as(concat!(
        "select count(*) as titles,
                count(*) filter (where e.status = 'completed') as completed,
                count(*) filter (where e.status = 'watching') as watching,
                coalesce(sum(",
        read_progress!("e"),
        "), 0)::bigint as episodes,
                count(e.rating) as rated,
                avg(e.rating)::float8 as average
         from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and ",
        visible_media!("t", "$2")
    ))
    .bind(user)
    .bind(media.as_str())
    .fetch_one(db)
    .await?)
}

async fn watching(
    db: &PgPool,
    user: i64,
    media: MediaType,
) -> Result<Vec<ProfileWatching>, ApiError> {
    let rows: Vec<WatchingRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", e.progress from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.status = 'watching' and ",
        visible_media!("t", "$3"),
        " order by e.updated_at desc, e.title_id desc limit $2"
    ))
    .bind(user)
    .bind(WATCHING)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| ProfileWatching {
            title: r.title.into(),
            progress: r.progress,
        })
        .collect())
}

async fn favorites(
    db: &PgPool,
    user: i64,
    media: MediaType,
) -> Result<Vec<ProfileFavorite>, ApiError> {
    let rows: Vec<FavoriteRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        ", e.rating as rating from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.rating is not null and ",
        visible_media!("t", "$3"),
        " order by e.rating desc, e.updated_at desc, e.title_id desc limit $2"
    ))
    .bind(user)
    .bind(FAVORITES)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| ProfileFavorite {
            title: r.title.into(),
            rating: r.rating,
        })
        .collect())
}

/// Любимые жанры по тайтлам в процессе и просмотренным; доля считается от самого частого, не от суммы.
async fn genres(
    db: &PgPool,
    viewer: i64,
    user: i64,
    media: MediaType,
) -> Result<Vec<ProfileGenre>, ApiError> {
    let mut rows: Vec<(String, i64)> = sqlx::query_as(concat!(
        "select g.name_ru, count(*) as n
         from diary.entries e join catalog.titles t on t.id = e.title_id
         join catalog.title_genres tg on tg.title_id = t.id
         join catalog.genres g on g.id = tg.genre_id and not g.is_adult
         where e.user_id = $1 and e.status in ('completed', 'watching') and ",
        visible_media!("t", "$3"),
        " group by g.id, g.name_ru order by n desc, g.name_ru limit $2"
    ))
    .bind(user)
    .bind(GENRES)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let lang = language::of_user(db, viewer).await?;
    language::genres(db, &lang, rows.iter_mut().map(|r| &mut r.0).collect()).await?;
    let top = rows.first().map_or(1, |r| r.1).max(1);
    Ok(rows
        .into_iter()
        .map(|(name, n)| ProfileGenre {
            name,
            percent: (n * 100 / top).clamp(1, 100),
        })
        .collect())
}

/// Сколько друзей спрашивающего дружит и с `other` (блокировки учитываются: заблокированные друг для друга не считаются).
async fn mutual(db: &PgPool, viewer: i64, other: i64) -> Result<i64, ApiError> {
    Ok(sqlx::query_scalar(
        "select count(*) from friends.links a join friends.links b
           on (case when a.user_a = $1 then a.user_b else a.user_a end) = (case when b.user_a = $2 then b.user_b else b.user_a end)
         where (a.user_a = $1 or a.user_b = $1) and (b.user_a = $2 or b.user_b = $2)
           and not exists (select 1 from friends.blocks k
                           where (k.blocker_id = $1 and k.blocked_id = (case when a.user_a = $1 then a.user_b else a.user_a end))
                              or (k.blocked_id = $1 and k.blocker_id = (case when a.user_a = $1 then a.user_b else a.user_a end)))",
    )
    .bind(viewer)
    .bind(other)
    .fetch_one(db)
    .await?)
}

/// Блоки по уровню доступа и выключателям владельца: закрытый блок остаётся пустым.
async fn fill_blocks(
    db: &PgPool,
    owner: i64,
    viewer: Option<i64>,
    level: Level,
    prefs: ProfileSettings,
    media: MediaType,
    p: &mut PersonProfile,
) -> Result<(), ApiError> {
    if level >= Level::List {
        if prefs.show_stats {
            let t = totals(db, owner, media).await?;
            let ratings = level >= Level::Ratings;
            p.stats = Some(ProfileStats {
                titles: t.titles,
                completed: t.completed,
                watching: t.watching,
                episodes: t.episodes,
                rated: ratings.then_some(t.rated),
                average_rating: if ratings {
                    t.average.map(|a| (a * 10.0).round() / 10.0)
                } else {
                    None
                },
            });
        }
        if prefs.show_watching {
            p.watching = watching(db, owner, media).await?;
        }
        if prefs.show_genres {
            p.genres = genres(db, viewer.unwrap_or(owner), owner, media).await?;
        }
        if prefs.show_achievements {
            p.achievements = Some(shelf(db, owner, viewer).await?);
        }
    }
    if level >= Level::Ratings && prefs.show_favorites {
        p.favorites = favorites(db, owner, media).await?;
    }
    if level >= Level::History && prefs.show_activity {
        p.activity = view::events_page(db, owner, media, None, ACTIVITY).await?.0;
    }
    let titles = (p.watching.iter_mut().map(|w| &mut w.title))
        .chain(p.favorites.iter_mut().map(|f| &mut f.title))
        .chain(p.activity.iter_mut().map(|a| &mut a.title));
    language::briefs_for(db, viewer.unwrap_or(owner), titles.collect()).await?;
    Ok(())
}

/// Профиль `owner` для зрителя с уровнем `level` (свой — `History`).
async fn build(
    db: &PgPool,
    owner: i64,
    level: Level,
    viewer: Option<i64>,
    media: MediaType,
) -> Result<PersonProfile, ApiError> {
    let h = head(db, owner).await?;
    // выключатели владельца действуют на чужой взгляд; сам он видит всё
    let prefs = if viewer.is_some() {
        profile_settings::get(db, owner).await?
    } else {
        ProfileSettings::default()
    };
    let mut p = PersonProfile {
        is_self: viewer.is_none(),
        access: level,
        name: h.name,
        member_since: h.member_since,
        pro: None,
        mutual_friends: None,
        stats: None,
        watching: Vec::new(),
        favorites: Vec::new(),
        genres: Vec::new(),
        activity: Vec::new(),
        achievements: None,
    };
    if let Some(viewer) = viewer {
        if prefs.show_mutual {
            p.mutual_friends = Some(mutual(db, viewer, owner).await?);
        }
    } else {
        p.pro = Some(entitlements::plan_state(db, owner).await?.code != "free");
    }
    fill_blocks(db, owner, viewer, level, prefs, media, &mut p).await?;
    Ok(p)
}

/// Свой профиль; раздел (`media`) выбирает, о чём блоки дневника, достижения общие.
pub async fn mine(db: &PgPool, user: i64, media: MediaType) -> Result<PersonProfile, ApiError> {
    build(db, user, Level::History, None, media).await
}

/// Профиль друга по связи: права определяет только `access::resolve`.
pub async fn of_friend(
    db: &PgPool,
    viewer: i64,
    link_id: i64,
    media: MediaType,
) -> Result<PersonProfile, ApiError> {
    let r = access::resolve(db, viewer, link_id).await?;
    build(db, r.other, r.level, Some(viewer), media).await
}
