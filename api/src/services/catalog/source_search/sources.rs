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

pub fn sources(state: &AppState) -> SourceList {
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
    let default_source = cfg
        .default_search()
        .filter(|d| sources.iter().any(|s| s.code == d.code))
        .map(|d| d.code.to_string())
        .or_else(|| sources.first().map(|s| s.code.clone()));
    SourceList {
        sources,
        default_source,
    }
}
