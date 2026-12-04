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

/// Пары (источник, id), по которым запись можно найти в каталоге: её перекрёстные id и собственный id источника-«двойника». Id Shikimori равен id MyAnimeList
/// (так устроен Shikimori), поэтому «MAL X» находит и тайтл с «Shikimori X» и наоборот, даже если запись источника назвала только одно из двух.
/// Пары самого источника записи не нужны: они разобраны отдельно (`existing`). Единственное место этого правила для сопоставления.
fn lookup_pairs(rec: &SourceTitle) -> Vec<(String, String)> {
    let twin = |provider: &str| match provider {
        "mal" => Some("shikimori"),
        "shikimori" => Some("mal"),
        _ => None,
    };
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut add = |provider: &str, id: &str| {
        if provider != rec.provider && !pairs.iter().any(|(p, i)| p == provider && i == id) {
            pairs.push((provider.to_string(), id.to_string()));
        }
    };
    for c in &rec.cross_ids {
        add(&c.provider, &c.id);
        if let Some(t) = twin(&c.provider) {
            add(t, &c.id);
        }
    }
    if let Some(t) = twin(&rec.provider) {
        add(t, &rec.external_id);
    }
    pairs
}

/// Тайтлы, на которые указывают перекрёстные id записи (кроме запрещённых вручную).
async fn cross_candidates(tx: &mut PgConnection, rec: &SourceTitle) -> Result<Vec<i64>> {
    let pairs = lookup_pairs(rec);
    let providers: Vec<&str> = pairs.iter().map(|(p, _)| p.as_str()).collect();
    let ids: Vec<&str> = pairs.iter().map(|(_, i)| i.as_str()).collect();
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
    if !settings.can_create_titles || rec.creation_status().is_none() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::providers::CrossId;

    fn rec(provider: &str, id: &str, cross: &[(&str, &str)]) -> SourceTitle {
        SourceTitle {
            provider: provider.into(),
            external_id: id.into(),
            cross_ids: cross
                .iter()
                .map(|(p, i)| CrossId {
                    provider: (*p).into(),
                    id: (*i).into(),
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_mal_id_also_finds_the_shikimori_title_and_the_other_way_round() {
        let sorted = |mut v: Vec<(String, String)>| {
            v.sort();
            v
        };
        let p = |a: &str, b: &str| (a.to_string(), b.to_string());
        // Kitsu назвал только MAL: Shikimori с тем же номером тоже кандидат
        assert_eq!(
            sorted(lookup_pairs(&rec(
                "kitsu",
                "7",
                &[("mal", "20"), ("anilist", "9")]
            ))),
            vec![p("anilist", "9"), p("mal", "20"), p("shikimori", "20")]
        );
        // YummyAnime назвал только Shikimori: кандидат и MAL
        assert_eq!(
            sorted(lookup_pairs(&rec("yummyanime", "3", &[("shikimori", "5")]))),
            vec![p("mal", "5"), p("shikimori", "5")]
        );
        // собственный id Shikimori — это MAL того же номера; пара самого источника не нужна
        assert_eq!(
            lookup_pairs(&rec("shikimori", "11", &[("mal", "11")])),
            vec![p("mal", "11")]
        );
        assert!(lookup_pairs(&rec("annict", "1", &[])).is_empty());
    }
}
