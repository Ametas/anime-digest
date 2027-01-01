//! Синхронизация каталога с источниками (воркер): не зависит от конкретного провайдера и использует только то, что провайдер заявил.
//!
//! * [`sync_ongoing`] — онгоинги и анонсы у каждого включённого провайдера (у тех, кому массовый обход запрещён условиями, — одна страница);
//! * [`sync_popular_page`] — постепенное наполнение: одна страница за прогон у провайдеров с разрешённым обходом, курсор в `catalog.sync_state`;
//! * [`sync_pending_details`] — тайтлы без деталей и тайтлы, которых у Shikimori ещё нет, пачкой по id (id Shikimori равен id MyAnimeList);
//! * [`sync_manga_titles`] — манга, которая ещё выходит, по номеру;
//! * [`sync_unbulked_titles`] — онгоинги и анонсы, которых не обновляет массовый обход ни один источник (тайтл создан Kitsu, AniList и т. п.): по их собственным id;
//! * [`sync_characters`] — главные герои и их сэйю;
//! * [`sync_cast`] — кто из сэйю озвучил именно этот тайтл;
//! * [`sync_schedule`] — события выхода серий (Япония и русская озвучка);
//! * [`resolve_quarantine`] — повторное сопоставление записей, ждавших свой тайтл.
//!
//! Любой отказ источника (лимит, 429, выключатель, сеть) останавливает прогон по этому провайдеру, не роняя воркер; остальные продолжают.
//! Запись идемпотентна, прогоны безопасны при нескольких воркерах (блокировки по идентификаторам внутри приёма, `ON CONFLICT`).

mod cast;
mod characters;
mod dub_history;
mod news;
mod title_texts;
pub use cast::sync_cast;
pub use characters::sync_characters;
pub use dub_history::sync_dub_history;
pub use news::sync_news;
pub use title_texts::sync_title_texts;

use anyhow::Result;
use sqlx::PgPool;

use crate::services::{
    catalog::ingest,
    providers::{Call, MediaType, Page, Provider, ProviderError, Registry, SourceTitle},
};

#[derive(Debug, Clone)]
pub struct CatalogConfig {
    /// Сколько страниц онгоингов и анонсов обходим за прогон (по 50) у провайдера, которому разрешён массовый обход.
    pub ongoing_max_pages: u32,
    /// Сколько страниц популярного каталога обходим до возврата к началу.
    pub popular_max_pages: u32,
    /// То же для манги: подбору хватает популярной части, а в хвосте в основном тайтлы без описаний.
    pub popular_manga_max_pages: u32,
    /// Сколько тайтлов догружаем за прогон (не больше 50: предел пакета).
    pub details_per_run: usize,
    /// Сколько записей карантина разбираем за прогон.
    pub quarantine_per_run: i64,
    /// Как часто идёт обход популярного каталога после первого полного круга, секунд. Пока круг не пройден, страница берётся каждый прогон задачи
    /// (по умолчанию раз в 10 минут), потом обход только обновляет оценки и популярность и такой скорости не требует.
    pub popular_refresh_secs: f64,
    /// Через сколько секунд запись онгоинга или анонса без массового обхода считается устаревшей и запрашивается у своего источника заново.
    pub refresh_after_secs: f64,
}

impl Default for CatalogConfig {
    fn default() -> Self {
        Self {
            ongoing_max_pages: 15,
            popular_max_pages: 200,
            popular_manga_max_pages: 60,
            details_per_run: 50,
            quarantine_per_run: 100,
            popular_refresh_secs: 3600.0,
            refresh_after_secs: 6.0 * 3600.0,
        }
    }
}

/// Отказ источника — не ошибка воркера: логируем и выходим с тем, что успели.
fn stop(provider: &str, job: &str, err: &ProviderError) {
    if matches!(err, ProviderError::Unsupported(_)) {
        return;
    }
    tracing::warn!(provider, job, error = %err, "provider is not available now, run stopped");
}

/// Принимает страницу записей провайдера. Возвращает число принятых записей (привязанных к тайтлу).
pub(crate) async fn ingest_page(
    db: &PgPool,
    reg: &Registry,
    media: MediaType,
    provider: &str,
    page: &Page<SourceTitle>,
) -> Result<usize> {
    let enabled = |p: &str| reg.is_enabled(p);
    let mut accepted = 0;
    for rec in &page.items {
        match ingest::ingest_title(db, reg.config(), &enabled, rec).await {
            Ok(outcome) => accepted += usize::from(outcome.title_id().is_some()),
            Err(err) => {
                tracing::warn!(provider, external_id = %rec.external_id, error = %err, "cannot ingest a record, skipped")
            }
        }
    }
    for bad in &page.bad {
        if let Err(err) = ingest::ingest_bad_of(db, media, provider, bad).await {
            tracing::warn!(provider, error = %err, "cannot quarantine a broken record");
        }
    }
    Ok(accepted)
}

/// Онгоинги и анонсы у всех включённых провайдеров. Возвращает число принятых записей.
pub async fn sync_ongoing(db: &PgPool, reg: &Registry, cfg: &CatalogConfig) -> Result<usize> {
    let mut total = 0;
    for p in reg.with(|c| c.list_ongoing) {
        let pages = if reg
            .config()
            .settings(p.code())
            .is_some_and(|s| s.bulk_crawl)
        {
            cfg.ongoing_max_pages
        } else {
            1
        };
        for page in 1..=pages {
            match p.list_ongoing(Call::worker(), page).await {
                Ok(list) => {
                    total += ingest_page(db, reg, MediaType::Anime, p.code(), &list).await?;
                    if !list.has_more {
                        break;
                    }
                }
                Err(err) => {
                    stop(p.code(), "catalog_ongoing", &err);
                    break;
                }
            }
        }
    }
    Ok(total)
}

async fn cursor(db: &PgPool, key: &str) -> Result<u32> {
    let v: Option<serde_json::Value> =
        sqlx::query_scalar("select value from catalog.sync_state where key = $1")
            .bind(key)
            .fetch_optional(db)
            .await?;
    Ok(v.and_then(|v| v["page"].as_u64()).unwrap_or(1).max(1) as u32)
}

async fn set_cursor(db: &PgPool, key: &str, page: u32) -> Result<()> {
    sqlx::query(
        "insert into catalog.sync_state (key, value) values ($1, jsonb_build_object('page', $2::int))
         on conflict (key) do update set value = excluded.value, updated_at = now()",
    )
    .bind(key)
    .bind(page as i32)
    .execute(db)
    .await?;
    Ok(())
}

/// Сколько секунд назад двигался курсор обхода; `None` — курсора ещё нет.
async fn cursor_age(db: &PgPool, key: &str) -> Result<Option<f64>> {
    Ok(sqlx::query_scalar(
        "select extract(epoch from now() - updated_at)::float8 from catalog.sync_state where key = $1",
    )
    .bind(key)
    .fetch_optional(db)
    .await?)
}

/// Первый полный круг пройден: с этого момента обход идёт медленнее (`popular_refresh_secs`).
async fn mark_filled(db: &PgPool, key: &str) -> Result<()> {
    sqlx::query(
        "insert into catalog.sync_state (key, value) values ($1, jsonb_build_object('done', true))
         on conflict (key) do nothing",
    )
    .bind(format!("{key}:filled"))
    .execute(db)
    .await?;
    Ok(())
}

async fn is_filled(db: &PgPool, key: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar("select exists (select 1 from catalog.sync_state where key = $1)")
            .bind(format!("{key}:filled"))
            .fetch_one(db)
            .await?,
    )
}

/// Ключ курсора обхода популярного: у аниме Shikimori остался прежний, чтобы обход не начинался заново после обновления.
fn popular_key(provider: &str, media: MediaType) -> String {
    match (provider, media) {
        ("shikimori", MediaType::Anime) => "popular_page".into(),
        (p, MediaType::Anime) => format!("{p}:popular_page"),
        (p, MediaType::Manga) => format!("{p}:popular_manga_page"),
    }
}

/// Страница популярного каталога у каждого провайдера, которому разрешён массовый обход: аниме и, пока манга включена, манга (материал для подбора).
///
/// Пока первый полный круг (до `popular_max_pages` страниц) не пройден, страница берётся каждый прогон. Потом курсор по-прежнему ходит по кругу,
/// но не чаще раза в `popular_refresh_secs`: эти записи уже в каталоге, обход только освежает оценки и популярность.
pub async fn sync_popular_page(db: &PgPool, reg: &Registry, cfg: &CatalogConfig) -> Result<usize> {
    let mut total = 0;
    for p in reg.with(|c| c.bulk_crawl) {
        total += popular_page(db, reg, cfg, p.as_ref(), MediaType::Anime).await?;
        if reg.config().manga.get() && p.manga().is_some() {
            total += popular_page(db, reg, cfg, p.as_ref(), MediaType::Manga).await?;
        }
    }
    Ok(total)
}

async fn popular_page(
    db: &PgPool,
    reg: &Registry,
    cfg: &CatalogConfig,
    p: &dyn Provider,
    media: MediaType,
) -> Result<usize> {
    let key = popular_key(p.code(), media);
    if is_filled(db, &key).await?
        && cursor_age(db, &key)
            .await?
            .is_some_and(|age| age < cfg.popular_refresh_secs)
    {
        return Ok(0);
    }
    let page = cursor(db, &key).await?;
    let (list, last) = match (media, p.manga()) {
        (MediaType::Manga, Some(m)) => (
            m.popular_manga(Call::worker(), page).await,
            cfg.popular_manga_max_pages,
        ),
        _ => (
            p.list_popular(Call::worker(), page).await,
            cfg.popular_max_pages,
        ),
    };
    match list {
        Ok(list) => {
            let saved = ingest_page(db, reg, media, p.code(), &list).await?;
            let wrapped = !list.has_more || page >= last;
            set_cursor(db, &key, if wrapped { 1 } else { page + 1 }).await?;
            if wrapped {
                mark_filled(db, &key).await?;
            }
            Ok(saved)
        }
        Err(err) => {
            stop(p.code(), "catalog_popular", &err);
            Ok(0)
        }
    }
}

/// Детали для тайтлов без них (самые ранние первыми) и тайтлы, которых нет у Shikimori, пачкой по id.
/// Тайтл, которого Shikimori не вернул (удалён или закрыт цензурой источника), скрывается, чтобы не спрашивать снова.
pub async fn sync_pending_details(
    db: &PgPool,
    reg: &Registry,
    cfg: &CatalogConfig,
) -> Result<usize> {
    let Some(shiki) = reg.get("shikimori").filter(|p| p.capabilities().batch_get) else {
        return Ok(0);
    };
    let limit = cfg.details_per_run.clamp(1, 50) as i64;
    let mut saved = 0;

    // 1. старые заготовки без деталей (остатки прежней синхронизации): по id Shikimori
    let pending: Vec<(i64, String)> = sqlx::query_as(
        "select t.id, e.external_id from catalog.titles t
         join catalog.title_external_ids e on e.title_id = t.id and e.provider = 'shikimori' and e.media_type = 'anime'
         where t.synced_at is null order by t.id limit $1",
    )
    .bind(limit)
    .fetch_all(db)
    .await?;
    if !pending.is_empty() {
        let ids: Vec<String> = pending.iter().map(|p| p.1.clone()).collect();
        match shiki.get_many(Call::worker(), &ids).await {
            Ok(page) => {
                let returned: std::collections::HashSet<String> =
                    page.items.iter().map(|t| t.external_id.clone()).collect();
                saved += ingest_page(db, reg, MediaType::Anime, "shikimori", &page).await?;
                let missing: Vec<i64> = pending
                    .iter()
                    .filter(|(_, ext)| !returned.contains(ext))
                    .map(|(id, _)| *id)
                    .collect();
                if !missing.is_empty() {
                    sqlx::query("update catalog.titles set is_hidden = true, synced_at = now() where id = any($1) and synced_at is null")
                        .bind(&missing)
                        .execute(db)
                        .await?;
                    saved += missing.len();
                }
            }
            Err(err) => {
                stop("shikimori", "catalog_details", &err);
                return Ok(saved);
            }
        }
    }

    // 2. тайтлы с id MyAnimeList, у которых нет записи Shikimori (например, пришли из AniList): id Shikimori равен id MAL
    let after: i64 = sqlx::query_scalar("select coalesce((value ->> 'after')::bigint, 0) from catalog.sync_state where key = 'shikimori:enrich_cursor'")
        .fetch_optional(db)
        .await?
        .unwrap_or(0);
    let wanted: Vec<(i64, String)> = sqlx::query_as(
        "select e.title_id, e.external_id from catalog.title_external_ids e
         where e.provider = 'mal' and e.media_type = 'anime' and e.title_id > $1
           and not exists (select 1 from catalog.title_external_ids s where s.title_id = e.title_id and s.provider = 'shikimori')
         order by e.title_id limit $2",
    )
    .bind(after)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let next_after = wanted.last().map(|w| w.0).unwrap_or(0);
    if !wanted.is_empty() {
        let ids: Vec<String> = wanted.iter().map(|w| w.1.clone()).collect();
        match shiki.get_many(Call::worker(), &ids).await {
            Ok(page) => saved += ingest_page(db, reg, MediaType::Anime, "shikimori", &page).await?,
            Err(err) => {
                stop("shikimori", "catalog_enrich", &err);
                return Ok(saved);
            }
        }
    }
    sqlx::query(
        "insert into catalog.sync_state (key, value) values ('shikimori:enrich_cursor', jsonb_build_object('after', $1::bigint))
         on conflict (key) do update set value = excluded.value, updated_at = now()",
    )
    .bind(next_after)
    .execute(db)
    .await?;
    Ok(saved)
}

/// Онгоинги и анонсы, которых не обновляет массовый обход (у тайтла нет id ни у одного источника с `bulk_crawl`): запись каждого источника с пакетной
/// выдачей запрашивается по его собственному id, самые давние первыми. Так тайтл, созданный не Shikimori, не застывает: его серии и статус обновляет тот,
/// кто его создал. Источник не вернул запись — она отмечается свежей, чтобы пропавший у источника тайтл не занимал пачку каждый прогон.
pub async fn sync_unbulked_titles(
    db: &PgPool,
    reg: &Registry,
    cfg: &CatalogConfig,
) -> Result<usize> {
    let cfg_all = reg.config();
    let bulk: Vec<String> = cfg_all
        .enabled_codes()
        .into_iter()
        .filter(|c| cfg_all.settings(c).is_some_and(|s| s.bulk_crawl))
        .map(str::to_string)
        .collect();
    let limit = cfg.details_per_run.clamp(1, 50) as i64;
    let mut saved = 0;
    for p in reg.with(|c| c.batch_get) {
        if bulk.iter().any(|b| b == p.code()) {
            continue;
        }
        let ids: Vec<String> = sqlx::query_scalar(
            "select r.external_id from catalog.source_records r join catalog.titles t on t.id = r.title_id
             where r.provider = $1 and r.media_type = 'anime' and t.release_status in ('anons', 'ongoing')
               and r.fetched_at < now() - make_interval(secs => $2)
               and not exists (select 1 from catalog.title_external_ids e where e.title_id = t.id and e.provider = any($3))
             order by r.fetched_at limit $4",
        )
        .bind(p.code())
        .bind(cfg.refresh_after_secs)
        .bind(&bulk)
        .bind(limit)
        .fetch_all(db)
        .await?;
        if ids.is_empty() {
            continue;
        }
        match p.get_many(Call::worker(), &ids).await {
            Ok(page) => {
                saved += ingest_page(db, reg, MediaType::Anime, p.code(), &page).await?;
                touch(db, p.code(), MediaType::Anime, &ids).await?;
            }
            Err(err) => stop(p.code(), "catalog_refresh", &err),
        }
    }
    Ok(saved)
}

/// Манга, которая ещё выходит: статус, главы и тома меняются, а обход популярного до неё доходит редко. Запись запрашивается по номеру у источника,
/// который её дал, самые давние первыми; так же добираются записи, принятые до появления связей (`sequels`). Невернувшаяся отмечается свежей, чтобы не занимать пачку каждый прогон.
pub async fn sync_manga_titles(db: &PgPool, reg: &Registry, cfg: &CatalogConfig) -> Result<usize> {
    let limit = cfg.details_per_run.clamp(1, 50) as i64;
    let mut saved = 0;
    for p in reg.with(|_| true) {
        let Some(manga) = p.manga() else {
            continue;
        };
        let ids: Vec<String> = sqlx::query_scalar(
            "select r.external_id from catalog.source_records r join catalog.titles t on t.id = r.title_id
             where r.provider = $1 and r.media_type = 'manga' and (t.release_status in ('anons', 'ongoing', 'paused') or t.synced_at is null or r.payload -> 'sequels' is null)
               and r.fetched_at < now() - make_interval(secs => $2)
             order by r.fetched_at limit $3",
        )
        .bind(p.code())
        .bind(cfg.refresh_after_secs)
        .bind(limit)
        .fetch_all(db)
        .await?;
        if ids.is_empty() {
            continue;
        }
        match manga.get_manga(Call::worker(), &ids).await {
            Ok(page) => {
                saved += ingest_page(db, reg, MediaType::Manga, p.code(), &page).await?;
                touch(db, p.code(), MediaType::Manga, &ids).await?;
            }
            Err(err) => stop(p.code(), "catalog_manga", &err),
        }
    }
    Ok(saved)
}

/// Манга, на которую ссылается каталог, а самой её в нём ещё нет: следующие части из дневников и первоисточники аниме. Обход популярного до многих
/// не доходит. Чего источник не вернул, просим снова через месяц.
pub async fn sync_linked_manga(db: &PgPool, reg: &Registry, cfg: &CatalogConfig) -> Result<usize> {
    let Some(shiki) = reg.get("shikimori").filter(|p| reg.is_enabled(p.code())) else {
        return Ok(0);
    };
    let Some(manga) = shiki.manga().filter(|_| reg.config().manga.get()) else {
        return Ok(0);
    };
    let limit = cfg.details_per_run.clamp(1, 50) as i64;
    let mut ids: Vec<String> = sqlx::query_scalar(
        "update catalog.manga_sequels s set asked_at = now()
         where s.next_external_id in (
             select q.next_external_id from catalog.manga_sequels q
             where (q.asked_at is null or q.asked_at < now() - interval '30 days')
               and exists (select 1 from diary.entries e where e.title_id = q.title_id and e.status <> 'planned')
               and not exists (select 1 from catalog.title_external_ids x
                               where x.provider = 'shikimori' and x.media_type = 'manga' and x.external_id = q.next_external_id)
             group by q.next_external_id order by q.next_external_id limit $1)
         returning s.next_external_id",
    )
    .bind(limit)
    .fetch_all(db)
    .await?;
    // сначала то, что смотрят у нас, потом самое известное
    ids.extend(
        sqlx::query_scalar::<_, String>(concat!(
            "update catalog.anime_sources s set asked_at = now()
             where s.source_external_id in (
                 select q.source_external_id from catalog.anime_sources q join catalog.titles t on t.id = q.title_id
                 where (q.asked_at is null or q.asked_at < now() - interval '30 days') and ",
            visible!("t"),
            "  and not exists (select 1 from catalog.title_external_ids x
                                   where x.provider = 'shikimori' and x.media_type = 'manga' and x.external_id = q.source_external_id)
                 group by q.source_external_id
                 order by bool_or(exists (select 1 from diary.entries e where e.title_id = t.id)) desc, max(t.members) desc, q.source_external_id
                 limit $1)
             returning s.source_external_id"
        ))
        .bind(limit - (ids.len() as i64).min(limit))
        .fetch_all(db)
        .await?,
    );
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(0);
    }
    match manga.get_manga(Call::worker(), &ids).await {
        Ok(page) => ingest_page(db, reg, MediaType::Manga, "shikimori", &page).await,
        Err(err) => {
            stop("shikimori", "catalog_linked_manga", &err);
            for forget in [
                "update catalog.manga_sequels set asked_at = null where next_external_id = any($1)",
                "update catalog.anime_sources set asked_at = null where source_external_id = any($1)",
            ] {
                sqlx::query(forget).bind(&ids).execute(db).await?;
            }
            Ok(0)
        }
    }
}

/// Отмечает записи источника свежими.
async fn touch(db: &PgPool, provider: &str, media: MediaType, ids: &[String]) -> Result<()> {
    sqlx::query(
        "update catalog.source_records set fetched_at = now()
         where provider = $1 and media_type = $2 and external_id = any($3)",
    )
    .bind(provider)
    .bind(media.as_str())
    .bind(ids)
    .execute(db)
    .await?;
    Ok(())
}

/// События выхода серий от провайдеров с расписанием. Заодно чистятся старые события и закрытые записи карантина.
pub async fn sync_schedule(db: &PgPool, reg: &Registry) -> Result<usize> {
    let mut total = 0;
    for p in reg.with(|c| c.schedule_jp || c.schedule_ru_dub) {
        // У Shikimori один календарь на весь каталог. Остальные источники (в том
        // числе фактические озвучки) сохраняют прежнюю частоту опроса.
        let calendar = p.code() == "shikimori";
        if calendar && !claim_calendar(db).await? {
            continue;
        }
        let result = p.schedule(Call::worker()).await;
        match result {
            Ok(events) => {
                total += ingest::ingest_events(db, &events).await? as usize;
                if calendar {
                    sqlx::query("update catalog.sync_state set value=jsonb_build_object('done',true),updated_at=now() where key='shikimori:calendar'").execute(db).await?;
                }
            }
            Err(err) => stop(p.code(), "catalog_schedule", &err),
        }
    }
    sqlx::query("delete from catalog.schedule_events where at < now() - interval '400 days'")
        .execute(db)
        .await?;
    sqlx::query("delete from catalog.quarantine where status <> 'open' and resolved_at < now() - interval '90 days'").execute(db).await?;
    Ok(total)
}

/// Пересборка тайтлов, помеченных 18+ только из-за записи AniLiberty: после смены правила (R18_PLUS больше не голос «18+») такие тайтлы
/// снова становятся видимыми, а настоящий хентай остаётся скрытым по флагам и жанрам других источников. Без сети. Возвращает число пересобранных.
pub async fn remerge_liberty_adult(db: &PgPool, reg: &Registry, batch: i64) -> Result<usize> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "select t.id from catalog.titles t
         where t.is_adult and exists (select 1 from catalog.source_records r where r.title_id = t.id and r.provider = 'anilibria')
         order by t.merged_at nulls first, t.id limit $1",
    )
    .bind(batch)
    .fetch_all(db)
    .await?;
    let enabled = |p: &str| reg.is_enabled(p);
    for id in &ids {
        ingest::remerge_title(db, reg.config(), &enabled, *id).await?;
    }
    Ok(ids.len())
}

/// Повторное сопоставление записей, ждавших свой тайтл. Возвращает число разобранных.
pub async fn resolve_quarantine(db: &PgPool, reg: &Registry, cfg: &CatalogConfig) -> Result<usize> {
    let enabled = |p: &str| reg.is_enabled(p);
    ingest::resolve_quarantine(db, reg.config(), &enabled, cfg.quarantine_per_run).await
}

/// Одно успешное получение на день, граница суток в 06:00 МСК.
/// Неудачная попытка освобождает слот через 15 минут, в том числе при остановке воркера.
async fn claim_calendar(db: &PgPool) -> Result<bool> {
    let result = sqlx::query(
        "insert into catalog.sync_state(key,value)
        values('shikimori:calendar','{}')
        on conflict(key) do update set updated_at=now(),value='{}'
        where case when catalog.sync_state.value ? 'done' then
            (catalog.sync_state.updated_at at time zone 'Europe/Moscow' - interval '6 hours')::date
            < (now() at time zone 'Europe/Moscow' - interval '6 hours')::date
        else catalog.sync_state.updated_at < now()-interval '15 minutes' end",
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}
