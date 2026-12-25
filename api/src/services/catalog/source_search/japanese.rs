use super::*;

/// Источники, у которых берётся японское название для источников, ищущих только по нему, в порядке предпочтения. Shikimori понимает русский,
/// английский и ромадзи; Kitsu и AniList — английский и ромадзи; все отдают японское написание в записи. Берётся первый из допущенных к поиску,
/// так что без Shikimori запрос по-английски всё равно получает японское название.
pub(super) const RESOLVERS: [&str; 3] = ["shikimori", "kitsu", "anilist"];

/// Сколько первых результатов резолвера просматривается в поисках японского названия.
pub(super) const RESOLVE_TOP: usize = 3;

/// Есть ли в строке японские символы (хирагана, катакана, иероглифы): такой запрос источник с японским поиском понимает как есть.
pub fn looks_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c,
            '\u{3040}'..='\u{30ff}' // хирагана и катакана
            | '\u{31f0}'..='\u{31ff}' // расширение катаканы
            | '\u{3400}'..='\u{4dbf}' // иероглифы, расширение A
            | '\u{4e00}'..='\u{9fff}' // иероглифы
            | '\u{ff66}'..='\u{ff9f}' // полуширинная катакана
        )
    })
}

/// Японское написание для запроса к `source`, если сам запрос не японский: ищем у резолвера, из его первых результатов берём **самое короткое** японское
/// название (у продолжений оно длиннее названия первого сезона и начинается с него, а источник ищет по вхождению: короткое находит все сезоны).
/// Нет резолвера (не допущен политикой или это сам источник), он недоступен, ничего не нашёл или японского названия нет — запрос остаётся прежним.
/// Резолвер идёт обычным путём поиска: кеш, квота пользователя, объединение одинаковых запросов, скрытие 18+.
pub(in super::super) async fn japanese_query(
    state: &AppState,
    user_id: i64,
    source: &str,
    query: &str,
) -> String {
    // сами резолверы понимают запрос как есть: им японское название не нужно
    if RESOLVERS.contains(&source) || looks_japanese(query) {
        return query.to_string();
    }
    let cfg = state.providers.config();
    let Some(resolver) = RESOLVERS
        .into_iter()
        .find(|r| cfg.searchable().iter().any(|s| s.code == *r))
    else {
        return query.to_string();
    };
    // рекурсия через search: Box::pin разрывает бесконечный тип будущего
    let found = Box::pin(search(
        state,
        user_id,
        Request {
            media: MediaType::Anime,
            source: Some(resolver),
            query,
            page: Some(1),
            limit: Some(RESOLVE_TOP as i64),
            group_franchises: false,
        },
    ))
    .await;
    let Ok(page) = found else {
        return query.to_string();
    };
    if page.status != SearchStatus::Ok {
        return query.to_string();
    }
    let best = page
        .items
        .iter()
        .take(RESOLVE_TOP)
        .flat_map(|h| h.names.iter())
        .map(|n| n.name.trim())
        .filter(|n| !n.is_empty() && looks_japanese(n))
        .min_by_key(|n| n.chars().count());
    match best {
        Some(ja) => {
            tracing::debug!(
                source,
                resolved = ja,
                "cross search: japanese title from {resolver}"
            );
            ja.to_string()
        }
        None => query.to_string(),
    }
}

/// Сколько составов франшиз узнаётся на странице результатов в режиме «по франшизам»: оставшиеся строки остаются отдельными (открывают состав по нажатию).
pub(super) const RESOLVE_LOOKUPS: usize = 4;

/// Склеивает результаты одной франшизы у источников без ключа франшизы в поиске: для первого неразобранного результата узнаётся состав его франшизы,
/// результаты, входящие в него, получают общий `group_key` (`<источник>:<ключ франшизы>`). Так два сезона в выдаче AniLiberty становятся одной строкой «по франшизам».
pub(super) async fn resolve_lookup_groups(state: &AppState, source: &str, hits: &mut [SourceHit]) {
    let mut lookups = 0;
    for i in 0..hits.len() {
        if hits[i].group_key.is_some() {
            continue;
        }
        if lookups >= RESOLVE_LOOKUPS {
            break;
        }
        lookups += 1;
        let Some((key, ids)) =
            super::super::franchise::composition(state, source, &hits[i].external_id).await
        else {
            continue;
        };
        let group_key = format!("{source}:{key}");
        for h in hits.iter_mut() {
            if h.group_key.is_none() && ids.contains(&h.external_id) {
                h.group_key = Some(group_key.clone());
            }
        }
    }
}
