use super::*;
use crate::services::catalog::chapters;

pub(in crate::services) fn official_name(code: &str) -> &'static str {
    match code {
        "shikimori" => "Shikimori",
        "anilist" => "AniList",
        "mal" => "MyAnimeList",
        "anilibria" => "AniLiberty",
        "annict" => "Annict",
        "kitsu" => "Kitsu",
        "yummyanime" => "YummyAnime",
        "mangaupdates" => "MangaUpdates",
        _ => "",
    }
}

/// Источник, где искать, если его не назвали: для манги — выбранный, если у него она есть, иначе первый такой.
pub(super) async fn fallback(
    state: &AppState,
    user_id: i64,
    media: MediaType,
) -> Result<Option<String>, ApiError> {
    let list = sources(state, user_id).await?;
    if media.is_anime() {
        return Ok(list.default_source);
    }
    let with_manga: Vec<String> = list
        .sources
        .into_iter()
        .filter(|s| s.manga)
        .map(|s| s.code)
        .collect();
    Ok(list
        .default_source
        .filter(|d| with_manga.contains(d))
        .or_else(|| with_manga.into_iter().next()))
}

/// Источники поиска. По умолчанию — тот, что человек выбрал в настройках; не выбрал или он сейчас не допущен — общий.
pub async fn sources(state: &AppState, user_id: i64) -> Result<SourceList, ApiError> {
    let cfg = state.providers.config();
    let own = personal::load(&state.db, cfg, user_id).await?;
    let sources: Vec<SourceInfo> = cfg
        .searchable()
        .into_iter()
        .filter(|s| own.offers(s.code))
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
                manga: cfg.manga.get() && p.manga().is_some(),
            })
        })
        .collect();
    let default_source = [own.preferred(), cfg.default_search().map(|d| d.code)]
        .into_iter()
        .flatten()
        .find(|code| sources.iter().any(|s| s.code == *code))
        .map(str::to_string)
        .or_else(|| sources.first().map(|s| s.code.clone()));
    Ok(SourceList {
        sources,
        default_source,
        manga: cfg.manga.get(),
        chapters: chapters::is_enabled(cfg),
    })
}
