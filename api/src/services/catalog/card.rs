//! Карточка тайтла для пользователя: данные каталога, запись дневника, ссылки на источники, наша разметка тегов и расписание выходов.

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    adaptation::{self, AnimeSource},
    brief::MangaBrief,
    chapters::{self, LatestChapter},
    language, other_names, personal,
    season::{Season, TitleSeason},
    upcoming,
};
use crate::{
    error::ApiError,
    services::{
        diary::{
            EntryData, Status,
            manga_invite::{self, MangaInvite},
        },
        dubs, mascot_picks,
        opinions::{self, MascotOpinion},
        providers::{MediaType, ProvidersConfig},
        recommend::tag_filters::TagBadge,
    },
};

#[derive(Debug, Serialize, ToSchema)]
pub struct TitleDetails {
    pub id: i64,
    pub name: String,
    pub name_orig: String,
    /// Как ещё называют тайтл: другие переводы, английское и японское названия. Поля нет — других не знаем.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_names: Vec<String>,
    /// Часть адреса страницы тайтла после id (`/anime/{id}-{slug}`); пустая — адрес только из id.
    pub slug: String,
    pub kind: Option<String>,
    pub year: Option<i32>,
    pub release_status: String,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    /// Длительность серии, минут.
    pub duration_min: Option<i32>,
    pub score: Option<f64>,
    pub poster_url: Option<String>,
    pub description: Option<String>,
    /// Чей текст описания («MAL Rewrite»), если источник его назвал: показываем подписью.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description_credit: Option<String>,
    /// Возрастной рейтинг Shikimori (`g`, `pg`, `pg_13`, `r`, `r_plus`; `rx` сюда не попадает).
    pub age_rating: Option<String>,
    pub aired_on: Option<NaiveDate>,
    /// Сезон премьеры; у манги и без точной даты поля нет.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<TitleSeason>,
    /// Когда выйдет следующая серия (только у идущих).
    pub next_episode_at: Option<DateTime<Utc>>,
    /// Расписание выходов вперёд: ближайшая серия точная (дата Shikimori), следующие — прогноз по неделе (`estimated`). Пусто, если даты нет.
    pub upcoming: Vec<upcoming::UpcomingEpisode>,
    pub genres: Vec<String>,
    /// Ссылки на страницы тайтла у источников в порядке предпочтения (`CATALOG_LINK_PRIORITY`, исключения `CATALOG_LINK_EXCLUDE`).
    pub links: Vec<TitleLink>,
    /// Предпочтительная ссылка для сообщений пользователю; `null`, если ссылок нет или все источники исключены.
    pub url: Option<String>,
    /// Допущенные источники, давшие данные тайтла (в порядке приоритета).
    pub sources: Vec<personal::TitleSource>,
    /// Франшиза каталога, в которой не меньше двух видимых тайтлов (иначе `null`): по ней открывается экран франшизы.
    pub franchise_id: Option<i64>,
    /// Источник данных, выбранный для этого тайтла: его собственный выбор, иначе общий из настроек; `null` — общий приоритет каталога
    /// (заполняется при выдаче карточки пользователю).
    pub chosen_source: Option<String>,
    /// Главы и тома; поля нет — это аниме.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manga: Option<MangaBrief>,
    /// Манга: последняя официальная глава на английском (MangaUpdates). Поля нет — таких релизов не знаем.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_chapter: Option<LatestChapter>,
    /// Аниме: манга, манхва и ранобэ, по которым оно снято, и до какой главы дошло. Поля нет — не знаем или раздел «Манга» выключен.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub adapted_from: Vec<AnimeSource>,
}

/// Ссылка на тайтл у источника.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TitleLink {
    pub provider: String,
    pub url: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TitleCard {
    pub title: TitleDetails,
    /// Запись дневника пользователя по этому тайтлу; `null`, если тайтла в дневнике нет.
    pub entry: Option<EntryData>,
    /// Маскот зовёт читать дальше: последняя серия недавно досмотрена, а манга рассказывает больше. Поля нет — звать не к чему или уже отказались.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invite: Option<MangaInvite>,
    /// Есть ли смысл предлагать подписку на выход русской озвучки: функция включена, источник расписания допущен и он знает этот тайтл.
    pub dub_subscription_available: bool,
    /// Пользователь уже подписан на озвучку этого тайтла.
    pub dub_subscribed: bool,
    /// Наша разметка тегов (R10): флаги и уровни 0–3 в порядке словаря; пусто — тайтл не размечен (клиент тогда не показывает блок).
    pub tags: Vec<TagBadge>,
    pub levels: Vec<TagBadge>,
    /// «Мнение маскота» на языке читателя; поля нет, пока текст не одобрен.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opinion: Option<MascotOpinion>,
}

#[derive(FromRow)]
struct CardRow {
    id: i64,
    name: String,
    name_orig: String,
    kind: Option<String>,
    year: Option<i32>,
    release_status: String,
    episodes_total: Option<i32>,
    episodes_aired: i32,
    media_type: String,
    chapters_total: Option<i32>,
    volumes_total: Option<i32>,
    duration_min: Option<i32>,
    score: Option<f64>,
    poster_url: Option<String>,
    description: Option<String>,
    age_rating: Option<String>,
    aired_on: Option<NaiveDate>,
    next_episode_at: Option<DateTime<Utc>>,
    genres: Vec<String>,
    e_status: Option<Status>,
    e_progress: Option<i32>,
    e_volumes: Option<i32>,
    e_known: Option<i32>,
    e_rating: Option<i16>,
    e_note: Option<String>,
    e_started_at: Option<DateTime<Utc>>,
    e_finished_at: Option<DateTime<Utc>>,
    e_updated_at: Option<DateTime<Utc>>,
}

/// Карточка тайтла (аниме или манги) и запись пользователя одним запросом. Невидимый тайтл — `404`.
pub async fn card(
    db: &PgPool,
    providers: &ProvidersConfig,
    user_id: i64,
    title_id: i64,
) -> Result<TitleCard, ApiError> {
    let r = sqlx::query_as::<_, CardRow>(concat!(
        "select t.id, coalesce(t.name_ru, t.name_orig) as name, t.name_orig, t.kind,
                extract(year from t.aired_on)::int as year, t.release_status, t.episodes_total, t.episodes_aired,
                t.duration_min, t.score::float8 as score, t.poster_url, t.description, t.age_rating, t.aired_on,
                t.next_episode_at, t.media_type, t.chapters_total, t.volumes_total,
                coalesce((select array_agg(g.name_ru order by g.name_ru)
                          from catalog.title_genres tg join catalog.genres g on g.id = tg.genre_id
                          where tg.title_id = t.id and not g.is_adult), '{}') as genres,
                e.status as e_status, e.progress as e_progress, e.progress_volumes as e_volumes, least(e.known_chapters, e.progress) as e_known, e.rating as e_rating, e.note as e_note,
                e.started_at as e_started_at, e.finished_at as e_finished_at, e.updated_at as e_updated_at
         from catalog.titles t
         left join diary.entries e on e.user_id = $2 and e.title_id = t.id
         where t.id = $1 and ",
        visible_any!("t")
    ))
    .bind(title_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("title not found".into()))?;
    let manga = (MediaType::from_column(&r.media_type) == MediaType::Manga).then_some(MangaBrief {
        chapters_total: r.chapters_total,
        volumes_total: r.volumes_total,
    });
    let entry = match (r.e_status, r.e_progress, r.e_updated_at) {
        (Some(status), Some(progress), Some(updated_at)) => Some(EntryData {
            status,
            progress,
            progress_volumes: r.e_volumes.filter(|_| manga.is_some()),
            rating: r.e_rating,
            note: r.e_note,
            started_at: r.e_started_at,
            finished_at: r.e_finished_at,
            updated_at,
            known_chapters: r.e_known.filter(|n| *n > 0),
            advised_by: mascot_picks::advisers(&mut *db.acquire().await?, user_id, &[title_id])
                .await?
                .remove(&title_id),
        }),
        _ => None,
    };
    let ru_dubs = dubs::wanted(db, user_id).await?;
    let mut links: Vec<TitleLink> = sqlx::query_as::<_, (String, String)>(
        "select provider, url from catalog.title_external_ids where title_id = $1 and url is not null",
    )
    .bind(title_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .filter(|(p, _)| {
        !providers.link_exclude.contains(p)
            && (ru_dubs || !dubs::RU_SOURCES.contains(&p.as_str()))
    })
    .map(|(provider, url)| TitleLink { provider, url })
    .collect();
    links.sort_by_key(|l| {
        providers
            .link_priority
            .iter()
            .position(|p| *p == l.provider)
            .unwrap_or(usize::MAX)
    });
    let url = links.first().map(|l| l.url.clone());
    let (dub_subscription_available, dub_subscribed) =
        if crate::services::diary::dub::is_enabled(providers) && ru_dubs {
            let available = crate::services::diary::dub::title_has_dub(db, r.id).await?;
            let subscribed =
                available && crate::services::diary::dub::is_subscribed(db, user_id, r.id).await?;
            (available, subscribed)
        } else {
            (false, false)
        };
    let r_id = r.id;
    let latest_chapter = match &manga {
        Some(_) => chapters::latest(db, r.id).await?,
        None => None,
    };
    let adapted_from = match &manga {
        Some(_) => Vec::new(),
        None => adaptation::sources(db, providers, user_id, r.id).await?,
    };
    let invite = match &entry {
        Some(e) => manga_invite::offer(db, user_id, r.id, e, &adapted_from).await?,
        None => None,
    };
    let mut card = TitleCard {
        title: TitleDetails {
            id: r.id,
            name: r.name,
            slug: super::slug::slug(&r.name_orig),
            name_orig: r.name_orig,
            other_names: Vec::new(),
            kind: r.kind,
            year: r.year,
            release_status: r.release_status,
            episodes_total: r.episodes_total,
            episodes_aired: r.episodes_aired,
            duration_min: r.duration_min,
            score: r.score,
            poster_url: r.poster_url,
            description: r.description,
            description_credit: None,
            age_rating: r.age_rating,
            season: r
                .aired_on
                .filter(|_| manga.is_none())
                .and_then(Season::of)
                .map(Into::into),
            aired_on: r.aired_on,
            next_episode_at: r.next_episode_at,
            upcoming: Vec::new(),
            genres: r.genres,
            links,
            url,
            sources: Vec::new(),
            franchise_id: None,
            chosen_source: None,
            manga,
            latest_chapter,
            adapted_from,
        },
        entry,
        invite,
        dub_subscription_available,
        dub_subscribed,
        tags: Vec::new(),
        levels: Vec::new(),
        opinion: opinions::shown(db, &language::of_user(db, user_id).await?, r_id).await?,
    };
    let marked = crate::services::recommend::tag_filters::of_title(db, r_id).await?;
    (card.tags, card.levels) = (marked.tags, marked.levels);
    personal::decorate_card(db, providers, user_id, &mut card.title).await?;
    let t = &card.title;
    let lang = language::of_user(db, user_id).await?;
    let other = other_names::of_title(db, &lang, t.id, &[&t.name, &t.name_orig]).await?;
    card.title.other_names = other;
    let t = &card.title;
    card.title.upcoming = upcoming::upcoming(
        &t.release_status,
        t.episodes_aired,
        t.episodes_total,
        t.next_episode_at,
    );
    Ok(card)
}
