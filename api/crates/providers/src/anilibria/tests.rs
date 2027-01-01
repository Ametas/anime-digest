//! Разбор ответов AniLiberty на сохранённых образцах.

use super::*;
use serde_json::json;

const SEARCH: &str = include_str!("../../../../tests/fixtures/providers/anilibria_search.json");
const LATEST: &str = include_str!("../../../../tests/fixtures/providers/anilibria_latest.json");
const SCHEDULE: &str = include_str!("../../../../tests/fixtures/providers/anilibria_schedule.json");
const ORIGIN: &str = "https://anilibria.top";

#[test]
fn live_search_fixture_is_mapped_with_cross_ids_and_russian_names() {
    let page = parse_release_list(&serde_json::from_str(SEARCH).unwrap(), ORIGIN).unwrap();
    assert_eq!(page.items.len(), 2);
    let t = &page.items[0];
    assert_eq!(t.provider, "anilibria");
    assert_eq!(t.cross_id("shikimori"), Some("52299"));
    assert_eq!(t.cross_id("mal"), Some("52299"));
    assert!(
        t.names
            .iter()
            .any(|n| n.kind == NameKind::Main && n.name == "Поднятие уровня в одиночку")
    );
    assert!(
        t.names
            .iter()
            .any(|n| n.kind == NameKind::Orig && n.name == "Ore dake Level Up na Ken")
    );
    assert!(
        t.names.iter().any(|n| n.name == "Solo Leveling"),
        "alternative разобран по запятым"
    );
    assert_eq!(t.kind.as_deref(), Some("tv"));
    assert_eq!(t.release_status, Some(ReleaseStatus::Released));
    assert_eq!(t.episodes_total, Some(12));
    assert_eq!(t.score, Some(9.49), "оценка зрителей AniLiberty");
    assert_eq!(t.adult, Some(false));
    assert_eq!(t.age_rating.as_deref(), Some("R16_PLUS"));
    assert!(
        t.poster_url
            .as_deref()
            .is_some_and(|p| p.starts_with("https://anilibria.top/")),
        "{:?}",
        t.poster_url
    );
    assert!(t.description.is_some());
}

#[test]
fn paged_fixture_reports_more_pages_and_latest_episode_becomes_a_russian_dub_event() {
    let json: Value = serde_json::from_str(LATEST).unwrap();
    let events = parse_latest_events(&json);
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|e| e.kind == ScheduleKind::DubRu
        && e.provider == "anilibria"
        && e.precision == TimePrecision::Exact));
    assert!(
        events
            .iter()
            .any(|e| e.external_id == "10290" && e.episode == 42.0)
    );
}

#[test]
fn paginated_wrapper_sets_has_more() {
    let wrapped =
        json!({"data": [], "meta": {"pagination": {"current_page": 1, "total_pages": 3}}});
    assert!(parse_release_list(&wrapped, ORIGIN).unwrap().has_more);
    let last = json!({"data": [], "meta": {"pagination": {"current_page": 3, "total_pages": 3}}});
    assert!(!parse_release_list(&last, ORIGIN).unwrap().has_more);
    assert!(parse_release_list(&json!("oops"), ORIGIN).is_err());
    assert!(parse_release_list(&json!({"error": 1}), ORIGIN).is_err());
}

#[test]
fn schedule_fixture_never_invents_future_episodes() {
    let events = parse_schedule(&serde_json::from_str(SCHEDULE).unwrap()).unwrap();
    // в сохранённом срезе ни у одного релиза нет уже опубликованного эпизода, выдумывать время нельзя
    assert!(events.is_empty());
    let with = json!([{"release": {"id": 5, "age_rating": {"is_adult": false}}, "published_release_episode": {"ordinal": 3, "published_at": "2026-11-20T10:00:00+00:00"}, "next_release_episode_number": 4},
                      {"release": {"id": 6, "age_rating": {"is_adult": true}}, "published_release_episode": {"ordinal": 1, "published_at": "2026-11-20T10:00:00+00:00"}},
                      {"release": {"id": 7}, "published_release_episode": null},
                      {"release": {"id": 8}, "published_release_episode": {"ordinal": 2, "published_at": "garbage"}}]);
    let events = parse_schedule(&with).unwrap();
    // релиз с рейтингом 18+ (этти, насилие) событие даёт так же, как остальные: скрывает тайтлы только хентай, а он ловится при слиянии
    assert_eq!(events.len(), 2);
    assert_eq!(
        (events[0].external_id.as_str(), events[0].episode),
        ("5", 3.0)
    );
    assert_eq!(events[1].external_id.as_str(), "6");
    assert!(parse_schedule(&json!({"data": []})).is_err());
}

#[test]
fn the_site_score_needs_votes_and_a_sane_value() {
    let sc = |v: Value| site_score(&v);
    assert_eq!(
        sc(json!({"rating": {"average": 8.43, "votes": 178}})),
        Some(8.43)
    );
    assert_eq!(
        sc(json!({"rating": {"average": 0.0, "votes": 0}})),
        None,
        "пустой рейтинг — не оценка «0»"
    );
    assert_eq!(sc(json!({"rating": {"average": 9.0, "votes": 0}})), None);
    assert_eq!(sc(json!({"rating": {"average": 11.0, "votes": 5}})), None);
    assert_eq!(sc(json!({})), None);
}

#[test]
fn adult_votes_from_the_age_rating() {
    let rel = |age: Value| {
        let mut v = json!({"id": 1, "name": {"main": "Т", "english": "T"}, "is_ongoing": false});
        v["age_rating"] = age;
        parse_release(&v, ORIGIN).unwrap().adult
    };
    // флаг записи — как у источника; голосом «18+» он не считается (см. merge::adult_vote)
    assert_eq!(
        rel(json!({"value": "R18_PLUS", "is_adult": true})),
        Some(true)
    );
    assert_eq!(rel(json!({"value": "R18_PLUS"})), Some(true));
    assert_eq!(
        rel(json!({"value": "R16_PLUS", "is_adult": false})),
        Some(false)
    );
    assert_eq!(rel(json!(null)), None);
}

#[test]
fn broken_releases_go_to_bad_without_stream_fields() {
    let json = json!([
        {"id": 1, "name": {"main": "Ок"}, "unexpected": [1]},
        {"id": 2},
        {"name": {"main": "без id"}, "episodes": [{"hls_480": "https://x/y.m3u8"}], "torrents": [{"magnet": "magnet:?x"}]}
    ]);
    let page = parse_release_list(&json, ORIGIN).unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.bad.len(), 2);
    let dump =
        serde_json::to_string(&page.bad.iter().map(|b| &b.payload).collect::<Vec<_>>()).unwrap();
    assert!(
        !dump.contains("hls") && !dump.contains("magnet") && !dump.contains("m3u8"),
        "{dump}"
    );
}

#[test]
fn normalized_records_carry_no_stream_or_torrent_data() {
    for fixture in [SEARCH, LATEST] {
        let page = parse_release_list(&serde_json::from_str(fixture).unwrap(), ORIGIN).unwrap();
        let dump = serde_json::to_string(&page.items).unwrap().to_lowercase();
        for forbidden in [
            "hls",
            "m3u8",
            "magnet",
            "torrent",
            "rutube",
            "youtube",
            "external_player",
        ] {
            assert!(!dump.contains(forbidden), "{forbidden}");
        }
    }
    // запрос перечисляет нужные поля: эпизоды и плееры в него не входят
    for field in ["hls", "torrent", "external_player", "rutube", "youtube"] {
        assert!(
            !INCLUDE.contains(field) && !SCHEDULE_INCLUDE.contains(field),
            "{field}"
        );
    }
}
