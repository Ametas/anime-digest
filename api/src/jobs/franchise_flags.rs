//! Добор признака «побочная история» по всем франшизам каталога (воркер).
//!
//! Признак сохраняется, когда кто-то открывает состав франшизы, поэтому у большинства тайтлов его нет, а рекомендации («Продолжения», приквелы)
//! работают на запасном правиле по виду тайтла. Задача берёт франшизы из двух и более тайтлов, где признак неизвестен, спрашивает у Shikimori
//! состав и связи (то же правило `providers::story`, что и у экрана состава) и записывает признак. Каждую франшизу не чаще раза в сутки.

use anyhow::Result;
use sqlx::PgPool;

use crate::services::{
    catalog::side_flags,
    providers::{Call, ProviderError, Registry},
};

/// Сколько франшиз берём за прогон по умолчанию: на франшизу уходит два запроса к Shikimori под бюджетом воркера.
pub const DEFAULT_PER_RUN: usize = 10;

/// Франшизы в работу: из двух и более тайтлов, у видимых тайтлов признак не известен, давно не проверялись. Для каждой — идентификатор Shikimori
/// любого её тайтла (если его нет, спросить не у кого, франшиза только помечается проверенной).
async fn due(db: &PgPool, limit: i64) -> Result<Vec<(i64, Option<String>)>> {
    Ok(sqlx::query_as(concat!(
        "select f.id,
                (select e.external_id from catalog.franchise_titles ft
                 join catalog.title_external_ids e on e.title_id = ft.title_id and e.provider = 'shikimori' and e.media_type = 'anime'
                 where ft.franchise_id = f.id order by ft.title_id limit 1) as ext
         from catalog.franchises f
         where (f.side_checked_at is null or f.side_checked_at < now() - interval '1 day')
           and (select count(*) from catalog.franchise_titles ft where ft.franchise_id = f.id) >= 2
           and exists (select 1 from catalog.franchise_titles ft join catalog.titles t on t.id = ft.title_id
                       where ft.franchise_id = f.id and ft.side_story is null and not ",
        excluded!("t"),
        ")
         order by f.side_checked_at nulls first, f.id
         limit $1"
    ))
    .bind(limit)
    .fetch_all(db)
    .await?)
}

async fn mark_checked(db: &PgPool, franchise: i64) -> Result<()> {
    sqlx::query("update catalog.franchises set side_checked_at = now() where id = $1")
        .bind(franchise)
        .execute(db)
        .await?;
    Ok(())
}

/// Один прогон: до `per_run` франшиз. Возвращает, у скольких тайтлов признак записан или изменился. Отказ источника (лимит, сбой) останавливает прогон,
/// франшиза остаётся непроверенной и берётся снова.
pub async fn run(db: &PgPool, reg: &Registry, per_run: usize) -> Result<usize> {
    let Some(shiki) = reg
        .get("shikimori")
        .filter(|p| reg.is_enabled("shikimori") && p.capabilities().franchises)
    else {
        return Ok(0);
    };
    let mut written = 0;
    for (franchise, ext) in due(db, per_run.clamp(1, 100) as i64).await? {
        let Some(ext) = ext else {
            mark_checked(db, franchise).await?;
            continue;
        };
        let fr = match shiki.franchise(Call::worker(), &ext).await {
            Ok(fr) => fr,
            Err(ProviderError::NotFound) => {
                mark_checked(db, franchise).await?;
                continue;
            }
            Err(err) => {
                tracing::warn!(franchise, error = %err, "franchise flags: source is not available now, run stopped");
                break;
            }
        };
        // без связей (сбой запроса связей) признак не пишем: догадку по виду записывать нельзя, она затёрла бы данные источника
        if let Some(main) = &fr.main {
            let members: Vec<&str> = fr.members.iter().map(|m| m.external_id.as_str()).collect();
            let known: Vec<(i64, String)> = sqlx::query_as(
                "select ft.title_id, e.external_id from catalog.franchise_titles ft
                 join catalog.title_external_ids e on e.title_id = ft.title_id and e.provider = 'shikimori' and e.media_type = 'anime'
                 where ft.franchise_id = $1",
            )
            .bind(franchise)
            .fetch_all(db)
            .await?;
            let flags: Vec<(i64, bool)> = known
                .iter()
                .filter(|(_, ext)| members.contains(&ext.as_str()))
                .map(|(id, ext)| (*id, !main.contains(ext)))
                .collect();
            written += side_flags::store(db, &flags).await? as usize;
        }
        mark_checked(db, franchise).await?;
    }
    Ok(written)
}
