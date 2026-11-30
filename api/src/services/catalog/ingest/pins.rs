use super::*;

/// Параметры ручного закрепления.
#[derive(Debug, Clone, Copy)]
pub struct PinRequest<'a> {
    pub provider: &'a str,
    pub external_id: &'a str,
    pub title_id: i64,
    pub note: Option<&'a str>,
    pub by: &'a str,
}

/// Ручное закрепление: внешний тайтл `(provider, external_id)` теперь принадлежит тайтлу `title_id`. Переносит соответствие и запись источника,
/// пересобирает оба тайтла. Если у целевого тайтла уже есть другой id этого провайдера — ошибка (сначала разорвите ту привязку).
pub async fn pin(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    req: &PinRequest<'_>,
) -> Result<()> {
    let PinRequest {
        provider,
        external_id,
        title_id,
        note,
        by,
    } = *req;
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("{provider}:{external_id}"))
        .execute(&mut *tx)
        .await?;
    let exists: Option<i64> = sqlx::query_scalar("select id from catalog.titles where id = $1")
        .bind(title_id)
        .fetch_optional(&mut *tx)
        .await?;
    exists.context("title not found")?;
    let clash: Option<String> = sqlx::query_scalar(
        "select external_id from catalog.title_external_ids where title_id = $1 and provider = $2 and external_id <> $3",
    )
    .bind(title_id)
    .bind(provider)
    .bind(external_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(other) = clash {
        bail!("title {title_id} already has {provider} id {other}");
    }
    let old: Option<i64> = sqlx::query_scalar(
        "delete from catalog.title_external_ids where provider = $1 and media_type = $2 and external_id = $3 returning title_id",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(external_id)
    .fetch_optional(&mut *tx)
    .await?;
    sqlx::query("insert into catalog.title_external_ids (title_id, provider, media_type, external_id, origin) values ($1, $2, $3, $4, 'manual')")
        .bind(title_id)
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.match_overrides where provider = $1 and media_type = $2 and external_id = $3 and (kind = 'pin' or title_id = $4)")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(title_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("insert into catalog.match_overrides (kind, provider, media_type, external_id, title_id, note, created_by) values ('pin', $1, $2, $3, $4, $5, $6)")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(title_id)
        .bind(note)
        .bind(by)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update catalog.source_records set title_id = $4 where provider = $1 and media_type = $2 and external_id = $3")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(title_id)
        .execute(&mut *tx)
        .await?;
    // записи карантина по этому внешнему тайтлу закрыты ручным решением
    sqlx::query("update catalog.quarantine set status = 'resolved', resolved_at = now(), resolution = $4 where provider = $1 and media_type = $2 and external_id = $3 and status = 'open'")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(json!({ "pinned_title_id": title_id, "by": by }))
        .execute(&mut *tx)
        .await?;
    // если запись ждала в карантине без привязки, её данные берутся из карантина
    let quarantined: Option<Value> = sqlx::query_scalar(
        "select payload from catalog.quarantine where provider = $1 and media_type = $2 and external_id = $3 and payload is not null order by id desc limit 1",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(external_id)
    .fetch_optional(&mut *tx)
    .await?;
    let has_record: bool = sqlx::query_scalar("select exists (select 1 from catalog.source_records where provider = $1 and media_type = $2 and external_id = $3)")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .fetch_one(&mut *tx)
        .await?;
    if !has_record
        && let Some(payload) = quarantined
        && serde_json::from_value::<SourceTitle>(payload.clone()).is_ok()
    {
        sqlx::query("insert into catalog.source_records (provider, media_type, external_id, title_id, payload, payload_hash) values ($1, $2, $3, $4, $5, $6) on conflict do nothing")
            .bind(provider)
            .bind(MEDIA)
            .bind(external_id)
            .bind(title_id)
            .bind(&payload)
            .bind(payload_hash(&payload))
            .execute(&mut *tx)
            .await?;
    }
    rebuild(&mut tx, cfg, enabled, title_id).await?;
    if let Some(old) = old.filter(|o| *o != title_id) {
        rebuild(&mut tx, cfg, enabled, old).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Разрыв соответствия: внешний тайтл отвязывается, автоматическая привязка к этому тайтлу запрещается (`block`), тайтл пересобирается без его данных.
/// Следующий приём этой записи создаст отдельный тайтл или уйдёт в карантин. Возвращает id тайтла, от которого отвязали.
pub async fn unlink(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    provider: &str,
    external_id: &str,
    by: &str,
) -> Result<Option<i64>> {
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("{provider}:{external_id}"))
        .execute(&mut *tx)
        .await?;
    let title_id: Option<i64> = sqlx::query_scalar(
        "delete from catalog.title_external_ids where provider = $1 and media_type = $2 and external_id = $3 returning title_id",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(external_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(t) = title_id else {
        tx.commit().await?;
        return Ok(None);
    };
    sqlx::query("delete from catalog.match_overrides where kind = 'pin' and provider = $1 and media_type = $2 and external_id = $3")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("insert into catalog.match_overrides (kind, provider, media_type, external_id, title_id, note, created_by) values ('block', $1, $2, $3, $4, 'unlinked by hand', $5) on conflict do nothing")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .bind(t)
        .bind(by)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update catalog.source_records set title_id = null where provider = $1 and media_type = $2 and external_id = $3")
        .bind(provider)
        .bind(MEDIA)
        .bind(external_id)
        .execute(&mut *tx)
        .await?;
    rebuild(&mut tx, cfg, enabled, t).await?;
    tx.commit().await?;
    Ok(Some(t))
}

/// Удалить всё, что получено от провайдера (юридическое требование или отзыв Client ID): записи, соответствия по его id, события расписания,
/// карантин. Затронутые тайтлы пересобираются без этих данных. Возвращает число пересобранных тайтлов.
pub async fn purge_provider(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    provider: &str,
) -> Result<usize> {
    let mut tx = db.begin().await?;
    let titles: Vec<i64> = sqlx::query_scalar("select distinct title_id from catalog.source_records where provider = $1 and title_id is not null")
        .bind(provider)
        .fetch_all(&mut *tx)
        .await?;
    // Поля, значения которых пришли от этого провайдера (по `field_sources`), очищаются: «пустое поле ничего не стирает» при пересборке
    // здесь не годится. Обязательные `name_orig` и `release_status` остаются: на тайтл ссылается дневник.
    for (column, field, empty) in [
        ("name_ru", "name_ru", "null"),
        ("kind", "kind", "null"),
        ("episodes_total", "episodes_total", "null"),
        ("episodes_aired", "episodes_aired", "0"),
        ("duration_min", "duration_min", "null"),
        ("aired_on", "aired_on", "null"),
        ("score", "score", "null"),
        ("description", "description", "null"),
        ("poster_url", "poster", "null"),
        ("age_rating", "age_rating", "null"),
        ("members", "popularity", "0"),
        ("next_episode_at", "next_episode_at", "null"),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "update catalog.titles set {column} = {empty} where field_sources -> '{field}' ->> 'p' = $1"
        )))
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("delete from catalog.title_names where provider = $1")
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.source_records where provider = $1")
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.schedule_events where provider = $1")
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from catalog.quarantine where provider = $1")
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    // Соответствия по перекрёстным ссылкам остаются (это идентификаторы, а не данные провайдера); собственные id провайдера удаляются.
    sqlx::query("delete from catalog.title_external_ids where provider = $1 and origin in ('provider', 'manual')").bind(provider).execute(&mut *tx).await?;
    for t in &titles {
        rebuild(&mut tx, cfg, enabled, *t).await?;
    }
    tx.commit().await?;
    Ok(titles.len())
}
