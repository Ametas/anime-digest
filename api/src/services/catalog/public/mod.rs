//! Публичные страницы тайтлов (W22): данные каталога без входа — для гостей сайта и поисковиков.
//!
//! Ответы строятся «ни для кого» (`Lang::guest`): такого пользователя нет, поэтому нет ни записи дневника, ни личного выбора источника.
//!
//! Чего боимся — нагрузки, поэтому:
//! * только база: никаких запросов к источникам (ни добора признака «побочная история», ни поиска у источника) — гость не может
//!   израсходовать наши лимиты у Shikimori и прочих;
//! * готовые ответы лежат в кеше в памяти процесса с жёстким потолком в байтах (`CACHE_BYTES`) и сроком жизни (`TTL`), а не в Redis:
//!   Redis у нас без `maxmemory`, в нём сессии, и перебор адресов не должен забивать его память. Ключи — только id тайтлов и франшиз
//!   из каталога (несуществующие не кешируются), значит, их число ограничено каталогом, а объём — потолком;
//! * одновременные запросы одного ключа считаются один раз (`try_get_with`), остальные ждут готовый ответ;
//! * лимит запросов по IP — в маршрутах (`routes::public`).

pub mod answers;
mod cache;
pub mod character;
mod english;
pub mod facts;
pub mod franchise;
pub mod genre_group;
mod home;
pub mod like;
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
pub mod site;
pub mod sitemap;
pub mod sources;
pub mod week;

use std::sync::Arc;

use chrono::NaiveDate;

pub use self::cache::PublicCache;
use self::{cache::Miss, site::Site};
use super::{card, characters, language::Lang, similar};
use crate::{
    error::ApiError,
    services::{billing, diary::groups, providers::MediaType},
    state::AppState,
};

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
async fn public_card(state: &AppState, id: i64, lang: Lang) -> Result<card::TitleCard, ApiError> {
    let card = card::card(&state.db, state.providers.config(), lang.guest(), id).await?;
    if card.title.manga.is_some() && !manga_on(state) {
        return Err(ApiError::NotFound("title not found".into()));
    }
    Ok(card)
}

/// Карточка тайтла без пользователя (JSON `TitleCard`).
pub async fn card_json(state: &AppState, id: i64, lang: Lang) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(key(lang, format!("card:{id}:{}", manga_on(state))), async {
            json(&public_card(state, id, lang).await?)
        })
        .await
}

/// «С этим смотрят» без пользователя (JSON `SimilarTitles`).
pub async fn similar_json(state: &AppState, id: i64, lang: Lang) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(
            key(lang, format!("similar:{id}:{}", manga_on(state))),
            async {
                json(
                    &similar::of_title(&state.db, state.providers.config(), lang.guest(), id)
                        .await?,
                )
            },
        )
        .await
}

/// Главные герои тайтла (JSON `TitleCharacters`).
pub async fn characters_json(state: &AppState, id: i64, lang: Lang) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(key(lang, format!("characters:{id}")), async {
            json(&characters::of_title(&state.db, state.providers.config(), id, lang).await?)
        })
        .await
}

/// Персонаж целиком (JSON `CharacterCard`).
pub async fn character_json(state: &AppState, id: i64, lang: Lang) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(key(lang, format!("character:{id}")), async {
            json(&characters::card(&state.db, state.providers.config(), id, lang).await?)
        })
        .await
}

/// Состав франшизы без пользователя. «Только основная история» — по признаку из каталога; где признака нет, работает запасное правило по виду
/// (`approximate`), источник не спрашиваем.
pub async fn franchise_view(
    state: &AppState,
    id: i64,
    main_only: bool,
    lang: Lang,
) -> Result<groups::FranchiseView, ApiError> {
    let mut view = groups::view(&state.db, state.providers.config(), lang.guest(), id).await?;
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
    lang: Lang,
) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(key(lang, format!("franchise:{id}:{main_only}")), async {
            json(&franchise_view(state, id, main_only, lang).await?)
        })
        .await
}

/// Полки раздела (JSON `Shelves`). Выключенной манги нет.
pub async fn shelves_json(
    state: &AppState,
    media: MediaType,
    lang: Lang,
) -> Result<Arc<str>, ApiError> {
    section(state, media)?;
    state
        .public_cache
        .get_or(key(lang, format!("shelves:{}", media.as_str())), async {
            json(
                &shelf::shelves(&state.db, media, chrono::Utc::now(), lang)
                    .await
                    .map_err(ApiError::from)?,
            )
        })
        .await
}

/// То же для своих страниц: через тот же кеш.
async fn shelves(
    state: &AppState,
    media: MediaType,
    lang: Lang,
) -> Result<shelf::Shelves, ApiError> {
    serde_json::from_str(&shelves_json(state, media, lang).await?)
        .map_err(|e| ApiError::internal(anyhow::Error::from(e)))
}

/// Полка по адресу страницы (`anime/genre/fantasy`); незнакомого адреса — `NotFound`.
async fn shelf_of(
    state: &AppState,
    address: &str,
    lang: Lang,
) -> Result<(shelf::Address, shelf::Shelves, shelf::CatalogShelf), ApiError> {
    let missing = || ApiError::NotFound("no such shelf".into());
    let address = shelf::Address::parse(address).ok_or_else(missing)?;
    let known = shelves(state, address.media, lang).await?;
    let shelf = shelf::shelf(
        &state.db,
        state.providers.config(),
        &address,
        &known,
        site(state, lang),
        chrono::Utc::now(),
    )
    .await?
    .ok_or_else(missing)?;
    Ok((address, known, shelf))
}

/// Ключ ответа: у каждого языка свой.
fn key(lang: Lang, rest: impl std::fmt::Display) -> String {
    format!("{}:{rest}", lang.as_str())
}

fn cache_key(
    state: &AppState,
    prefix: &str,
    address: &str,
    lang: Lang,
) -> Result<String, ApiError> {
    let address =
        shelf::Address::parse(address).ok_or_else(|| ApiError::NotFound("no such shelf".into()))?;
    Ok(key(
        lang,
        format!("{prefix}:{}:{}", address.key(), manga_on(state)),
    ))
}

/// Полка каталога (JSON `CatalogShelf`).
pub async fn shelf_json(state: &AppState, address: &str, lang: Lang) -> Result<Arc<str>, ApiError> {
    let key = cache_key(state, "shelf", address, lang)?;
    state
        .public_cache
        .get_or(key, async {
            json(&shelf_of(state, address, lang).await?.2)
        })
        .await
}

/// Подборка каталога по жанрам и периоду (JSON `CatalogShelf`).
pub async fn selection_json(
    state: &AppState,
    media: MediaType,
    genres: &str,
    period: &str,
    offset: i64,
    lang: Lang,
) -> Result<Arc<str>, ApiError> {
    let known = shelves(state, media, lang).await?;
    let choice = selection::Choice::parse(media, genres, period, offset, &known)?;
    state
        .public_cache
        .get_or(key(lang, format!("selection:{}", choice.key())), async {
            json(
                &selection::selection(&state.db, state.providers.config(), lang.guest(), &choice)
                    .await?,
            )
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
    let known = shelves(state, media, Lang::Ru).await?;
    let choice = selection::Choice::parse(media, genres, period, offset, &known)?;
    selection::selection(&state.db, state.providers.config(), viewer, &choice).await
}

async fn public_week(
    state: &AppState,
    from: Option<NaiveDate>,
    lang: Lang,
) -> Result<week::PublicWeek, ApiError> {
    let now = chrono::Utc::now();
    let from = week::asked(from, now, lang)?;
    week::week(&state.db, state.providers.config(), from, now, lang).await
}

/// Неделя открытого расписания (JSON `PublicWeek`); `from` — любой её день, без него текущая.
pub async fn week_json(
    state: &AppState,
    from: Option<NaiveDate>,
    lang: Lang,
) -> Result<Arc<str>, ApiError> {
    let monday = week::asked(from, chrono::Utc::now(), lang)?;
    state
        .public_cache
        .get_or(key(lang, format!("week:{monday}")), async {
            json(&public_week(state, Some(monday), lang).await?)
        })
        .await
}

/// HTML полки или расписания для оболочки сайта; нет такой — `None`.
pub async fn shelf_html(
    state: &AppState,
    address: &str,
    lang: Lang,
) -> Result<Option<Arc<str>>, ApiError> {
    if address == week::ADDRESS {
        let page = async {
            Ok(week::render(
                &public_week(state, None, lang).await?,
                site(state, lang),
            ))
        };
        return Ok(Some(
            state
                .public_cache
                .get_or(key(lang, "page:week"), page)
                .await?,
        ));
    }
    let Ok(key) = cache_key(state, "page:shelf", address, lang) else {
        return Ok(None);
    };
    let made = state
        .public_cache
        .get_or(key, async {
            let (address, known, shelf) = shelf_of(state, address, lang).await?;
            Ok(shelf_page::render(
                site(state, lang),
                &address,
                &shelf,
                &known,
            ))
        })
        .await;
    found(made)
}

/// Основной адрес сайта (`SITE_PUBLIC_URL`); не задан — пустая строка, и страницы обходятся путями.
fn origin(state: &AppState) -> &str {
    state.config.web.site_url.as_deref().unwrap_or_default()
}

fn site(state: &AppState, lang: Lang) -> Site<'_> {
    Site {
        origin: origin(state),
        lang,
    }
}

/// HTML-фрагмент гостевой главной для оболочки сайта (`home::render`).
pub async fn home_html(state: &AppState, lang: Lang) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(key(lang, format!("page:home:{}", manga_on(state))), async {
            let popular = popular::list(&state.db, state.providers.config(), lang).await?;
            let anime = shelves(state, MediaType::Anime, lang).await?;
            let manga = match manga_on(state) {
                true => Some(shelves(state, MediaType::Manga, lang).await?),
                false => None,
            };
            Ok(home::render(
                site(state, lang),
                &popular.items,
                &anime,
                manga.as_ref(),
            ))
        })
        .await
}

/// Популярен ли тайтл и достоин ли он поиска на другом языке: там о нём тоже должно быть что сказать (`facts::worth_indexing`).
async fn indexing(
    state: &AppState,
    card: &card::TitleCard,
    lang: Lang,
) -> Result<page::Indexing, ApiError> {
    let about: Option<i32> = match lang {
        Lang::Ru => sqlx::query_scalar(
            "select char_length(description) from catalog.title_texts where title_id = $1 and lang = 'en'",
        ),
        Lang::En => {
            sqlx::query_scalar("select char_length(description) from catalog.titles where id = $1")
        }
    }
    .bind(card.title.id)
    .fetch_optional(&state.db)
    .await?
    .flatten();
    let members: i32 = sqlx::query_scalar("select members from catalog.titles where id = $1")
        .bind(card.title.id)
        .fetch_one(&state.db)
        .await?;
    let popular = members >= pages::popular_floor(&state.db, page::media_of(card)).await?;
    let twin = facts::worth_indexing(&facts::Substance {
        about: about.map_or(0, |n| usize::try_from(n).unwrap_or_default()),
        popular,
        ..facts::Substance::of(&card.title)
    });
    Ok(page::Indexing { popular, twin })
}

/// HTML-фрагмент страницы тайтла для оболочки сайта (`page::render`); тайтла в этом разделе нет — `None` (манга по адресу `/anime/…` второй страницей не станет).
pub async fn page_html(
    state: &AppState,
    media: MediaType,
    id: i64,
    lang: Lang,
) -> Result<Option<Arc<str>>, ApiError> {
    let made = state
        .public_cache
        .get_or(
            key(
                lang,
                format!("page:{}:{id}:{}", media.as_str(), manga_on(state)),
            ),
            async {
                let card = public_card(state, id, lang).await?;
                if page::media_of(&card) != media {
                    return Err(Miss::NotFound);
                }
                let franchise = match card.title.franchise_id {
                    Some(fid) => Some(franchise_view(state, fid, true, lang).await?),
                    None => None,
                };
                let similar =
                    similar::of_title(&state.db, state.providers.config(), lang.guest(), id)
                        .await?;
                Ok(page::render(
                    &card,
                    &page::Around {
                        franchise: franchise.as_ref(),
                        similar: &similar,
                        answers: &answers::of_card(state, &card, lang).await?,
                        characters: &characters::of_title(
                            &state.db,
                            state.providers.config(),
                            id,
                            lang,
                        )
                        .await?,
                        known: &shelves(state, media, lang).await?,
                    },
                    site(state, lang),
                    indexing(state, &card, lang).await?,
                    chrono::Utc::now(),
                ))
            },
        )
        .await;
    found(made)
}

/// HTML-фрагмент страницы персонажа для оболочки сайта (`character::render`); нет такого или все его тайтлы скрыты — `None`.
pub async fn character_html(
    state: &AppState,
    id: i64,
    lang: Lang,
) -> Result<Option<Arc<str>>, ApiError> {
    let made = state
        .public_cache
        .get_or(key(lang, format!("page:character:{id}")), async {
            let card = characters::card(&state.db, state.providers.config(), id, lang).await?;
            let listed = character::list(&state.db, Some(id)).await;
            let indexed = !listed.map_err(ApiError::from)?.is_empty();
            Ok(character::render(&card, site(state, lang), indexed))
        })
        .await;
    found(made)
}

/// Отсутствие страницы — не ошибка: оболочка сайта сама ответит 404.
fn found(made: Result<Arc<str>, ApiError>) -> Result<Option<Arc<str>>, ApiError> {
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
                self::shelves(state, MediaType::Anime, Lang::Ru).await?,
            )];
            if manga {
                let known = self::shelves(state, MediaType::Manga, Lang::Ru).await?;
                shelves.push((MediaType::Manga, known));
            }
            let franchises = franchise::list(&state.db).await.map_err(ApiError::from)?;
            let mut numbered: Vec<String> = franchises
                .iter()
                .map(|f| shelf::path(MediaType::Anime, shelf::ShelfKind::Franchise, &f.slug))
                .collect();
            for (media, _) in &shelves {
                let like = like::list(&state.db, *media, None).await;
                let path = |slug: String| shelf::path(*media, shelf::ShelfKind::Like, &slug);
                numbered.extend(like.map_err(ApiError::from)?.into_iter().map(path));
            }
            let heroes = character::list(&state.db, None).await;
            numbered.extend(heroes.map_err(ApiError::from)?);
            Ok(sitemap::render(&state.db, origin, &shelves, numbered, manga).await?)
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
pub async fn popular_json(state: &AppState, lang: Lang) -> Result<Arc<str>, ApiError> {
    state
        .public_cache
        .get_or(key(lang, "popular"), async {
            json(&popular::list(&state.db, state.providers.config(), lang).await?)
        })
        .await
}

/// Поиск по разделу каталога для гостя (JSON `FoundTitles`): кеш по нормализованной строке, как у остальных публичных ответов.
pub async fn search_json(
    state: &AppState,
    media: MediaType,
    norm: &str,
    lang: Lang,
) -> Result<Arc<str>, ApiError> {
    section(state, media)?;
    state
        .public_cache
        .get_or(
            key(lang, format!("search:{}:{norm}", media.as_str())),
            async {
                json(&search::search(&state.db, state.providers.config(), media, norm, lang).await?)
            },
        )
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
