use super::*;

/// Скачивает весь публичный список в снимок. `None` — готово, `Some` — задачу надо остановить.
pub(super) async fn load_list(
    db: &PgPool,
    provider: &dyn Provider,
    job: &Claimed,
) -> Result<Option<Outcome>> {
    let page = match provider
        .user_list(Call::worker(), &job.external_username)
        .await
    {
        Ok(p) => p,
        Err(e) => return Ok(Some(stop_for(e))),
    };
    for bad in &page.bad {
        tracing::warn!(job = %job.id, external_id = ?bad.external_id, error = %bad.error, "list entry cannot be read, skipped");
    }
    if page.items.is_empty() {
        return Ok(Some(Outcome::Failed("empty_list")));
    }

    let mut tx = db.begin().await?;
    import_snapshot::write(&mut tx, job.id, provider.list_id_space(), &page.items).await?;
    tx.commit().await?;
    Ok(None)
}
