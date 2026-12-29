//! Источники данных тайтла и личный приоритет источника.
//!
//! Тайтл каталога собран из записей нескольких источников по общему приоритету полей. Здесь два дополнения для конкретного пользователя:
//! 1. `sources` — какие допущенные источники реально дали данные тайтла (есть запись в `catalog.source_records`): честная подпись вместо «Shikimori» у всех;
//! 2. предпочитаемый источник (общий `diary.settings.preferred_source` или выбор для конкретного тайтла `diary.title_source_prefs`, он главнее): название, оригинальное название, постер и описание берутся из записи этого источника,
//!    если она у тайтла есть (а постер — если политика источника разрешает показ). Нет записи — остаётся общее значение каталога.
//!
//! Каталог от этого не меняется: подмена только в ответе API.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{language, source_search::official_name};
use crate::{
    error::ApiError,
    services::{
        catalog::brief::TitleBrief,
        dubs,
        providers::{
            NameKind, ProvidersConfig, SourceTitle, config::ImagePolicy, names::display_name,
        },
    },
};

/// Источник, давший данные тайтла.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TitleSource {
    pub code: String,
    /// Официальное название источника.
    pub name: String,
}

/// Предпочтения пользователя, влияющие на ответ.
pub struct Personal {
    /// Допущенный и включённый источник; `None` — общий приоритет каталога.
    preferred: Option<String>,
    lang: String,
    /// Предлагаем ли русскую озвучку: без неё источники, которые есть только ради неё, не называем.
    ru_dubs: bool,
}

/// Читает предпочтения пользователя: источник (только если он всё ещё допущен) и язык профиля.
pub async fn load(db: &PgPool, cfg: &ProvidersConfig, user_id: i64) -> Result<Personal, ApiError> {
    let row: Option<(Option<String>, Option<String>, bool)> = sqlx::query_as(concat!(
        "select (select preferred_source from diary.settings where user_id = u.id), u.language, ",
        ru_dubs!("u"),
        " from hub.users u where u.id = $1"
    ))
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let (pref, lang, ru_dubs) = row.unwrap_or((
        None,
        None,
        language::Lang::of_guest(user_id) == language::Lang::Ru,
    ));
    let personal = Personal {
        preferred: None,
        // гостя в базе нет: его язык — язык страницы
        lang: lang.unwrap_or_else(|| language::Lang::of_guest(user_id).as_str().into()),
        ru_dubs,
    };
    let preferred =
        pref.filter(|p| personal.offers(p) && cfg.searchable().iter().any(|s| s.code == *p));
    Ok(Personal {
        preferred,
        ..personal
    })
}

impl Personal {
    /// Называем ли человеку этот источник.
    pub(super) fn offers(&self, code: &str) -> bool {
        self.ru_dubs || !dubs::RU_SOURCES.contains(&code)
    }

    pub(super) fn preferred(&self) -> Option<&str> {
        self.preferred.as_deref()
    }
}

#[derive(Default)]
struct Found {
    sources: Vec<TitleSource>,
    record: Option<SourceTitle>,
}

/// Для каждого тайтла: источники с записями (в порядке приоритета) и запись предпочитаемого источника.
async fn lookup(
    db: &PgPool,
    cfg: &ProvidersConfig,
    personal: &Personal,
    user_id: i64,
    ids: &[i64],
) -> Result<HashMap<i64, Found>, ApiError> {
    let mut out: HashMap<i64, Found> = HashMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    // источник для подмены у каждого тайтла: его собственный выбор, иначе общий выбор пользователя
    let rows: Vec<(i64, String, Option<serde_json::Value>)> = sqlx::query_as(
        "select r.title_id, r.provider, case when r.provider = coalesce(p.source, $2) then r.payload end
         from catalog.source_records r
         left join diary.title_source_prefs p on p.user_id = $3 and p.title_id = r.title_id
         where r.title_id = any($1) and r.media_type = 'anime'",
    )
    .bind(ids)
    .bind(personal.preferred.as_deref().unwrap_or(""))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let order: Vec<&str> = cfg
        .searchable()
        .iter()
        .map(|s| s.code)
        .filter(|code| personal.offers(code))
        .collect();
    for (title, provider, payload) in rows {
        if !order.contains(&provider.as_str()) {
            continue; // источник не допущен или выключен: его данные пользователю не называем
        }
        let f = out.entry(title).or_default();
        f.sources.push(TitleSource {
            code: provider.clone(),
            name: official_name(&provider).to_string(),
        });
        // порядок источников — как в списке допущенных
        f.sources.sort_by_key(|s| {
            order
                .iter()
                .position(|c| *c == s.code)
                .unwrap_or(usize::MAX)
        });
        if let Some(p) = payload
            && let Ok(rec) = serde_json::from_value::<SourceTitle>(p)
        {
            f.record = Some(rec);
        }
    }
    Ok(out)
}

fn orig_name(rec: &SourceTitle) -> Option<String> {
    rec.names
        .iter()
        .find(|n| n.kind == NameKind::Orig && !n.name.trim().is_empty())
        .map(|n| n.name.trim().to_string())
}

/// Подмена полей записью предпочитаемого источника. Постер — только если политика источника разрешает его показ.
/// Оценка тоже своя у каждого источника (у Shikimori это оценка MyAnimeList, у AniLiberty — зрителей сайта): берём из выбранного, если она у него есть.
fn overlay(
    cfg: &ProvidersConfig,
    personal: &Personal,
    rec: &SourceTitle,
    name: &mut String,
    name_orig: &mut String,
    poster: &mut Option<String>,
    score: &mut Option<f64>,
) {
    if rec.score.is_some() {
        *score = rec.score;
    }
    if let Some(n) = display_name(&rec.names, &personal.lang) {
        *name = n.to_string();
    }
    if let Some(o) = orig_name(rec) {
        *name_orig = o;
    }
    let hotlink = cfg
        .settings(&rec.provider)
        .is_some_and(|s| s.images == ImagePolicy::Hotlink);
    if hotlink && let Some(p) = rec.poster_url.as_ref().filter(|p| !p.is_empty()) {
        *poster = Some(p.clone());
    }
}

/// Франшиза каталога для каждого тайтла из списка, если в ней не меньше двух видимых тайтлов: у одиночной франшизы экрана франшизы нет.
pub(super) async fn franchise_ids(db: &PgPool, ids: &[i64]) -> Result<HashMap<i64, i64>, ApiError> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i64, i64)> = sqlx::query_as(concat!(
        "select ft.title_id, ft.franchise_id
         from catalog.franchise_titles ft
         where ft.title_id = any($1)
           and (select count(*) from catalog.franchise_titles f2 join catalog.titles t2 on t2.id = f2.title_id
                where f2.franchise_id = ft.franchise_id and ",
        visible!("t2"),
        ") >= 2"
    ))
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Источники и предпочтения для строк тайтлов (дневник, списки). Пустой список — без запросов.
pub async fn decorate_briefs(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    briefs: Vec<&mut TitleBrief>,
) -> Result<(), ApiError> {
    if briefs.is_empty() {
        return Ok(());
    }
    let personal = load(db, cfg, user_id).await?;
    let ids: Vec<i64> = briefs.iter().map(|b| b.id).collect();
    let found = lookup(db, cfg, &personal, user_id, &ids).await?;
    let franchises = franchise_ids(db, &ids).await?;
    let texts = language::texts(db, &personal.lang, &ids).await?;
    for b in briefs {
        b.franchise_id = franchises.get(&b.id).copied();
        // один тайтл бывает в списке не раз: две серии на неделе
        if let Some(t) = texts.get(&b.id) {
            b.name.clone_from(&t.name);
        }
        let Some(f) = found.get(&b.id) else { continue };
        b.sources = f.sources.clone();
        if let Some(rec) = &f.record {
            overlay(
                cfg,
                &personal,
                rec,
                &mut b.name,
                &mut b.name_orig,
                &mut b.poster_url,
                &mut b.score,
            );
        }
    }
    Ok(())
}

/// То же для карточки тайтла; дополнительно подменяется описание.
pub async fn decorate_card(
    db: &PgPool,
    cfg: &ProvidersConfig,
    user_id: i64,
    d: &mut super::TitleDetails,
) -> Result<(), ApiError> {
    let personal = load(db, cfg, user_id).await?;
    let own: Option<String> = sqlx::query_scalar(
        "select source from diary.title_source_prefs where user_id = $1 and title_id = $2",
    )
    .bind(user_id)
    .bind(d.id)
    .fetch_optional(db)
    .await?;
    d.chosen_source = own
        .filter(|p| cfg.searchable().iter().any(|s| s.code == *p))
        .or_else(|| personal.preferred.clone());
    // русское описание человеку с другим языком не показываем: лучше пусто
    if let Some(t) = language::texts(db, &personal.lang, &[d.id])
        .await?
        .remove(&d.id)
    {
        d.name = t.name;
        d.description = t.description;
        d.description_credit = t.credit;
    }
    if personal.lang != language::RUSSIAN
        && let Some(s) = d.season.as_mut()
    {
        s.in_english();
    }
    language::genres(db, &personal.lang, d.genres.iter_mut().collect()).await?;
    let found = lookup(db, cfg, &personal, user_id, &[d.id]).await?;
    d.franchise_id = franchise_ids(db, &[d.id]).await?.get(&d.id).copied();
    let Some(f) = found.get(&d.id) else {
        return Ok(());
    };
    d.sources = f.sources.clone();
    if let Some(rec) = &f.record {
        overlay(
            cfg,
            &personal,
            rec,
            &mut d.name,
            &mut d.name_orig,
            &mut d.poster_url,
            &mut d.score,
        );
        let known = rec.description.as_ref().filter(|x| !x.trim().is_empty());
        if let Some(desc) = known.filter(|_| personal.lang == language::RUSSIAN) {
            d.description = Some(desc.clone());
        }
    }
    Ok(())
}
