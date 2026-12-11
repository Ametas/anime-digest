//! Охват франшиз в каталоге (админка): сколько видимых тайтлов лежит во франшизах, сколько одиночных и у скольких не известен признак
//! «побочная история». От этого зависят рекомендации: «Продолжения» и приквелы видны только там, где франшиза собрана. Только чтение, счёт в БД.

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use crate::error::ApiError;

/// Охват франшиз среди видимых тайтлов (единый предикат `visible!`: 18+, скрытые и непроверенные не считаются).
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseCoverage {
    /// Видимых тайтлов всего.
    pub titles: i64,
    /// Из них лежат в какой-нибудь франшизе (возможно, из одного тайтла).
    pub with_franchise: i64,
    /// Тайтлы без франшизы.
    pub alone: i64,
    /// Из них ТВ-сериалы: у них продолжения быть могут, но связей мы не знаем.
    pub alone_tv: i64,
    /// Из «без франшизы»: в сохранённой записи Shikimori назван слаг франшизы, то есть привязка потеряна (ранний импорт), а не отсутствует.
    pub alone_with_slug: i64,
    /// Из них ТВ-сериалы.
    pub alone_with_slug_tv: i64,
    /// Из них слаг уже известен каталогу (`franchise_keys`): тайтл присоединится к существующей франшизе.
    pub alone_slug_known: i64,
    /// Франшиз, в которых есть видимые тайтлы.
    pub franchises: i64,
    /// Франшиз из двух и более видимых тайтлов: только в них возможны продолжения и приквелы.
    pub multi: i64,
    /// Тайтлов в таких франшизах.
    pub multi_titles: i64,
    /// Из них: основная история (`side_story = false`).
    pub flag_main: i64,
    /// Из них: побочная история (`side_story = true`).
    pub flag_side: i64,
    /// Из них: признак ещё неизвестен (решается по виду тайтла, ответы помечаются `approximate`).
    pub flag_unknown: i64,
    /// Франшиз из двух и более тайтлов, где признак неизвестен хотя бы у одного.
    pub multi_with_unknown: i64,
    /// По источникам.
    pub by_provider: Vec<ProviderCoverage>,
}

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct ProviderCoverage {
    pub provider: String,
    /// Видимых тайтлов, у которых есть запись этого источника.
    pub titles: i64,
    /// Франшиз, ключ которых дал этот источник.
    pub franchise_keys: i64,
}

#[derive(FromRow)]
struct Totals {
    titles: i64,
    with_franchise: i64,
    alone: i64,
    alone_tv: i64,
    alone_with_slug: i64,
    alone_with_slug_tv: i64,
    alone_slug_known: i64,
    franchises: i64,
    multi: i64,
    multi_titles: i64,
    flag_main: i64,
    flag_side: i64,
    flag_unknown: i64,
    multi_with_unknown: i64,
}

pub async fn franchise_coverage(db: &PgPool) -> Result<FranchiseCoverage, ApiError> {
    let t: Totals = sqlx::query_as(concat!(
        "with size as (
             select ft.franchise_id, count(*) as n, bool_or(ft.side_story is null) as has_unknown
             from catalog.franchise_titles ft join catalog.titles t on t.id = ft.title_id
             where ",
        visible!("t"),
        "
             group by ft.franchise_id
         )
         select count(*) as titles,
                count(*) filter (where ft.title_id is not null) as with_franchise,
                count(*) filter (where ft.title_id is null) as alone,
                count(*) filter (where ft.title_id is null and t.kind = 'tv') as alone_tv,
                count(*) filter (where ft.title_id is null and sr.slug is not null) as alone_with_slug,
                count(*) filter (where ft.title_id is null and sr.slug is not null and t.kind = 'tv') as alone_with_slug_tv,
                count(*) filter (where ft.title_id is null and sr.slug is not null and exists (
                    select 1 from catalog.franchise_keys k where k.provider = 'shikimori' and k.key = sr.slug)) as alone_slug_known,
                (select count(*) from size) as franchises,
                (select count(*) from size where n >= 2) as multi,
                count(*) filter (where s.n >= 2) as multi_titles,
                count(*) filter (where s.n >= 2 and ft.side_story = false) as flag_main,
                count(*) filter (where s.n >= 2 and ft.side_story = true) as flag_side,
                count(*) filter (where s.n >= 2 and ft.side_story is null) as flag_unknown,
                (select count(*) from size where n >= 2 and has_unknown) as multi_with_unknown
         from catalog.titles t
         left join catalog.franchise_titles ft on ft.title_id = t.id
         left join size s on s.franchise_id = ft.franchise_id
         left join lateral (
             select nullif(r.payload ->> 'franchise', '') as slug
             from catalog.source_records r
             where r.provider = 'shikimori' and r.media_type = 'anime' and r.title_id = t.id
             limit 1
         ) sr on true
         where ",
        visible!("t")
    ))
    .fetch_one(db)
    .await?;
    let by_provider: Vec<ProviderCoverage> = sqlx::query_as(concat!(
        "select p.code as provider,
                (select count(distinct e.title_id) from catalog.title_external_ids e
                 join catalog.titles t on t.id = e.title_id and ",
        visible!("t"),
        "
                 where e.provider = p.code) as titles,
                (select count(*) from catalog.franchise_keys k where k.provider = p.code) as franchise_keys
         from catalog.providers p
         order by titles desc, p.code"
    ))
    .fetch_all(db)
    .await?;
    Ok(FranchiseCoverage {
        titles: t.titles,
        with_franchise: t.with_franchise,
        alone: t.alone,
        alone_tv: t.alone_tv,
        alone_with_slug: t.alone_with_slug,
        alone_with_slug_tv: t.alone_with_slug_tv,
        alone_slug_known: t.alone_slug_known,
        franchises: t.franchises,
        multi: t.multi,
        multi_titles: t.multi_titles,
        flag_main: t.flag_main,
        flag_side: t.flag_side,
        flag_unknown: t.flag_unknown,
        multi_with_unknown: t.multi_with_unknown,
        by_provider,
    })
}
