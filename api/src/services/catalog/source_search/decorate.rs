use super::*;

pub(in super::super) fn group_by_franchise(
    items: &[SourceHit],
    lookup: bool,
) -> Vec<FranchiseGroup> {
    let mut groups: Vec<FranchiseGroup> = Vec::new();
    // лучший по виду участник каждой группы (по нему называется группа и открывается франшиза): ТВ-сериал раньше спешла, клипа и саундтрека
    let mut best: Vec<u8> = Vec::new();
    for h in items {
        let rank = crate::services::diary::groups::primary_rank(h.kind.as_deref());
        let pos = h
            .group_key
            .as_ref()
            .and_then(|k| groups.iter().position(|g| g.group_key.as_ref() == Some(k)));
        match pos {
            Some(i) => {
                let g = &mut groups[i];
                g.titles += 1;
                g.in_diary += i64::from(h.in_diary.is_some());
                if rank < best[i] {
                    best[i] = rank;
                    g.name = h.display_name.clone();
                    g.external_id = h.external_id.clone();
                    g.title_id = h.title_id;
                }
            }
            None => {
                best.push(rank);
                groups.push(FranchiseGroup {
                    group_key: h.group_key.clone(),
                    name: h.display_name.clone(),
                    titles: 1,
                    in_diary: i64::from(h.in_diary.is_some()),
                    source: h.source.clone(),
                    external_id: h.external_id.clone(),
                    franchise_id: None,
                    title_id: h.title_id,
                    lookup: lookup && h.group_key.is_none(),
                })
            }
        }
    }
    groups
}

pub(super) fn empty_page(
    settings: &ProviderSettings,
    page: i64,
    status: SearchStatus,
    retryable: bool,
    retry_after: Option<u64>,
) -> SourceSearchPage {
    SourceSearchPage {
        source: settings.code.to_string(),
        status,
        retryable,
        retry_after_secs: retry_after,
        page,
        has_more: false,
        cached: false,
        attribution: settings.attribution.clone(),
        items: Vec::new(),
        franchises: Vec::new(),
    }
}

pub(in super::super) async fn user_language(db: &PgPool, user_id: i64) -> String {
    sqlx::query_scalar::<_, String>("select language from hub.users where id = $1")
        .bind(user_id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Собственный и перекрёстные идентификаторы записи: пары (источник, id) для сопоставления с каталогом.
pub(super) fn identity_pairs(t: &SourceTitle) -> Vec<(String, String)> {
    let mut pairs = vec![(t.provider.clone(), t.external_id.clone())];
    for c in &t.cross_ids {
        let p = (c.provider.clone(), c.id.clone());
        if !pairs.contains(&p) {
            pairs.push(p);
        }
    }
    pairs
}

#[derive(sqlx::FromRow)]
pub(super) struct Mapped {
    pub(super) provider: String,
    pub(super) external_id: String,
    pub(super) title_id: i64,
    pub(super) is_adult: bool,
    pub(super) is_hidden: bool,
    pub(super) verified: bool,
    pub(super) has_dub: bool,
    pub(super) status: Option<Status>,
}

/// Результаты → единый формат: скрытие 18+, сопоставление с каталогом и дневником, `can_add`, название для показа.
pub(in super::super) async fn decorate(
    state: &AppState,
    cfg: &ProvidersConfig,
    settings: &ProviderSettings,
    user_id: i64,
    lang: &str,
    media: MediaType,
    items: Vec<SourceTitle>,
) -> Result<Vec<SourceHit>, ApiError> {
    let items: Vec<SourceTitle> = items
        .into_iter()
        .filter(|t| !t.names.is_empty() && !merge::hidden_in_live_search(t, cfg))
        .collect();
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let pairs: Vec<(String, String)> = items.iter().flat_map(identity_pairs).collect();
    let (providers, ids): (Vec<String>, Vec<String>) = pairs.into_iter().unzip();
    let mapped: Vec<Mapped> = sqlx::query_as(
        "select e.provider, e.external_id, e.title_id, t.is_adult, t.is_hidden, (t.synced_at is not null) as verified,
                exists (select 1 from catalog.title_external_ids a where a.title_id = e.title_id and a.provider = 'anilibria') as has_dub,
                d.status
         from catalog.title_external_ids e
         join catalog.titles t on t.id = e.title_id
         left join diary.entries d on d.user_id = $3 and d.title_id = e.title_id
         where e.media_type = $4
           and (e.provider, e.external_id) in (select * from unnest($1::text[], $2::text[]))",
    )
    .bind(&providers)
    .bind(&ids)
    .bind(user_id)
    .bind(media.as_str())
    .fetch_all(&state.db)
    .await?;

    let mut out = Vec::with_capacity(items.len());
    for t in items {
        let pairs = identity_pairs(&t);
        // свой идентификатор важнее перекрёстного; порядок пар уже такой
        let found = pairs.iter().find_map(|(p, id)| {
            mapped
                .iter()
                .find(|m| &m.provider == p && &m.external_id == id)
        });
        // тайтл каталога 18+ или скрыт: в результатах его нет
        if found.is_some_and(|m| visibility::is_excluded(m.is_adult, m.is_hidden)) {
            continue;
        }
        let known = found.filter(|m| m.verified);
        let (can_add, reason) = can_add(state, settings, &t, known.is_some());
        let names: Vec<HitName> = t
            .names
            .iter()
            .map(|n: &NameEntry| HitName {
                name: n.name.clone(),
                lang: n.lang.clone(),
                kind: n.kind.as_str().to_string(),
            })
            .collect();
        let shown = display_name(&t.names, lang).unwrap_or_default().to_string();
        out.push(SourceHit {
            source: t.provider.clone(),
            external_id: t.external_id.clone(),
            display_name: shown,
            names,
            kind: t.kind.clone(),
            year: t.aired_on.map(|d| chrono::Datelike::year(&d)).or(t.year),
            episodes_total: t.episodes_total,
            age_rating: t.age_rating.clone(),
            image_url: (settings.images == ImagePolicy::Hotlink)
                .then(|| t.poster_url.clone())
                .flatten(),
            title_id: found.map(|m| m.title_id).filter(|_| known.is_some()),
            in_diary: found.and_then(|m| m.status),
            can_add,
            can_add_reason: reason.map(str::to_string),
            dub_subscription_available: dub_available(
                cfg,
                &t.provider,
                known.is_some_and(|m| m.has_dub),
            ),
            // слаг франшизы у манги общий с аниме и увёл бы в его состав
            group_key: t
                .franchise
                .as_ref()
                .filter(|_| media.is_anime())
                .map(|f| format!("{}:{f}", t.provider)),
            side_story: false,
            manga: (media == MediaType::Manga).then_some(MangaBrief {
                chapters_total: t.chapters_total,
                volumes_total: t.volumes_total,
            }),
        });
    }
    Ok(out)
}

/// Можно ли добавить результат в дневник и если нет — почему. Тайтл, который уже есть в каталоге, добавляется всегда.
pub(in super::super) fn can_add(
    state: &AppState,
    settings: &ProviderSettings,
    t: &SourceTitle,
    in_catalog: bool,
) -> (bool, Option<&'static str>) {
    if in_catalog {
        return (true, None);
    }
    if !settings.store_on_add {
        return (false, Some("store_on_add_disabled"));
    }
    if settings.can_create_titles && t.creation_status().is_some() {
        return (true, None);
    }
    // источник сам тайтлы не создаёт: нужен перекрёстный идентификатор у источника, которому можно и который доступен
    let cfg = state.providers.config();
    let resolvable = creation_candidates(t).iter().any(|(provider, _)| {
        cfg.settings(provider)
            .is_some_and(|s| s.enabled.get() && s.can_create_titles && s.store_on_add)
            && state.providers.get(provider).is_some()
    });
    if resolvable {
        (true, None)
    } else {
        (false, Some("no_creatable_id"))
    }
}

/// Подписка на озвучку предлагается, только если функция включена, источник расписания озвучки (AniLiberty) допущен и он знает этот тайтл.
pub(super) fn dub_available(cfg: &ProvidersConfig, source: &str, mapped_has_dub: bool) -> bool {
    cfg.dub_subscriptions.get()
        && cfg.settings("anilibria").is_some_and(|s| s.enabled.get())
        && (source == "anilibria" || mapped_has_dub)
}
