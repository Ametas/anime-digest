//! Слияние записей источников в итоговый тайтл (docs/catalog-providers-design.md §5, §6).
//!
//! Чистая функция: на входе текущие значения тайтла и сохранённые записи провайдеров, на выходе итоговые значения и происхождение полей.
//! Приоритеты задаются конфигурацией по группам полей. Правила:
//! * значение берётся у первого по приоритету провайдера, у которого оно есть; нет ни у кого — остаётся текущее (пустое поле ничего не стирает);
//! * в слиянии участвуют записи только включённых провайдеров (выключенный не влияет на показываемые поля);
//! * 18+ считается осторожно: достаточно голоса **любого** провайдера, и голоса выключенных тоже учитываются, пока запись хранится.

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Map, Value, json};

use crate::services::providers::{
    GenreEntry, NameKind, ProvidersConfig, ReleaseStatus, SourceTitle,
};

/// Жанры 18+ по каноническому коду (английский слаг названия).
pub const ADULT_GENRE_CODES: [&str; 5] = ["hentai", "erotica", "yaoi", "yuri", "doujinshi"];

/// Канонический код жанра: латинский слаг английского названия.
pub fn genre_slug(name: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if pending && !out.is_empty() {
                out.push('_');
            }
            pending = false;
            out.push(c.to_ascii_lowercase());
        } else {
            pending = true;
        }
    }
    out
}

/// Сохранённая запись провайдера.
#[derive(Debug, Clone)]
pub struct Stored {
    pub record: SourceTitle,
    pub fetched_at: DateTime<Utc>,
}

/// Текущие значения тайтла (то, что лежит в `catalog.titles`).
#[derive(Debug, Clone, Default)]
pub struct Current {
    pub name_ru: Option<String>,
    pub name_orig: String,
    pub kind: Option<String>,
    pub release_status: String,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    pub duration_min: Option<i32>,
    pub aired_on: Option<NaiveDate>,
    pub next_episode_at: Option<DateTime<Utc>>,
    pub score: Option<f64>,
    pub description: Option<String>,
    pub poster_url: Option<String>,
    pub age_rating: Option<String>,
    pub members: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MergedName {
    pub name: String,
    pub kind: NameKind,
    pub lang: Option<String>,
    pub provider: String,
}

#[derive(Debug, Clone)]
pub struct Merged {
    pub name_ru: Option<String>,
    pub name_orig: String,
    pub kind: Option<String>,
    pub release_status: String,
    pub episodes_total: Option<i32>,
    pub episodes_aired: i32,
    pub duration_min: Option<i32>,
    pub aired_on: Option<NaiveDate>,
    pub next_episode_at: Option<DateTime<Utc>>,
    pub score: Option<f64>,
    pub description: Option<String>,
    pub poster_url: Option<String>,
    pub age_rating: Option<String>,
    pub members: i32,
    pub is_adult: bool,
    pub names: Vec<MergedName>,
    /// Жанры всех участвующих записей с провайдером-источником.
    pub genres: Vec<(String, GenreEntry)>,
    pub field_sources: Value,
}

fn status_str(s: ReleaseStatus) -> String {
    s.as_str().to_string()
}

/// Значение первого по приоритету группы провайдера, у которого оно есть.
fn pick<'a, T>(
    group: &str,
    recs: &[&'a Stored],
    cfg: &ProvidersConfig,
    f: impl Fn(&'a SourceTitle) -> Option<T>,
) -> Option<(T, &'a Stored)> {
    let mut order: Vec<&&Stored> = recs.iter().collect();
    // Стабильная сортировка: при равном приоритете побеждает более свежая запись.
    order.sort_by(|a, b| {
        cfg.priorities
            .rank(group, &a.record.provider)
            .cmp(&cfg.priorities.rank(group, &b.record.provider))
            .then(b.fetched_at.cmp(&a.fetched_at))
    });
    order
        .into_iter()
        .find_map(|s| f(&s.record).map(|v| (v, *s)))
}

/// Голос одной записи источника «18+»: флаг самого источника, жанр из списка 18+ или рейтинг `r_plus` при настройке `CATALOG_HIDE_R_PLUS`.
/// Единственное место этого правила: им пользуются и слияние, и живой поиск.
pub fn adult_vote(r: &SourceTitle, cfg: &ProvidersConfig) -> bool {
    // флаг AniLiberty (`R18_PLUS`) ставят и этти, и насилию, а 18+ в экосистеме — только хентай (решение владельца): его флаг не голос
    let flag = r.adult == Some(true) && !UNRELIABLE_ADULT_FLAG.contains(&r.provider.as_str());
    let by_genre = r
        .genres
        .iter()
        .filter_map(|g| g.name_en.as_deref())
        .any(|n| ADULT_GENRE_CODES.contains(&genre_slug(n).as_str()));
    let by_rating = cfg.hide_r_plus && r.age_rating.as_deref() == Some("r_plus");
    flag || by_genre || by_rating
}

/// Источники, чей собственный флаг «18+» шире хентая и голосом не считается (жанры и рейтинг записи по-прежнему считаются).
const UNRELIABLE_ADULT_FLAG: [&str; 1] = ["anilibria"];

/// Скрывать ли запись источника, которой нет в каталоге (живой поиск): осторожное правило. Скрываем, если запись голосует «18+»
/// **или источник не дал флага вовсе** (`adult = None`): неизвестное считается взрослым, пока не доказано обратное.
pub fn hidden_in_live_search(r: &SourceTitle, cfg: &ProvidersConfig) -> bool {
    adult_vote(r, cfg) || r.adult.is_none()
}

pub fn merge(
    current: &Current,
    records: &[Stored],
    cfg: &ProvidersConfig,
    enabled: &dyn Fn(&str) -> bool,
) -> Merged {
    let active: Vec<&Stored> = records
        .iter()
        .filter(|s| enabled(&s.record.provider))
        .collect();
    let mut src = Map::new();
    let mut mark = |field: &str, s: &Stored| {
        src.insert(
            field.to_string(),
            json!({ "p": s.record.provider, "at": s.fetched_at }),
        );
    };

    macro_rules! take {
        ($field:literal, $group:literal, $cur:expr, $f:expr) => {
            match pick($group, &active, cfg, $f) {
                Some((v, s)) => {
                    mark($field, s);
                    v
                }
                None => $cur,
            }
        };
    }

    macro_rules! take_opt {
        ($field:literal, $group:literal, $cur:expr, $f:expr) => {
            match pick($group, &active, cfg, $f) {
                Some((v, s)) => {
                    mark($field, s);
                    Some(v)
                }
                None => $cur,
            }
        };
    }

    let name_ru = take_opt!("name_ru", "names_ru", current.name_ru.clone(), |r| {
        r.names
            .iter()
            .find(|n| n.kind == NameKind::Main && !n.name.trim().is_empty())
            .map(|n| n.name.clone())
    });
    let name_orig = take!("name_orig", "name_orig", current.name_orig.clone(), |r| {
        r.names
            .iter()
            .find(|n| n.kind == NameKind::Orig && !n.name.trim().is_empty())
            .map(|n| n.name.clone())
    });
    let kind = take_opt!("kind", "kind", current.kind.clone(), |r| r.kind.clone());
    let release_status = take!("status", "status", current.release_status.clone(), |r| r
        .release_status
        .map(status_str));
    let episodes_total = take_opt!("episodes_total", "episodes", current.episodes_total, |r| r
        .episodes_total);
    let episodes_aired = take!("episodes_aired", "episodes", current.episodes_aired, |r| r
        .episodes_aired);
    let duration_min = take_opt!("duration_min", "dates", current.duration_min, |r| r
        .duration_min);
    let aired_on = take_opt!("aired_on", "dates", current.aired_on, |r| r.aired_on);
    let score = take_opt!("score", "score", current.score, |r| r.score);
    let description = take_opt!(
        "description",
        "description",
        current.description.clone(),
        |r| r.description.clone()
    );
    let poster_url = take_opt!("poster", "poster", current.poster_url.clone(), |r| r
        .poster_url
        .clone());
    let age_rating = take_opt!(
        "age_rating",
        "age_rating",
        current.age_rating.clone(),
        |r| r.age_rating.clone()
    );
    let members = take!("popularity", "popularity", current.members, |r| r
        .popularity);
    // Следующий эфир зависит от времени: если ни один источник его не знает, он сбрасывается, а не залипает.
    let next_episode_at = match pick("next_episode", &active, cfg, |r| r.next_episode_at) {
        Some((v, s)) => {
            mark("next_episode_at", s);
            Some(v)
        }
        None => None,
    };

    // Названия: объединение записей всех включённых провайдеров, без повторов (регистр и ё/е не различаются).
    let mut names: Vec<MergedName> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |name: &str, kind: NameKind, lang: Option<&str>, provider: &str| {
        let key = crate::services::providers::text::normalize(name);
        if !key.is_empty() && seen.insert(key) {
            names.push(MergedName {
                name: name.trim().to_string(),
                kind,
                lang: lang.map(str::to_string),
                provider: provider.to_string(),
            });
        }
    };
    if let Some(ru) = &name_ru {
        let provider = src
            .get("name_ru")
            .and_then(|v| v["p"].as_str())
            .unwrap_or("legacy");
        add(ru, NameKind::Main, Some("ru"), provider);
    }
    {
        let provider = src
            .get("name_orig")
            .and_then(|v| v["p"].as_str())
            .unwrap_or("legacy");
        add(&name_orig, NameKind::Orig, None, provider);
    }
    let mut ordered: Vec<&&Stored> = active.iter().collect();
    ordered.sort_by_key(|s| cfg.priorities.rank("names_ru", &s.record.provider));
    for s in ordered {
        for n in &s.record.names {
            add(
                &n.name,
                NameKind::Synonym,
                n.lang.as_deref(),
                &s.record.provider,
            );
        }
    }

    // 18+: голос любого провайдера (в том числе выключенного), жанры 18+ и настройка r_plus.
    let mut adult_by: Vec<String> = Vec::new();
    for s in records {
        let r = &s.record;
        if adult_vote(r, cfg) && !adult_by.contains(&r.provider) {
            adult_by.push(r.provider.clone());
        }
    }
    let is_adult = !adult_by.is_empty();
    if is_adult {
        src.insert("adult".into(), json!(adult_by));
    }

    let genres = active
        .iter()
        .flat_map(|s| {
            s.record
                .genres
                .iter()
                .map(|g| (s.record.provider.clone(), g.clone()))
        })
        .collect();

    Merged {
        name_ru,
        name_orig,
        kind,
        release_status,
        episodes_total,
        episodes_aired,
        duration_min,
        aired_on,
        next_episode_at,
        score,
        description,
        poster_url,
        age_rating,
        members,
        is_adult,
        names,
        genres,
        field_sources: Value::Object(src),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::providers::{CrossId, NameEntry};

    fn cfg(vars: &[(&str, &str)]) -> ProvidersConfig {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        ProvidersConfig::from_lookup(&|key| {
            vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
        })
        .unwrap()
    }

    fn at(secs: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + secs, 0).unwrap()
    }

    fn rec(provider: &str, f: impl FnOnce(&mut SourceTitle)) -> Stored {
        let mut r = SourceTitle {
            provider: provider.into(),
            external_id: "1".into(),
            ..Default::default()
        };
        f(&mut r);
        Stored {
            record: r,
            fetched_at: at(0),
        }
    }

    fn name(n: &str, kind: NameKind, lang: Option<&str>) -> NameEntry {
        NameEntry {
            name: n.into(),
            kind,
            lang: lang.map(str::to_string),
        }
    }

    fn base() -> Current {
        Current {
            name_orig: "Legacy".into(),
            release_status: "released".into(),
            ..Default::default()
        }
    }

    fn all(_: &str) -> bool {
        true
    }

    #[test]
    fn priority_decides_each_field_and_missing_values_fall_through() {
        let shiki = rec("shikimori", |r| {
            r.score = Some(8.1);
            r.poster_url = Some("https://shiki/p.jpg".into());
            r.names = vec![
                name("Бог", NameKind::Main, Some("ru")),
                name("God", NameKind::Orig, None),
            ];
            r.release_status = Some(ReleaseStatus::Released);
        });
        let anilist = rec("anilist", |r| {
            r.score = Some(7.7);
            r.poster_url = Some("https://anilist/p.jpg".into());
            r.description = Some("English synopsis".into());
            r.names = vec![name("Kami", NameKind::Orig, None)];
        });
        let liberty = rec("anilibria", |r| {
            r.names = vec![name("Бог (озвучка)", NameKind::Main, Some("ru"))];
            r.description = Some("Русское описание".into());
        });
        let records = [shiki, anilist, liberty];

        // по умолчанию: shikimori > anilist > mal > anilibria
        let m = merge(&base(), &records, &cfg(&[]), &all);
        assert_eq!(m.score, Some(8.1));
        assert_eq!(m.poster_url.as_deref(), Some("https://shiki/p.jpg"));
        assert_eq!(m.name_ru.as_deref(), Some("Бог"));
        assert_eq!(m.name_orig, "God");
        assert_eq!(
            m.description.as_deref(),
            Some("English synopsis"),
            "у Shikimori описания нет — берётся следующий по приоритету"
        );
        assert_eq!(m.field_sources["description"]["p"], "anilist");
        assert_eq!(m.field_sources["score"]["p"], "shikimori");

        // приоритет настраивается по группам, а не зашит
        let c = cfg(&[
            ("CATALOG_PRIORITY_DESCRIPTION", "anilibria,anilist"),
            ("CATALOG_PRIORITY_NAMES_RU", "anilibria,shikimori"),
            ("CATALOG_PRIORITY_POSTER", "anilist,shikimori"),
        ]);
        let m = merge(&base(), &records, &c, &all);
        assert_eq!(m.description.as_deref(), Some("Русское описание"));
        assert_eq!(m.name_ru.as_deref(), Some("Бог (озвучка)"));
        assert_eq!(m.poster_url.as_deref(), Some("https://anilist/p.jpg"));
        assert_eq!(
            m.score,
            Some(8.1),
            "остальные группы идут по общему приоритету"
        );
    }

    #[test]
    fn empty_values_never_erase_current_ones_except_the_upcoming_episode() {
        let cur = Current {
            name_ru: Some("Старое".into()),
            name_orig: "Old".into(),
            kind: Some("tv".into()),
            release_status: "ongoing".into(),
            episodes_aired: 7,
            score: Some(6.0),
            description: Some("было".into()),
            next_episode_at: Some(at(100)),
            members: 42,
            ..Default::default()
        };
        let m = merge(&cur, &[rec("shikimori", |_| {})], &cfg(&[]), &all);
        assert_eq!(
            (
                m.name_ru.as_deref(),
                m.name_orig.as_str(),
                m.kind.as_deref(),
                m.release_status.as_str()
            ),
            (Some("Старое"), "Old", Some("tv"), "ongoing")
        );
        assert_eq!((m.episodes_aired, m.score, m.members), (7, Some(6.0), 42));
        assert_eq!(m.description.as_deref(), Some("было"));
        assert_eq!(
            m.next_episode_at, None,
            "ни один источник не знает следующую серию: значение не залипает"
        );
        let m = merge(
            &cur,
            &[rec("anilist", |r| r.next_episode_at = Some(at(500)))],
            &cfg(&[]),
            &all,
        );
        assert_eq!(m.next_episode_at, Some(at(500)));
    }

    #[test]
    fn disabled_providers_do_not_affect_visible_fields_but_their_adult_vote_stays() {
        let shiki = rec("shikimori", |r| r.score = Some(8.0));
        let liberty = rec("anilist", |r| {
            r.score = Some(9.9);
            r.adult = Some(true);
            r.poster_url = Some("https://anilist/p.jpg".into());
        });
        let only_shiki = |p: &str| p == "shikimori";
        let m = merge(
            &base(),
            &[shiki.clone(), liberty.clone()],
            &cfg(&[]),
            &only_shiki,
        );
        assert_eq!(m.score, Some(8.0));
        assert_eq!(
            m.poster_url, None,
            "данные выключенного источника не показываются"
        );
        assert!(
            m.is_adult,
            "а его голос «18+» учитывается: осторожный вариант"
        );
        assert_eq!(m.field_sources["adult"], json!(["anilist"]));
        let m = merge(&base(), &[shiki, liberty], &cfg(&[]), &all);
        assert_eq!(m.poster_url.as_deref(), Some("https://anilist/p.jpg"));
    }

    #[test]
    fn adult_if_any_source_says_so_in_every_combination() {
        // три источника, у каждого три состояния голоса: нет сведений, «не взрослое», «взрослое»
        let votes = [None, Some(false), Some(true)];
        for a in votes {
            for b in votes {
                for c in votes {
                    let recs = [
                        rec("shikimori", |r| r.adult = a),
                        rec("anilist", |r| r.adult = b),
                        rec("anilibria", |r| r.adult = c),
                    ];
                    // любой поднабор включённых источников
                    for mask in 0..8u32 {
                        let enabled = |p: &str| match p {
                            "shikimori" => mask & 1 != 0,
                            "anilist" => mask & 2 != 0,
                            _ => mask & 4 != 0,
                        };
                        let m = merge(&base(), &recs, &cfg(&[]), &enabled);
                        // голос AniLiberty не считается (см. adult_vote): её R18_PLUS ставят и этти, и насилию
                        let expect = [a, b].contains(&Some(true));
                        let _ = c;
                        assert_eq!(
                            m.is_adult, expect,
                            "голоса {a:?} {b:?} {c:?}, включены {mask:03b}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn adult_genres_and_the_r_plus_setting_vote_too() {
        let hentai = rec("anilist", |r| {
            r.genres = vec![GenreEntry {
                key: "Hentai".into(),
                name_ru: None,
                name_en: Some("Hentai".into()),
            }]
        });
        assert!(merge(&base(), &[hentai], &cfg(&[]), &all).is_adult);
        let r_plus = rec("shikimori", |r| r.age_rating = Some("r_plus".into()));
        assert!(
            !merge(&base(), std::slice::from_ref(&r_plus), &cfg(&[]), &all).is_adult,
            "r_plus по умолчанию не скрывается"
        );
        assert!(
            merge(
                &base(),
                &[r_plus],
                &cfg(&[("CATALOG_HIDE_R_PLUS", "true")]),
                &all
            )
            .is_adult
        );
        let ecchi = rec("anilist", |r| {
            r.genres = vec![GenreEntry {
                key: "Ecchi".into(),
                name_ru: None,
                name_en: Some("Ecchi".into()),
            }]
        });
        assert!(!merge(&base(), &[ecchi], &cfg(&[]), &all).is_adult);
    }

    #[test]
    fn the_anilibria_18_plus_flag_is_not_a_vote_but_other_sources_flags_and_its_genres_are() {
        // R18_PLUS у AniLiberty ставят и этти, и насилию: голос «18+» — только хентай (решение владельца)
        let liberty = rec("anilibria", |r| r.adult = Some(true));
        assert!(!adult_vote(&liberty.record, &cfg(&[])));
        assert!(!merge(&base(), std::slice::from_ref(&liberty), &cfg(&[]), &all).is_adult);
        // а флаг другого источника по-прежнему скрывает тайтл, даже если AniLiberty с ним рядом
        let shiki = rec("shikimori", |r| r.adult = Some(true));
        assert!(merge(&base(), &[liberty.clone(), shiki], &cfg(&[]), &all).is_adult);
        // жанр Hentai у записи AniLiberty голос остаётся
        let hentai = rec("anilibria", |r| {
            r.adult = Some(true);
            r.genres = vec![GenreEntry {
                key: "Hentai".into(),
                name_ru: None,
                name_en: Some("Hentai".into()),
            }];
        });
        assert!(adult_vote(&hentai.record, &cfg(&[])));
        // живой поиск: запись AniLiberty с R18_PLUS показывается (флаг известен и не голосует)
        assert!(!hidden_in_live_search(&liberty.record, &cfg(&[])));
    }

    #[test]
    fn names_from_every_source_are_united_without_duplicates() {
        let shiki = rec("shikimori", |r| {
            r.names = vec![
                name("Ван-Пис", NameKind::Main, Some("ru")),
                name("One Piece", NameKind::Orig, None),
                name("ONE PIECE", NameKind::Synonym, None),
                name("ワンピース", NameKind::Synonym, Some("ja")),
            ]
        });
        let liberty = rec("anilibria", |r| {
            r.names = vec![
                name("ван-пис", NameKind::Main, Some("ru")),
                name("Пираты", NameKind::Synonym, None),
            ]
        });
        let m = merge(&base(), &[shiki, liberty], &cfg(&[]), &all);
        let names: Vec<&str> = m.names.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["Ван-Пис", "One Piece", "ワンピース", "Пираты"]);
        assert_eq!(m.names[0].kind, NameKind::Main);
        assert_eq!(m.names[1].kind, NameKind::Orig);
        assert!(m.names[2..].iter().all(|n| n.kind == NameKind::Synonym));
        assert_eq!(m.names[3].provider, "anilibria");
    }

    #[test]
    fn newer_record_wins_when_priority_is_equal_and_cross_ids_do_not_matter() {
        let mut older = rec("shikimori", |r| r.score = Some(5.0));
        older.fetched_at = at(-100);
        let mut newer = rec("shikimori", |r| {
            r.score = Some(6.0);
            r.cross_ids = vec![CrossId {
                provider: "mal".into(),
                id: "1".into(),
            }];
        });
        newer.fetched_at = at(100);
        assert_eq!(
            merge(&base(), &[older, newer], &cfg(&[]), &all).score,
            Some(6.0)
        );
    }

    #[test]
    fn genre_slugs_are_canonical() {
        for (raw, want) in [
            ("Slice of Life", "slice_of_life"),
            ("Sci-Fi", "sci_fi"),
            ("  Hentai ", "hentai"),
            ("Mahou Shoujo!", "mahou_shoujo"),
            ("Экшен", ""),
        ] {
            assert_eq!(genre_slug(raw), want, "{raw}");
        }
    }
}
