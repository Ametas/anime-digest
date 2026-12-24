use super::*;

pub(in super::super) fn official_name(code: &str) -> &'static str {
    match code {
        "shikimori" => "Shikimori",
        "anilist" => "AniList",
        "mal" => "MyAnimeList",
        "anilibria" => "AniLiberty",
        "annict" => "Annict",
        "kitsu" => "Kitsu",
        "yummyanime" => "YummyAnime",
        _ => "",
    }
}

/// Источники поиска. По умолчанию — тот, что человек выбрал в настройках; не выбрал или он сейчас не допущен — общий.
pub async fn sources(state: &AppState, user_id: i64) -> Result<SourceList, ApiError> {
    let cfg = state.providers.config();
    let sources: Vec<SourceInfo> = cfg
        .searchable()
        .into_iter()
        .filter_map(|s| {
            let p = state.providers.get(s.code)?;
            let capabilities = p.capabilities();
            capabilities.search.then(|| SourceInfo {
                code: s.code.to_string(),
                name: official_name(s.code).to_string(),
                policy: s.status,
                capabilities,
                attribution: s.attribution.clone(),
                images: s.images == ImagePolicy::Hotlink,
                store_on_add: s.store_on_add,
                page_size: DEFAULT_PAGE_SIZE,
            })
        })
        .collect();
    let own = personal::load(&state.db, cfg, user_id).await?;
    let default_source = [own.preferred(), cfg.default_search().map(|d| d.code)]
        .into_iter()
        .flatten()
        .find(|code| sources.iter().any(|s| s.code == *code))
        .map(str::to_string)
        .or_else(|| sources.first().map(|s| s.code.clone()));
    Ok(SourceList {
        sources,
        default_source,
    })
}
