//! Разбор ответов Shikimori на сохранённых образцах.

#[test]
fn similar_keeps_the_source_order_of_ids() {
    let json =
        serde_json::json!([{"id": 11757, "name": "SAO"}, {"id": "z52299"}, {"name": "без id"}]);
    assert_eq!(super::parse_similar(&json).unwrap(), ["11757", "z52299"]);
    assert!(super::parse_similar(&serde_json::json!({"error": 1})).is_err());
}

use super::*;

const SEARCH: &str = include_str!("../../../../tests/fixtures/providers/shikimori_search.json");
const IDS: &str = include_str!("../../../../tests/fixtures/providers/shikimori_ids.json");
const BASE: &str = "https://shikimori.io";

fn search() -> Page<SourceTitle> {
    parse_page(&serde_json::from_str(SEARCH).unwrap(), BASE).unwrap()
}

#[test]
fn live_search_fixture_is_mapped_to_the_canonical_form() {
    let page = search();
    assert_eq!(page.items.len(), 3);
    assert!(page.bad.is_empty());
    let t = page
        .items
        .iter()
        .find(|t| t.external_id == "52299")
        .unwrap();
    assert_eq!(t.provider, "shikimori");
    assert_eq!(t.kind.as_deref(), Some("tv"));
    assert_eq!(t.release_status, Some(ReleaseStatus::Released));
    assert_eq!(t.episodes_total, Some(12));
    assert_eq!(t.franchise.as_deref(), Some("solo_leveling"));
    assert_eq!(t.cross_id("mal"), Some("52299"));
    assert_eq!(t.adult, Some(false));
    assert!(
        t.names
            .iter()
            .any(|n| n.kind == NameKind::Main && n.name == "Поднятие уровня в одиночку")
    );
    assert!(
        t.poster_url
            .as_deref()
            .is_some_and(|p| p.starts_with("https://"))
    );
    assert!(t.score.is_some() && t.description.is_some() && !t.genres.is_empty());
    assert_eq!(t.url.as_deref(), Some("https://shikimori.io/animes/52299"));
    assert!(t.is_displayable());
}

#[test]
fn ids_fixture_parses_and_every_record_has_a_mal_cross_id() {
    let page = parse_page(&serde_json::from_str(IDS).unwrap(), BASE).unwrap();
    assert_eq!(page.items.len(), 2);
    assert!(
        page.items
            .iter()
            .all(|t| t.cross_id("mal") == Some(t.external_id.as_str()))
    );
}

#[test]
fn graphql_errors_are_a_failure_and_empty_data_too() {
    let err = parse_page(
        &json!({"errors": [{"message": "Field 'x' doesn't exist"}]}),
        BASE,
    )
    .unwrap_err();
    assert!(matches!(err, ProviderError::Unavailable(m) if m.contains("doesn't exist")));
    assert!(parse_page(&json!({"data": {}}), BASE).is_err());
    assert!(parse_page(&json!({}), BASE).is_err());
}

#[test]
fn broken_records_go_to_bad_and_the_rest_survive() {
    let json = json!({"data": {"animes": [
        {"id": "1", "name": "Ok", "status": "released", "brand_new": [1, 2]},
        {"id": "2"},
        {"name": "No id"},
        {"id": "bad id!", "name": "X"},
        {"id": "z3", "name": "Prefixed", "status": "teapot", "episodes": "many", "score": "x"}
    ]}});
    let page = parse_page(&json, BASE).unwrap();
    assert_eq!(
        page.items
            .iter()
            .map(|t| t.external_id.as_str())
            .collect::<Vec<_>>(),
        ["1", "z3"]
    );
    assert_eq!(page.bad.len(), 3);
    let z = &page.items[1];
    assert_eq!(
        z.release_status, None,
        "неизвестный статус не придумывается"
    );
    assert_eq!(z.episodes_total, None);
    assert!(!z.is_displayable());
}

#[test]
fn adult_votes_come_from_censorship_rating_and_genres() {
    let base = json!({"id": "9", "name": "T", "status": "released"});
    let mut censored = base.clone();
    censored["isCensored"] = json!(true);
    assert_eq!(parse_title(&censored, BASE).unwrap().adult, Some(true));
    let mut rx = base.clone();
    rx["rating"] = json!("rx");
    assert_eq!(parse_title(&rx, BASE).unwrap().adult, Some(true));
    let mut genre = base.clone();
    genre["genres"] = json!([{"id": "12", "name": "Hentai", "russian": "Хентай"}]);
    assert_eq!(parse_title(&genre, BASE).unwrap().adult, Some(true));
    let mut r_plus = base.clone();
    r_plus["rating"] = json!("r_plus");
    assert_eq!(
        parse_title(&r_plus, BASE).unwrap().adult,
        Some(false),
        "r_plus учитывает слияние по настройке"
    );
    assert_eq!(
        parse_title(&r_plus, BASE).unwrap().age_rating.as_deref(),
        Some("r_plus")
    );
}

#[test]
fn episodes_zero_means_unknown_and_missing_poster_is_dropped() {
    let t = parse_title(
        &json!({"id": "21", "name": "One Piece", "status": "ongoing", "episodes": 0, "episodesAired": 1100,
                "poster": {"originalUrl": "/assets/globals/missing_original.jpg"}}),
        BASE,
    )
    .unwrap();
    assert_eq!(t.episodes_total, None);
    assert_eq!(t.episodes_aired, Some(1100));
    assert_eq!(t.poster_url, None);
}

#[test]
fn user_rates_are_mapped_and_unknown_statuses_are_bad() {
    let rate = |v: Value| parse_rate(&v);
    let e = rate(json!({"anime": {"id": 202}, "status": "rewatching", "score": 9, "episodes": 4, "text": " hi "})).unwrap();
    assert_eq!(
        (
            e.external_id.as_str(),
            e.status,
            e.progress,
            e.rating,
            e.note.as_deref()
        ),
        ("202", ListStatus::Watching, 4, Some(9), Some("hi"))
    );
    assert_eq!(
        rate(json!({"anime": {"id": 1}, "status": "planned", "score": 0, "episodes": 0}))
            .unwrap()
            .rating,
        None
    );
    assert!(rate(json!({"anime": {"id": 1}, "status": "weird"})).is_err());
    assert!(rate(json!({"status": "planned"})).is_err());
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/providers/shikimori_user_rates.json"
    ))
    .unwrap();
    assert!(fixture["data"]["userRates"].as_array().is_some());
}

#[test]
fn the_russian_edition_gives_a_second_name_unless_it_only_repeats_the_first() {
    let names = |russian: &str, licensed: &str| -> Vec<String> {
        let el = serde_json::json!({"id": "1", "name": "Orig", "russian": russian, "licenseNameRu": licensed, "status": "released"});
        let title = parse_title(&el, "https://shikimori.example").unwrap();
        title.names.into_iter().map(|n| n.name).collect()
    };
    assert_eq!(
        names("Ван-Пис", "One Piece. Большой куш"),
        ["Ван-Пис", "Orig", "One Piece. Большой куш"]
    );
    for repeated in ["Атака титанов 3", "Атака титанов 3. Часть 2"] {
        assert_eq!(
            names("Атака титанов 3. Часть 2", repeated),
            ["Атака титанов 3. Часть 2", "Orig"]
        );
    }
}

#[test]
fn nicknames_are_percent_encoded_and_ids_are_sanitized() {
    assert_eq!(encode_segment("a b/c?"), "a%20b%2Fc%3F");
    assert_eq!(encode_segment("ё"), "%D1%91");
    assert_eq!(
        clean_ids(&[
            "21".into(),
            "z5".into(),
            "1,2".into(),
            "".into(),
            "a b".into()
        ]),
        ["21", "z5"]
    );
}

#[test]
fn news_keep_only_records_of_the_asked_kind_without_markup() {
    let raw = json!([
        {"id": 5, "topic_title": "Анонс «X»", "linked_type": "Anime", "linked_id": 63751, "comments_count": 38,
         "body": "Сериал «[anime=63751]Кресло[/anime]» получит [b]второй сезон[/b].\n\n[replies=143]",
         "tags": ["Аниме", "анонс"], "created_at": "2026-12-21T11:28:43.300+03:00"},
        {"id": 6, "topic_title": "Манга", "linked_type": "Manga", "linked_id": 1, "body": "x", "created_at": "2026-12-21T11:28:43+03:00"},
        {"id": 7, "topic_title": "Без привязки", "linked_type": null, "body": "x", "created_at": "2026-12-21T11:28:43+03:00"},
    ]);
    let news = parse_news(&raw, MediaType::Anime, "https://source.example").unwrap();
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].body, "Сериал «Кресло» получит второй сезон.");
    assert_eq!(
        (news[0].external_id.as_str(), news[0].comments),
        ("63751", 38)
    );
    assert_eq!(news[0].tags, ["аниме", "анонс"]);
    assert_eq!(news[0].url, "https://source.example/forum/news/5");
    assert_eq!(news[0].at.to_rfc3339(), "2026-12-21T08:28:43.300+00:00");
    let manga = parse_news(&raw, MediaType::Manga, "x").unwrap();
    assert_eq!((manga.len(), manga[0].id), (1, 6));
    assert!(parse_news(&json!({}), MediaType::Anime, "x").is_err());
}

/// Живые ответы от 25.12.2026, сокращённые: «Берсерк» выходит (глав 0), «Vagabond» приостановлен, ранобэ приходит тем же списком.
#[test]
fn manga_is_parsed_with_chapters_volumes_and_its_own_kinds() {
    let json = json!({"data": {"mangas": [
        {"id": "2", "malId": "2", "name": "Berserk", "russian": "Берсерк", "kind": "manga", "score": 9.46, "status": "ongoing",
         "chapters": 0, "volumes": 0, "airedOn": {"date": "1989-08-25"}, "isCensored": false, "genres": [],
         "related": [{"relationKind": "sequel", "manga": {"id": "7"}}, {"relationKind": "spin_off", "manga": {"id": "8"}}, {"relationKind": "sequel", "manga": null}],
         "externalLinks": [{"kind": "wikipedia", "url": "https://en.wikipedia.org/wiki/Berserk"}, {"kind": "mangaupdates", "url": "https://www.mangaupdates.com/series/njeqwry"}]},
        {"id": "656", "name": "Vagabond", "kind": "manga", "status": "paused", "chapters": 327, "volumes": 37, "isCensored": false},
        {"id": "669", "name": "HOTD", "kind": "tv", "status": "discontinued", "chapters": 33, "volumes": 7, "isCensored": true},
        {"id": "70261", "name": "Mushoku Tensei", "kind": "light_novel", "status": "released", "chapters": 330, "volumes": 26},
    ]}});
    let page = parse_page_of(MediaType::Manga, &json, BASE).unwrap();
    let [berserk, vagabond, hotd, novel] = page.items.as_slice() else {
        panic!("{page:?}");
    };
    assert!(page.items.iter().all(|t| t.media == MediaType::Manga));
    assert_eq!(berserk.sequels.as_deref(), Some(&["7".to_string()][..]));
    assert_eq!(berserk.chapters_id.as_deref(), Some("51239621230"));
    assert_eq!(vagabond.sequels, None, "о связях источник не сказал");
    assert_eq!(
        (berserk.chapters_total, berserk.volumes_total),
        (None, None),
        "ноль значит «неизвестно»"
    );
    assert_eq!(berserk.adult, Some(false));
    assert_eq!(berserk.url, Some(format!("{BASE}/mangas/2")));
    assert_eq!(vagabond.release_status, Some(ReleaseStatus::Paused));
    assert_eq!(
        (vagabond.chapters_total, vagabond.volumes_total),
        (Some(327), Some(37))
    );
    assert_eq!(hotd.release_status, Some(ReleaseStatus::Discontinued));
    assert_eq!((hotd.adult, hotd.kind.as_deref()), (Some(true), None));
    assert_eq!(novel.kind.as_deref(), Some("light_novel"));
    assert_eq!(novel.episodes_total, None);
}

/// Поле вида не должно менять отпечаток уже сохранённых записей аниме, а старая запись без поля читается как аниме.
#[test]
fn stored_anime_records_do_not_change_because_of_manga() {
    let anime = SourceTitle::default();
    let v = serde_json::to_value(&anime).unwrap();
    assert!(
        v.get("media").is_none() && v.get("chapters_total").is_none(),
        "{v}"
    );
    let back: SourceTitle = serde_json::from_value(v).unwrap();
    assert_eq!(back.media, MediaType::Anime);
}

/// Живой ответ `manga_rates` от 25.12.2026, сокращённый: в одном списке с мангой приходит и ранобэ, раздел `anime` пуст.
#[test]
fn a_manga_rate_keeps_chapters_and_volumes() {
    let row = json!({"id": 26019, "score": 8, "status": "watching", "episodes": null, "volumes": 3, "chapters": 178, "text": null,
        "anime": null, "manga": {"id": 105, "name": "Kekkaishi", "kind": "light_novel", "chapters": 345}});
    let e = parse_rate_of(MediaType::Manga, &row).unwrap();
    assert_eq!(e.external_id, "105");
    assert_eq!((e.progress, e.volumes, e.rating), (178, 3, Some(8)));
    assert!(
        parse_rate(&row).is_err(),
        "манга в список аниме не попадает"
    );
}

/// Живые ответы от 25.12.2026: отметка `isCensored` стоит и у «Тетради смерти», и у «Идеального парня», а решают жанры.
#[test]
fn genres_decide_what_is_adult_and_the_censored_mark_only_when_they_are_unknown() {
    let vote = |media, rating: &str, score: f64, genres: &[&str]| {
        let genres: Vec<Value> = genres
            .iter()
            .map(|g| json!({"id": "1", "name": g, "russian": "x", "kind": "genre"}))
            .collect();
        let el = json!({"id": "1535", "name": "T", "kind": "tv", "status": "released", "isCensored": true,
            "rating": rating, "score": score, "genres": genres});
        parse_title_of(media, &el, BASE).unwrap().adult.unwrap()
    };
    use MediaType::{Anime, Manga};
    // «Тетрадь смерти» и «Мурсьелаго» (анонс: ни рейтинга, ни оценок)
    assert!(!vote(Anime, "r", 8.6, &["Shounen", "Suspense"]));
    assert!(!vote(Anime, "none", 0.0, &["Action", "Girls Love", "Gore"]));
    assert!(!vote(Anime, "r_plus", 7.0, &["Ecchi"]));
    assert!(vote(Anime, "pg_13", 8.0, &["Drama", "Yaoi"]));
    assert!(vote(Anime, "rx", 6.0, &["Comedy"]));
    assert!(vote(Anime, "none", 0.0, &[]), "судить не по чему");
    // «Идеальный парень»; эротика; свежая манхва с жанрами-заглушками
    assert!(!vote(Manga, "none", 7.67, &["Comedy", "Shoujo"]));
    assert!(vote(Manga, "none", 7.5, &["Seinen", "Erotica"]));
    assert!(vote(Manga, "none", 0.0, &["Adventure", "Romance"]));
}
