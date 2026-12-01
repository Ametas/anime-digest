use super::*;
use crate::services::providers::ProviderSettings;

/// Результат сопоставления записи источника с тайтлом каталога.
pub(super) enum Resolution {
    /// Тайтл найден или создан; `was_linked` — запись уже была привязана к нему по своему id.
    Matched {
        title_id: i64,
        created: bool,
        was_linked: bool,
    },
    /// Запись не принята: она ушла в карантин (внутри — исход для вызывающего).
    Parked(Outcome),
}

/// Сопоставление: ручное закрепление → существующее соответствие → перекрёстные id (без запрещённых `block`) → новый тайтл.
pub(super) async fn resolve_title(
    tx: &mut PgConnection,
    rec: &SourceTitle,
    settings: &ProviderSettings,
    payload: &Value,
) -> Result<Resolution> {
    let provider = rec.provider.as_str();
    let ext = rec.external_id.as_str();
    let pinned: Option<i64> = sqlx::query_scalar(
        "select title_id from catalog.match_overrides where kind = 'pin' and provider = $1 and media_type = $2 and external_id = $3",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
    .fetch_optional(&mut *tx)
    .await?;
    let existing: Option<i64> = sqlx::query_scalar(
        "select title_id from catalog.title_external_ids where provider = $1 and media_type = $2 and external_id = $3",
    )
    .bind(provider)
    .bind(MEDIA)
    .bind(ext)
    .fetch_optional(&mut *tx)
    .await?;
    let candidates = cross_candidates(&mut *tx, rec).await?;

    if let Some(t) = pinned.or(existing) {
        // перекрёстный id указывает на другой тайтл: чужую привязку не делаем, а разбор оставляем человеку
        let others: Vec<i64> = candidates.iter().copied().filter(|c| *c != t).collect();
        if !others.is_empty() {
            quarantine(
                &mut *tx,
                provider,
                ext,
                QuarantineKind::IdConflict,
                "cross id points to another title; kept the existing mapping",
                title_refs(&others),
                payload,
            )
            .await?;
        }
        return Ok(Resolution::Matched {
            title_id: t,
            created: false,
            was_linked: existing == Some(t),
        });
    }
    match candidates.as_slice() {
        [] => create_or_park(tx, rec, settings, payload).await,
        [t] => {
            let own: Option<String> = sqlx::query_scalar(
                "select external_id from catalog.title_external_ids where title_id = $1 and provider = $2",
            )
            .bind(t)
            .bind(provider)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(own) = own.filter(|o| o != ext) {
                return parked(
                    tx,
                    rec,
                    QuarantineKind::IdConflict,
                    &format!("title {t} already has {provider} id {own}"),
                    json!([{ "title_id": t }]),
                    payload,
                )
                .await;
            }
            Ok(Resolution::Matched {
                title_id: *t,
                created: false,
                was_linked: false,
            })
        }
        many => {
            parked(
                tx,
                rec,
                QuarantineKind::IdConflict,
                "cross ids point to different titles",
                title_refs(many),
                payload,
            )
            .await
        }
    }
}

/// Тайтлы, на которые указывают перекрёстные id записи (кроме запрещённых вручную).
async fn cross_candidates(tx: &mut PgConnection, rec: &SourceTitle) -> Result<Vec<i64>> {
    let providers: Vec<&str> = rec.cross_ids.iter().map(|c| c.provider.as_str()).collect();
    let ids: Vec<&str> = rec.cross_ids.iter().map(|c| c.id.as_str()).collect();
    Ok(sqlx::query_scalar(
        "select distinct e.title_id
         from catalog.title_external_ids e
         join unnest($1::text[], $2::text[]) as c(p, i) on e.provider = c.p and e.external_id = c.i
         where e.media_type = $3
           and not exists (select 1 from catalog.match_overrides b
                           where b.kind = 'block' and b.provider = $4 and b.media_type = $3 and b.external_id = $5 and b.title_id = e.title_id)
         order by 1",
    )
    .bind(&providers)
    .bind(&ids)
    .bind(MEDIA)
    .bind(&rec.provider)
    .bind(&rec.external_id)
    .fetch_all(&mut *tx)
    .await?)
}

/// Общих id нет: создаём новый тайтл, если запись пригодна для показа, нет похожих и источнику это разрешено; иначе карантин.
async fn create_or_park(
    tx: &mut PgConnection,
    rec: &SourceTitle,
    settings: &ProviderSettings,
    payload: &Value,
) -> Result<Resolution> {
    if !rec.is_displayable() {
        return parked(
            tx,
            rec,
            QuarantineKind::ParseError,
            "record has no name or release status",
            json!([]),
            payload,
        )
        .await;
    }
    let similar = similar_titles(&mut *tx, rec).await?;
    if similar.as_array().is_some_and(|a| !a.is_empty()) {
        return parked(
            tx,
            rec,
            QuarantineKind::AmbiguousMatch,
            "no shared id, but similar titles exist",
            similar,
            payload,
        )
        .await;
    }
    if !settings.can_create_titles {
        return parked(
            tx,
            rec,
            QuarantineKind::UnknownEntity,
            "title is not in the catalog and this provider cannot create titles",
            json!([]),
            payload,
        )
        .await;
    }
    Ok(Resolution::Matched {
        title_id: create_title(&mut *tx, rec).await?,
        created: true,
        was_linked: false,
    })
}

/// Кладёт запись в карантин и сообщает вызывающему, что тайтла нет.
async fn parked(
    tx: &mut PgConnection,
    rec: &SourceTitle,
    kind: QuarantineKind,
    detail: &str,
    candidates: Value,
    payload: &Value,
) -> Result<Resolution> {
    let outcome = quarantined(
        &mut *tx,
        &rec.provider,
        &rec.external_id,
        kind,
        detail,
        candidates,
        payload,
    )
    .await?;
    Ok(Resolution::Parked(outcome))
}

fn title_refs(ids: &[i64]) -> Value {
    json!(
        ids.iter()
            .map(|id| json!({ "title_id": id }))
            .collect::<Vec<_>>()
    )
}
