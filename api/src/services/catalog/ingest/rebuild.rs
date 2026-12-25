use super::*;

/// Пересобирает тайтл из сохранённых записей (без сети) и записывает результат.
pub async fn rebuild(
    tx: &mut PgConnection,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    title_id: i64,
) -> Result<Merged> {
    let current = load_current(tx, title_id).await?;
    let media = current.media;
    let records = load_records(tx, title_id).await?;
    let merged = merge::merge(&current, &records, cfg, enabled);

    let ids: Vec<(String, String)> = sqlx::query_as(
        "select provider, external_id from catalog.title_external_ids where title_id = $1 and media_type = $2",
    )
    .bind(title_id)
    .bind(media.as_str())
    .fetch_all(&mut *tx)
    .await?;
    let numeric = |p: &str| {
        ids.iter()
            .find(|(q, _)| q == p)
            .and_then(|(_, id)| id.parse::<i64>().ok())
    };

    sqlx::query(
        "update catalog.titles set
             name_ru = $2, name_orig = $3, kind = $4, release_status = $5, episodes_total = $6, episodes_aired = $7,
             duration_min = $8, aired_on = $9, next_episode_at = $10, score = $11, description = $12, poster_url = $13,
             age_rating = $14, members = $15, is_adult = $16, field_sources = $17, merged_at = now(), synced_at = now(),
             shikimori_id = $18, mal_id = $19, anilist_id = $20,
             chapters_total = $21, volumes_total = $22
         where id = $1",
    )
    .bind(title_id)
    .bind(&merged.name_ru)
    .bind(&merged.name_orig)
    .bind(&merged.kind)
    .bind(&merged.release_status)
    .bind(merged.episodes_total)
    .bind(merged.episodes_aired)
    .bind(merged.duration_min)
    .bind(merged.aired_on)
    .bind(merged.next_episode_at)
    .bind(merged.score)
    .bind(&merged.description)
    .bind(&merged.poster_url)
    .bind(&merged.age_rating)
    .bind(merged.members)
    .bind(merged.is_adult)
    .bind(&merged.field_sources)
    .bind(numeric("shikimori"))
    .bind(numeric("mal"))
    .bind(numeric("anilist"))
    .bind(merged.chapters_total)
    .bind(merged.volumes_total)
    .execute(&mut *tx)
    .await?;

    // названия: набор заменяется целиком
    let names: Vec<&str> = merged.names.iter().map(|n| n.name.as_str()).collect();
    sqlx::query("delete from catalog.title_names where title_id = $1 and name <> all($2)")
        .bind(title_id)
        .bind(&names)
        .execute(&mut *tx)
        .await?;
    for n in &merged.names {
        sqlx::query(
            "insert into catalog.title_names (title_id, name, lang, kind, provider) values ($1, $2, $3, $4, $5)
             on conflict (title_id, name) do update set kind = excluded.kind, lang = excluded.lang, provider = excluded.provider",
        )
        .bind(title_id)
        .bind(&n.name)
        .bind(&n.lang)
        .bind(n.kind.as_str())
        .bind(&n.provider)
        .execute(&mut *tx)
        .await?;
    }

    // жанры: канонические, набор заменяется целиком
    let mut genre_ids = BTreeSet::new();
    for (provider, entry) in &merged.genres {
        if let Some(id) = resolve_genre(&mut *tx, provider, entry).await? {
            genre_ids.insert(id);
        }
    }
    let genre_ids: Vec<i64> = genre_ids.into_iter().collect();
    sqlx::query("delete from catalog.title_genres where title_id = $1 and genre_id <> all($2)")
        .bind(title_id)
        .bind(&genre_ids)
        .execute(&mut *tx)
        .await?;
    sqlx::query("insert into catalog.title_genres (title_id, genre_id) select $1, unnest($2::bigint[]) on conflict do nothing")
        .bind(title_id)
        .bind(&genre_ids)
        .execute(&mut *tx)
        .await?;
    Ok(merged)
}

/// Пересобрать один тайтл из сохранённых записей (после изменения конфигурации, ручной правки, `purge`).
pub async fn remerge_title(
    db: &PgPool,
    cfg: &ProvidersConfig,
    enabled: &(dyn Fn(&str) -> bool + Sync),
    title_id: i64,
) -> Result<()> {
    let mut tx = db.begin().await?;
    rebuild(&mut tx, cfg, enabled, title_id).await?;
    tx.commit().await?;
    Ok(())
}
