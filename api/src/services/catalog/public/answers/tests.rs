use chrono::{DateTime, NaiveDate, Utc};

use super::{
    super::super::{brief::TitleBrief, card::TitleDetails, language::Lang},
    Parts, ShelfTitle, answers, of_franchise,
};
use crate::services::catalog::brief::MangaBrief;

fn now() -> DateTime<Utc> {
    "2027-01-05T12:00:00Z".parse().unwrap()
}

fn day(s: &str) -> Option<NaiveDate> {
    Some(s.parse().unwrap())
}

/// Часть франшизы: id, вид, статус, дата выхода, побочная ли.
fn part(id: i64, kind: &str, status: &str, aired: Option<&str>, side: bool) -> ShelfTitle {
    let aired_on = aired.and_then(day);
    let mut title = TitleBrief::bare(id, format!("T{id}"));
    title.kind = Some(kind.into());
    title.release_status = status.into();
    title.year = aired.map(|a| a[..4].parse().unwrap());
    title.episodes_total = Some(if kind == "movie" { 1 } else { 12 });
    ShelfTitle {
        title,
        aired_on,
        genres: Vec::new(),
        side,
        status: None,
    }
}

/// Страница части франшизы.
fn page(t: &ShelfTitle) -> TitleDetails {
    let b = &t.title;
    TitleDetails {
        id: b.id,
        name: b.name.clone(),
        name_orig: b.name.clone(),
        other_names: Vec::new(),
        slug: String::new(),
        kind: b.kind.clone(),
        year: b.year,
        release_status: b.release_status.clone(),
        episodes_total: b.episodes_total,
        episodes_aired: 0,
        duration_min: None,
        score: None,
        poster_url: None,
        description: None,
        description_credit: None,
        age_rating: None,
        aired_on: t.aired_on,
        season: None,
        next_episode_at: None,
        upcoming: Vec::new(),
        genres: Vec::new(),
        links: Vec::new(),
        url: None,
        sources: Vec::new(),
        franchise_id: None,
        chosen_source: None,
        manga: None,
        latest_chapter: None,
        adapted_from: Vec::new(),
    }
}

fn said(t: &TitleDetails, parts: Option<&Parts>, lang: Lang) -> Vec<String> {
    answers(t, parts, lang, now())
        .items
        .into_iter()
        .map(|a| a.answer)
        .collect()
}

fn saga() -> Parts {
    Parts::of(vec![
        part(1, "tv", "released", Some("2019-04-06"), false),
        part(2, "movie", "released", Some("2020-10-16"), false),
        part(3, "ova", "released", Some("2021-01-02"), true),
        part(4, "tv", "released", Some("2022-04-06"), false),
        part(5, "tv", "anons", Some("2027-04-03"), false),
    ])
}

#[test]
fn the_first_season_names_the_whole_story_the_sequel_and_the_order() {
    let all = saga();
    let first = page(&all.items[0]);
    assert_eq!(
        said(&first, Some(&all), Lang::Ru),
        [
            "12 серий. Вся основная история: 2 сезона (части одного сезона считаем отдельно), 24 серии, 1 фильм.",
            "Продолжение уже вышло: «T2» (2020). Анонсирована и новая часть: «T5». Премьера: 3 апреля 2027.",
            "С него и начинать: это первая часть основной истории. Дальше по порядку: «T2» (2020), «T4» (2022), «T5» (2027).",
        ]
    );
    assert_eq!(
        said(&first, Some(&all), Lang::En),
        [
            "12 episodes. The whole main story: 2 seasons (split seasons counted separately), 24 episodes, 1 movie.",
            "Yes, it is already out: “T2” (2020). A new part has been announced too: “T5”. Premieres: April 3, 2027.",
            "Right here: it is the first part of the main story. Then watch “T2” (2020), “T4” (2022), “T5” (2027).",
        ]
    );
}

#[test]
fn later_parts_and_extras_send_to_the_beginning() {
    let all = saga();
    let last = said(&page(&all.items[3]), Some(&all), Lang::Ru);
    assert_eq!(
        last[1..],
        [
            "Продолжение анонсировано: «T5». Премьера: 3 апреля 2027.",
            "С части «T1» (2019). «T4» по порядку 3-я часть основной истории."
        ]
    );
    let extra = said(&page(&all.items[2]), Some(&all), Lang::Ru);
    assert_eq!(
        extra,
        [
            "12 серий.",
            "Основная история начинается с части «T1» (2019). «T3» в неё не входит, это дополнение."
        ]
    );
}

#[test]
fn unknown_dates_are_called_unknown() {
    let mut t = page(&part(1, "tv", "anons", None, false));
    t.episodes_total = None;
    let none = [
        "Число серий ещё не объявлено. Других сезонов пока нет.",
        "Дата премьеры пока неизвестна.",
    ];
    assert_eq!(said(&t, None, Lang::Ru), none);
    // дата прошла, а тайтл всё ещё анонс: она уже ничего не обещает
    t.aired_on = day("2026-10-01");
    assert_eq!(said(&t, None, Lang::Ru), none);
    // первое января — известен только год
    t.aired_on = day("2027-01-01");
    assert_eq!(said(&t, None, Lang::Ru)[1], "Премьера: 2027 год.");

    t.release_status = "ongoing".into();
    t.episodes_aired = 8;
    t.episodes_total = Some(12);
    assert_eq!(
        said(&t, None, Lang::Ru),
        [
            "Вышло 8 из 12 серий. Других сезонов пока нет.",
            "Дата следующей серии пока неизвестна."
        ]
    );
    // поздний вечер по UTC — в Москве уже следующий день
    t.next_episode_at = Some("2027-01-09T22:30:00Z".parse().unwrap());
    assert_eq!(
        said(&t, None, Lang::Ru)[1],
        "Следующая серия: 10 января 2027."
    );
    assert_eq!(
        said(&t, None, Lang::En)[1],
        "The next episode airs: January 9, 2027."
    );

    t.release_status = "released".into();
    assert_eq!(
        said(&t, None, Lang::Ru)[1],
        "Анонса продолжения в каталоге нет, дата неизвестна."
    );
}

/// «Врата Штейна» во франшизе «Хаос;Голова»: источник считает основной историю, которая вышла раньше, а ищут другую.
#[test]
fn a_franchise_of_several_stories_gets_no_order() {
    let mut all = Parts::of(vec![
        part(1, "tv", "released", Some("2008-10-07"), false),
        part(2, "tv", "released", Some("2011-04-06"), true),
    ]);
    all.many_stories = Some(1);
    for i in [0, 1] {
        assert_eq!(
            said(&page(&all.items[i]), Some(&all), Lang::Ru),
            ["12 серий."]
        );
    }
}

#[test]
fn a_web_season_set_aside_by_the_source_is_not_denied() {
    let all = Parts::of(vec![
        part(1, "tv", "released", Some("2019-04-06"), false),
        part(2, "ona", "released", Some("2021-04-06"), true),
    ]);
    assert_eq!(
        said(&page(&all.items[0]), Some(&all), Lang::Ru),
        ["12 серий."]
    );
}

#[test]
fn a_guessed_order_says_so() {
    let mut all = saga();
    all.approximate = true;
    let text = said(&page(&all.items[0]), Some(&all), Lang::En)
        .pop()
        .unwrap();
    assert!(text.contains("provisional"), "{text}");
}

#[test]
fn manga_counts_chapters_and_clips_are_silent() {
    let mut t = page(&part(1, "manga", "released", Some("2009-09-09"), false));
    t.manga = Some(MangaBrief {
        chapters_total: Some(141),
        volumes_total: Some(34),
    });
    assert_eq!(
        said(&t, None, Lang::Ru),
        ["141 глава, 34 тома.", "Да, выпуск завершён."]
    );
    let clip = page(&part(2, "pv", "released", Some("2009-09-09"), false));
    assert!(said(&clip, None, Lang::Ru).is_empty());
}

fn order(all: &Parts, lang: Lang) -> Vec<String> {
    of_franchise("Saga", all, lang, now())
        .into_iter()
        .map(|a| a.answer)
        .collect()
}

#[test]
fn a_franchise_page_starts_with_the_order_the_extras_and_the_time() {
    let mut all = saga();
    all.minutes = vec![288, 120, 30, 288, 0];
    assert_eq!(
        order(&all, Lang::Ru),
        [
            "Начните с части «T1» (2019), дальше «T2» (2020), «T4» (2022), «T5» (2027).",
            "Спецвыпуски и побочные истории, сюжет понятен и без них: «T3» (2021).",
            "На вышедшую основную историю уйдёт около 12 часов.",
            "Анонсирована новая часть: «T5». Премьера: 3 апреля 2027.",
        ]
    );
    assert_eq!(
        order(&all, Lang::En),
        [
            "Start with “T1” (2019), then watch “T2” (2020), “T4” (2022), “T5” (2027).",
            "Specials and side stories, the plot is clear without them: “T3” (2021).",
            "The main story released so far takes about 12 hours.",
            "A new part has been announced: “T5”. Premieres: April 3, 2027.",
        ]
    );
    // длительность вышедшей части неизвестна: время не называем
    all.minutes[1] = 0;
    assert_eq!(order(&all, Lang::Ru).len(), 3);
}

#[test]
fn several_stories_are_named_as_such() {
    let mut all = Parts::of(vec![
        part(1, "tv", "released", Some("2008-10-07"), false),
        part(2, "tv", "released", Some("2011-04-06"), false),
    ]);
    all.many_stories = Some(1);
    assert_eq!(
        order(&all, Lang::Ru),
        [
            "Во франшизе несколько отдельных историй, единого порядка у них нет. Самая известная часть: «T2» (2011).",
            "Анонса в каталоге нет, дата неизвестна.",
        ]
    );
}
