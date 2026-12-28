//! Публичные страницы тайтлов (W22): данные каталога без входа — для гостей сайта и поисковиков.
//!
//! Чего боимся — нагрузки, поэтому:
//! * только база: никаких запросов к источникам (ни добора признака «побочная история», ни поиска у источника) — гость не может
//!   израсходовать наши лимиты у Shikimori и прочих;
//! * готовые ответы лежат в кеше в памяти процесса с жёстким потолком в байтах (`CACHE_BYTES`) и сроком жизни (`TTL`), а не в Redis:
//!   Redis у нас без `maxmemory`, в нём сессии, и перебор адресов не должен забивать его память. Ключи — только id тайтлов и франшиз
//!   из каталога (несуществующие не кешируются), значит, их число ограничено каталогом, а объём — потолком;
//! * одновременные запросы одного ключа считаются один раз (`try_get_with`), остальные ждут готовый ответ;
//! * лимит запросов по IP — в маршрутах (`routes::public`).

pub mod facts;
pub mod franchise;
pub mod genre_group;
pub mod page;
pub mod pages;
pub mod period;
pub mod popular;
pub mod schema;
pub mod search;
pub mod selection;
pub mod shelf;
pub mod shelf_page;
mod shelf_rows;
mod shelf_words;
pub mod sitemap;
pub mod sources;
pub mod week;

use std::{future::Future, sync::Arc, time::Duration};

use chrono::NaiveDate;
use moka::future::Cache;

use super::{card, similar};
use crate::{
    error::ApiError,
    services::{billing, diary::groups, providers::MediaType},
    state::AppState,
};

/// Публичные ответы строятся «ни для кого»: такого пользователя нет, поэтому нет ни записи дневника, ни личного выбора источника.
pub const VIEWER: i64 = 0;
/// Потолок кеша публичных ответов в памяти процесса.
const CACHE_BYTES: u64 = 32 * 1024 * 1024;
/// Сколько живёт готовый ответ: правки каталога видны гостям не позже чем через столько.
const TTL: Duration = Duration::from_secs(600);

/// Почему ответа нет: тайтла нет (скрыт, 18+, не существует) или сбой.
#[derive(Debug, Clone)]
enum Miss {
    NotFound,
    Failed(String),
}

impl From<ApiError> for Miss {
    fn from(e: ApiError) -> Self {
        match e {
            ApiError::NotFound(_) => Miss::NotFound,
            other => Miss::Failed(format!("{other:?}")),
        }
    }
}

/// Кеш готовых публичных ответов (JSON или HTML-фрагмент) с потолком по размеру.
#[derive(Clone)]
pub struct PublicCache(Cache<String, Arc<str>>);

impl Default for PublicCache {
    fn default() -> Self {
        Self(
            Cache::builder()
                .weigher(|k: &String, v: &Arc<str>| {
                    u32::try_from(k.len() + v.len()).unwrap_or(u32::MAX)
                })
                .max_capacity(CACHE_BYTES)
                .time_to_live(TTL)
                .build(),
        )
    }
}

impl PublicCache {
    async fn get_or<F>(&self, key: String, make: F) -> Result<Arc<str>, ApiError>
    where
        F: Future<Output = Result<String, Miss>>,
    {
        match self
            .0
            .try_get_with(key, async { make.await.map(Arc::from) })
            .await
        {
            Ok(v) => Ok(v),
            Err(e) => match e.as_ref() {
                Miss::NotFound => Err(ApiError::NotFound("title not found".into())),
                Miss::Failed(msg) => Err(ApiError::Internal(anyhow::anyhow!("{msg}"))),
            },
        }
    }
}

fn json<T: serde::Serialize>(v: &T) -> Result<String, Miss> {
    serde_json::to_string(v).map_err(|e| Miss::Failed(e.to_string()))
}

/// Показываем ли гостям мангу. Входит в ключи кеша: выключенная в админке манга пропадает сразу, а не через [`TTL`].
fn manga_on(state: &AppState) -> bool {
    state.providers.config().manga.get()
}

/// Раздел открыт; выключенной манги нет.
fn section(state: &AppState, media: MediaType) -> Result<(), ApiError> {
    (media.is_anime() || manga_on(state))
        .then_some(())
        .ok_or_else(|| ApiError::NotFound("no such section".into()))
}

/// Карточка для гостя. Манга выключена — её страниц нет.
async fn public_card(state: &AppState, id: i64) -> Result<card::TitleCard, ApiError> {
    let card = card::card(&state.db, state.providers.config(), VIEWER, id).await?;
    if card.title.manga.is_some() && !manga_on(state) {
        return Err(ApiError::NotFound("title not found".into()));
    }
    Ok(card)
}

/// Карточка тайтла без пользователя (JSON `TitleCard`).
pub async fn card_json(state: &AppState, id: i64) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(format!("card:{id}:{}", manga_on(state)), async {
            json(&public_card(state, id).await?)
        })
        .await
}

/// «С этим смотрят» без пользователя (JSON `SimilarTitles`).
pub async fn similar_json(state: &AppState, id: i64) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(format!("similar:{id}:{}", manga_on(state)), async {
            json(&similar::of_title(&state.db, state.providers.config(), VIEWER, id).await?)
        })
        .await
}

/// Состав франшизы без пользователя. «Только основная история» — по признаку из каталога; где признака нет, работает запасное правило по виду
/// (`approximate`), источник не спрашиваем.
pub async fn franchise_view(
    state: &AppState,
    id: i64,
    main_only: bool,
) -> Result<groups::FranchiseView, ApiError> {
    let mut view = groups::view(&state.db, state.providers.config(), VIEWER, id).await?;
    if main_only {
        view.load_side_flags(&state.db).await?;
        view.keep_main();
    }
    Ok(view)
}

/// Состав франшизы без пользователя (JSON `FranchiseView`).
pub async fn franchise_json(
    state: &AppState,
    id: i64,
    main_only: bool,
) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(format!("franchise:{id}:{main_only}"), async {
            json(&franchise_view(state, id, main_only).await?)
        })
        .await
}

/// Полки раздела (JSON `Shelves`). Выключенной манги нет.
pub async fn shelves_json(state: &AppState, media: MediaType) -> Result<Arc<str>, ApiError> {
    section(state, media)?;
    state
        .public_cache
        .get_or(format!("shelves:{}", media.as_str()), async {
            json(
                &shelf::shelves(&state.db, media, chrono::Utc::now())
                    .await
                    .map_err(ApiError::from)?,
            )
        })
        .await
}

/// То же для своих страниц: через тот же кеш.
async fn shelves(state: &AppState, media: MediaType) -> Result<shelf::Shelves, ApiError> {
    serde_json::from_str(&shelves_json(state, media).await?)
        .map_err(|e| ApiError::internal(anyhow::Error::from(e)))
}

/// Полка по адресу страницы (`anime/genre/fantasy`); незнакомого адреса — `NotFound`.
async fn shelf_of(
    state: &AppState,
    address: &str,
) -> Result<(shelf::Address, shelf::Shelves, shelf::CatalogShelf), ApiError> {
    let missing = || ApiError::NotFound("no such shelf".into());
    let address = shelf::Address::parse(address).ok_or_else(missing)?;
    let known = shelves(state, address.media).await?;
    let shelf = shelf::shelf(
        &state.db,
        state.providers.config(),
        &address,
        &known,
        chrono::Utc::now(),
    )
    .await?
    .ok_or_else(missing)?;
    Ok((address, known, shelf))
}

fn cache_key(state: &AppState, prefix: &str, address: &str) -> Result<String, ApiError> {
    let address =
        shelf::Address::parse(address).ok_or_else(|| ApiError::NotFound("no such shelf".into()))?;
    Ok(format!("{prefix}:{}:{}", address.key(), manga_on(state)))
}

/// Полка каталога (JSON `CatalogShelf`).
pub async fn shelf_json(state: &AppState, address: &str) -> Result<Arc<str>, ApiError> {
    let key = cache_key(state, "shelf", address)?;
    state
        .public_cache
        .get_or(key, async { json(&shelf_of(state, address).await?.2) })
        .await
}

/// Подборка каталога по жанрам и периоду (JSON `CatalogShelf`).
pub async fn selection_json(
    state: &AppState,
    media: MediaType,
    genres: &str,
    period: &str,
    offset: i64,
) -> Result<Arc<str>, ApiError> {
    let known = shelves(state, media).await?;
    let choice = selection::Choice::parse(media, genres, period, offset, &known)?;
    state
        .public_cache
        .get_or(format!("selection:{}", choice.key()), async {
            json(&selection::selection(&state.db, state.providers.config(), VIEWER, &choice).await?)
        })
        .await
}

/// Та же подборка для вошедшего: названия и оценки — из источника, который он выбрал, и статусы его дневника. Личный ответ в общий кеш не кладём.
pub async fn selection_of(
    state: &AppState,
    viewer: i64,
    media: MediaType,
    genres: &str,
    period: &str,
    offset: i64,
) -> Result<shelf::CatalogShelf, ApiError> {
    let known = shelves(state, media).await?;
    let choice = selection::Choice::parse(media, genres, period, offset, &known)?;
    selection::selection(&state.db, state.providers.config(), viewer, &choice).await
}

async fn public_week(
    state: &AppState,
    from: Option<NaiveDate>,
) -> Result<week::PublicWeek, ApiError> {
    let now = chrono::Utc::now();
    let from = week::asked(from, now)?;
    week::week(&state.db, state.providers.config(), from, now).await
}

/// Неделя открытого расписания (JSON `PublicWeek`); `from` — любой её день, без него текущая.
pub async fn week_json(state: &AppState, from: Option<NaiveDate>) -> Result<Arc<str>, ApiError> {
    let monday = week::asked(from, chrono::Utc::now())?;
    state
        .public_cache
        .get_or(format!("week:{monday}"), async {
            json(&public_week(state, Some(monday)).await?)
        })
        .await
}

/// HTML полки или расписания для оболочки сайта; нет такой — `None`.
pub async fn shelf_html(state: &AppState, address: &str) -> Result<Option<Arc<str>>, ApiError> {
    if address == week::ADDRESS {
        let page = async {
            Ok(week::render(
                &public_week(state, None).await?,
                origin(state),
            ))
        };
        return Ok(Some(
            state.public_cache.get_or("page:week".into(), page).await?,
        ));
    }
    let Ok(key) = cache_key(state, "page:shelf", address) else {
        return Ok(None);
    };
    let made = state
        .public_cache
        .get_or(key, async {
            let (address, known, shelf) = shelf_of(state, address).await?;
            Ok(shelf_page::render(&address, &shelf, &known, origin(state)))
        })
        .await;
    match made {
        Ok(v) => Ok(Some(v)),
        Err(ApiError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Основной адрес сайта (`SITE_PUBLIC_URL`); не задан — пустая строка, и страницы обходятся путями.
fn origin(state: &AppState) -> &str {
    state.config.web.site_url.as_deref().unwrap_or_default()
}

/// HTML-фрагмент гостевой главной для оболочки сайта (`page::home`).
pub async fn home_html(state: &AppState) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(format!("page:home:{}", manga_on(state)), async {
            let popular = popular::list(&state.db, state.providers.config()).await?;
            let anime = shelves(state, MediaType::Anime).await?;
            let manga = match manga_on(state) {
                true => Some(shelves(state, MediaType::Manga).await?),
                false => None,
            };
            Ok(page::home(
                origin(state),
                &popular.items,
                &anime,
                manga.as_ref(),
            ))
        })
        .await
}

/// HTML-фрагмент страницы тайтла для оболочки сайта (`page::render`); тайтла в этом разделе нет — `None` (манга по адресу `/anime/…` второй страницей не станет).
pub async fn page_html(
    state: &AppState,
    media: MediaType,
    id: i64,
) -> Result<Option<Arc<str>>, ApiError> {
    let made = state
        .public_cache
        .get_or(
            format!("page:{}:{id}:{}", media.as_str(), manga_on(state)),
            async {
                let card = public_card(state, id).await?;
                if page::media_of(&card) != media {
                    return Err(Miss::NotFound);
                }
                let franchise = match card.title.franchise_id {
                    Some(fid) => Some(franchise_view(state, fid, true).await?),
                    None => None,
                };
                let similar =
                    similar::of_title(&state.db, state.providers.config(), VIEWER, id).await?;
                Ok(page::render(
                    &card,
                    franchise.as_ref(),
                    &similar,
                    &shelves(state, media).await?,
                    origin(state),
                    chrono::Utc::now(),
                ))
            },
        )
        .await;
    match made {
        Ok(v) => Ok(Some(v)),
        Err(ApiError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Карта сайта. Адреса — основного домена, а пока он не задан (`SITE_PUBLIC_URL`) — того, по которому пришли (`requested`, `https://host`).
pub async fn sitemap_xml(state: &AppState, requested: &str) -> Result<Arc<str>, ApiError> {
    let origin = match origin(state) {
        "" => requested,
        main => main,
    };
    state
        .public_cache
        .get_or(format!("sitemap:{origin}:{}", manga_on(state)), async {
            let manga = manga_on(state);
            let mut shelves = vec![(
                MediaType::Anime,
                self::shelves(state, MediaType::Anime).await?,
            )];
            if manga {
                let known = self::shelves(state, MediaType::Manga).await?;
                shelves.push((MediaType::Manga, known));
            }
            let franchises = franchise::list(&state.db).await.map_err(ApiError::from)?;
            Ok(sitemap::render(&state.db, origin, &shelves, &franchises, manga).await?)
        })
        .await
}

/// Ключ IndexNow: поисковик сверяет его с присланным (`jobs::index_now`).
pub async fn index_now_key(db: &sqlx::PgPool) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("select key from catalog.index_now_key where id = 1")
        .fetch_one(db)
        .await
}

/// Популярные тайтлы каталога для гостевой главной (JSON `PopularTitles`).
pub async fn popular_json(state: &AppState) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or("popular".into(), async {
            json(&popular::list(&state.db, state.providers.config()).await?)
        })
        .await
}

/// Поиск по разделу каталога для гостя (JSON `FoundTitles`): кеш по нормализованной строке, как у остальных публичных ответов.
pub async fn search_json(
    state: &AppState,
    media: MediaType,
    norm: &str,
) -> Result<Arc<str>, ApiError> {
    section(state, media)?;
    state
        .public_cache
        .get_or(format!("search:{}:{norm}", media.as_str()), async {
            json(&search::search(&state.db, state.providers.config(), media, norm).await?)
        })
        .await
}

/// Включённые источники данных.
pub fn sources_json(state: &AppState) -> Result<Arc<str>, ApiError> {
    serde_json::to_string(&sources::sources(&state.config, state.providers.config()))
        .map(Into::into)
        .map_err(|e| ApiError::internal(anyhow::Error::from(e)))
}

/// Тарифы витрины для гостя (JSON `[PlanInfo]`): цены и значения фич из базы, как у `/v1/plans`.
pub async fn appearance_json(state: &AppState) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or("appearance".into(), async {
            json(&crate::services::site::get(&state.db).await?)
        })
        .await
}

pub async fn plans_json(state: &AppState) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or("plans".into(), async {
            json(
                &billing::list_plans(
                    &state.db,
                    &crate::services::diary::hidden_features(state.providers.config(), true),
                )
                .await?,
            )
        })
        .await
}
