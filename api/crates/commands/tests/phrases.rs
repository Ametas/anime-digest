//! Фразы первой версии (`docs/voice-commands.md`) и правила вокруг них. Ожидание записано строкой: названия через « + »,
//! варианты прочтения через « | », потом намерение.

use anime_commands::{Control, Counted, Lang, Mention, Parsed, Span, counted, parse};

fn names(m: &Mention) -> String {
    let readings: Vec<String> = m
        .readings
        .iter()
        .map(|group| {
            let names: Vec<&str> = group.iter().map(|n| n.text.as_str()).collect();
            names.join(" + ")
        })
        .collect();
    readings.join(" | ")
}

fn show(m: &Mention) -> String {
    let mut out = vec![names(m)];
    out.extend(m.season.map(|n| format!("S{n}")));
    out.extend(m.part.map(|n| format!("P{n}")));
    out.extend(m.year.map(|n| format!("Y{n}")));
    out.extend(m.steps.map(|s| format!("{s:?}")));
    out.extend(m.status.map(|s| s.as_str().to_owned()));
    out.extend(m.rating.map(|r| format!("{r:?}")));
    out.extend(m.row.map(|r| format!("{r:?}")));
    out.extend(m.number.map(|n| format!("#{}", n.value)));
    out.join(" ").trim().to_owned()
}

fn cut(text: &str, span: Span) -> String {
    text.chars()
        .skip(span.start)
        .take(span.end - span.start)
        .collect()
}

fn render(text: &str, parsed: &Parsed) -> Vec<String> {
    let mentions = parsed.mentions.iter().map(show);
    let unparsed = parsed
        .unparsed
        .iter()
        .map(|u| format!("! {}: {}", u.reason.code(), cut(text, u.span)));
    mentions.chain(unparsed).collect()
}

#[track_caller]
fn check(lang: Lang, cases: &[(&str, &[&str])]) {
    for (text, want) in cases {
        assert_eq!(render(text, &parse(text, lang, &[])), *want, "{text}");
    }
}

#[test]
fn russian_phrases_of_the_first_version() {
    check(
        Lang::Ru,
        &[
            ("Ещё две серии Фрирен", &["Фрирен Delta(2)"]),
            ("Фрирен плюс 2", &["Фрирен Delta(2)"]),
            ("Посмотрел серию Фрирен", &["Фрирен Delta(1)"]),
            ("Следующая серия Фрирен", &["Фрирен Delta(1)"]),
            ("Посмотрел пять серий Фрирен", &["Фрирен Count(5)"]),
            ("Фрирен на пятнадцатой серии", &["Фрирен Progress(15)"]),
            (
                "Посмотрел пятнадцатую серию Фрирен",
                &["Фрирен Progress(15)"],
            ),
            ("Посмотрел пятую серию Фрирен", &["Фрирен Progress(5)"]),
            ("Минус одна серия Фрирен", &["Фрирен Delta(-1)"]),
            ("Досмотрел Фрирен", &["Фрирен completed"]),
            ("Посмотрел Фрирен", &["Фрирен completed"]),
            ("Фрирен просмотрено", &["Фрирен completed"]),
            (
                "Магическую битву до конца, оценка девять",
                &["Магическую битву completed Set(9)"],
            ),
            ("Верни Фрирен в планы", &["Фрирен planned"]),
            ("Хочу посмотреть Фрирен", &["Фрирен planned"]),
            ("Смотрю Фрирен", &["Фрирен watching"]),
            ("Начал смотреть Фрирен", &["Фрирен watching"]),
            ("Отложи Фрирен", &["Фрирен on_hold"]),
            ("Фрирен на паузу", &["Фрирен on_hold"]),
            ("Бросил Фрирен", &["Фрирен dropped"]),
            ("Фрирен в брошенные", &["Фрирен dropped"]),
            ("Фрирен, девять из десяти", &["Фрирен Set(9)"]),
            ("Поставь Фрирен 9 баллов", &["Фрирен Set(9)"]),
            ("Убери оценку Фрирен", &["Фрирен Clear"]),
            ("Ковбоя Бибопа в планы", &["Ковбоя Бибопа planned"]),
            ("Хочу посмотреть Ковбоя Бибопа", &["Ковбоя Бибопа planned"]),
            ("Начал смотреть Ковбоя Бибопа", &["Ковбоя Бибопа watching"]),
            ("Бросил Ковбоя Бибопа", &["Ковбоя Бибопа dropped"]),
            (
                "Посмотрел пять серий Ковбоя Бибопа",
                &["Ковбоя Бибопа Count(5)"],
            ),
            ("Ещё две серии Ковбоя Бибопа", &["Ковбоя Бибопа Delta(2)"]),
            ("Ковбой Бибоп, девять из десяти", &["Ковбой Бибоп Set(9)"]),
            (
                "Досмотрел Тестовый онгоинг",
                &["Тестовый онгоинг completed"],
            ),
            ("Моб Психо 100 в планы", &["Моб Психо 100 planned"]),
            ("Ты и я в планы", &["Ты и я | Ты + я planned"]),
            ("второй сезон Магической битвы", &["Магической битвы S2"]),
            ("Магическая битва 2", &["Магическая битва 2"]),
        ],
    );
}

#[test]
fn english_phrases_of_the_first_version() {
    check(
        Lang::En,
        &[
            ("Two more episodes of Frieren", &["Frieren Delta(2)"]),
            ("Watched an episode of Frieren", &["Frieren Delta(1)"]),
            ("Watched five episodes of Frieren", &["Frieren Count(5)"]),
            ("Frieren up to episode 15", &["Frieren Progress(15)"]),
            ("Frieren episode 5", &["Frieren Progress(5)"]),
            ("Frieren minus one episode", &["Frieren Delta(-1)"]),
            ("Finished Frieren", &["Frieren completed"]),
            (
                "Finished Jujutsu Kaisen season two, rate it nine",
                &["Jujutsu Kaisen S2 completed Set(9)"],
            ),
            ("Plan to watch Frieren", &["Frieren planned"]),
            ("Started watching Frieren", &["Frieren watching"]),
            ("Put Frieren on hold", &["Frieren on_hold"]),
            ("Dropped Frieren", &["Frieren dropped"]),
            ("Rate Frieren nine", &["Frieren Set(9)"]),
            ("Clear Frieren’s rating", &["Frieren Clear"]),
            ("Add Cowboy Bebop to my plan", &["Cowboy Bebop planned"]),
            ("Started watching Cowboy Bebop", &["Cowboy Bebop watching"]),
            ("Mob Psycho 100 to my plan", &["Mob Psycho 100 planned"]),
            ("You and I to my plan", &["You and I | You + I planned"]),
            ("Dr. Stone to my plan", &["Dr. Stone planned"]),
            ("No Game No Life to my plan", &["No Game No Life planned"]),
            ("Remove Frieren", &["Frieren Exclude"]),
            ("I'm on episode 14", &["Progress(14)"]),
        ],
    );
}

#[test]
fn several_titles_in_one_phrase() {
    check(
        Lang::Ru,
        &[
            (
                "Ещё две серии Фрирен, второй сезон Магической битвы до конца и поставь девять, и что-нибудь ещё",
                &[
                    "Фрирен Delta(2)",
                    "Магической битвы S2 completed Set(9)",
                    "! unclear: и что-нибудь ещё",
                ],
            ),
            // распознавание речи часто не ставит знаков
            (
                "ещё две серии фрирен второй сезон магической битвы до конца и поставь девять",
                &["фрирен Delta(2)", "магической битвы S2 completed Set(9)"],
            ),
            (
                "Фрирен до конца Бибоп в планы",
                &["Фрирен completed", "Бибоп planned"],
            ),
            (
                "Фрирен и Ковбой Бибоп в планы",
                &["Фрирен и Ковбой Бибоп | Фрирен + Ковбой Бибоп planned"],
            ),
            (
                "В планы Фрирен и Ковбоя Бибопа",
                &["Фрирен и Ковбоя Бибопа | Фрирен + Ковбоя Бибопа planned"],
            ),
            (
                "Фрирен и Бибоп, девять из десяти",
                &["Фрирен и Бибоп | Фрирен + Бибоп Set(9)"],
            ),
            (
                "Ты и я и Фрирен в планы",
                &["Ты и я и Фрирен | Ты + я и Фрирен | Ты и я + Фрирен | Ты + я + Фрирен planned"],
            ),
            // сезон относится только к своему названию
            (
                "В планы Фрирен и второй сезон Магической битвы",
                &["Фрирен planned", "Магической битвы S2 planned"],
            ),
            (
                "Фрирен, ещё две серии, Ковбой Бибоп в планы",
                &["Фрирен Delta(2)", "Ковбой Бибоп planned"],
            ),
        ],
    );
    let text = "Ещё две серии Фрирен, второй сезон Магической битвы до конца и поставь девять, и что-нибудь ещё";
    let span = parse(text, Lang::Ru, &[]).unparsed[0].span;
    assert_eq!((span.start, span.end), (79, 95));
}

#[test]
fn a_rating_belongs_to_the_nearest_title_only_when_it_is_clear() {
    check(
        Lang::Ru,
        &[
            ("Поставь девять", &["Set(9)"]),
            (
                "Досмотрел Фрирен и поставь ему девятку",
                &["Фрирен completed Set(9)"],
            ),
            (
                "Фрирен в планы. Поставь девять",
                &["Фрирен planned", "Set(9)"],
            ),
            (
                "Ещё две серии Фрирен, Бибоп до конца, поставь девять",
                &["Фрирен Delta(2)", "Бибоп completed", "Set(9)"],
            ),
            (
                "Ещё две серии Фрирен, Бибоп до конца, оценка девять",
                &["Фрирен Delta(2)", "Бибоп completed Set(9)"],
            ),
            // после отменённого куска ближайший тайтл уже не тот
            (
                "Ещё две серии Бибопа, не закончил Фрирен и поставь девять",
                &["Бибопа Delta(2)", "Set(9)", "! negated: не закончил Фрирен"],
            ),
            ("Поставь одиннадцать баллов", &["Set(11)"]),
        ],
    );
}

#[test]
fn a_number_means_something_only_next_to_its_unit() {
    check(
        Lang::Ru,
        &[
            ("Посмотрел 15 серию Фрирен", &["Фрирен Progress(15)"]),
            ("Посмотрел 3 серии Фрирен", &["Фрирен Count(3)"]),
            ("до 15 серии Фрирен", &["Фрирен Progress(15)"]),
            ("Посмотрел 21 серию Фрирен", &["Фрирен Count(21)"]),
            (
                "Посмотрел тысяча сто серий Ван-Писа",
                &["Ван-Писа Count(1100)"],
            ),
            ("Досмотрел Фрирен до пятой серии", &["Фрирен Progress(5)"]),
            (
                "Бросил Фрирен на пятой серии",
                &["Фрирен Progress(5) dropped"],
            ),
            ("Моб Психо 100 девять баллов", &["Моб Психо 100 Set(9)"]),
            ("Поставь Моб Психо 100 девять", &["Моб Психо 100 Set(9)"]),
            ("86 в планы", &["86 planned"]),
            ("Ещё две серии 86", &["86 Delta(2)"]),
            (
                "Ковбой Бибоп 1998 года в планы",
                &["Ковбой Бибоп Y1998 planned"],
            ),
            (
                "Посмотрел ноль серий Фрирен",
                &["! unclear: Посмотрел ноль серий Фрирен"],
            ),
            ("Фрирен 7,5 баллов", &["! unclear: Фрирен 7,5 баллов"]),
            (
                "Посмотрел два сезона Фрирен",
                &["! unclear: Посмотрел два сезона Фрирен"],
            ),
            (
                "Фрирен до конца и ещё две серии",
                &["Фрирен completed", "! unclear: и ещё две серии"],
            ),
        ],
    );
    let parsed = parse("Фрирен 9", Lang::Ru, &[]);
    let bare = parsed.mentions[0].readings[0][0].bare.as_ref().unwrap();
    assert_eq!((bare.text.as_str(), bare.number.value), ("Фрирен", 9));
}

#[test]
fn a_negated_part_changes_nothing() {
    for (lang, text) in [
        (Lang::Ru, "Не закончил Фрирен"),
        (Lang::Ru, "не ставь девять"),
        (Lang::Ru, "Фрирен не досмотрел"),
        (Lang::Ru, "Ещё не закончил Фрирен"),
        (Lang::En, "Didn't finish Frieren"),
        (Lang::En, "I don't want to watch Frieren"),
    ] {
        check(lang, &[(text, &[&format!("! negated: {text}")])]);
    }
}

#[test]
fn unsupported_requests_are_named() {
    for (lang, text, code) in [
        (Lang::Ru, "Удали Фрирен из дневника", "unsupported_delete"),
        (Lang::Ru, "Ещё три главы", "unsupported_manga"),
        (Lang::Ru, "прочитал два тома", "unsupported_manga"),
        (
            Lang::Ru,
            "Всё из списка в просмотренное",
            "unsupported_bulk",
        ),
        (
            Lang::Ru,
            "Запиши заметку, что бросил Фрирен, и поставь девять",
            "unsupported_note",
        ),
        (Lang::Ru, "Пересматриваю Фрирен", "unclear"),
        (Lang::Ru, "Добавь Фрирен", "unclear"),
        (
            Lang::En,
            "Delete Frieren from my diary",
            "unsupported_delete",
        ),
        (Lang::En, "Two more chapters", "unsupported_manga"),
        (Lang::En, "Everything to completed", "unsupported_bulk"),
        (
            Lang::En,
            "Add a note that Frieren is great, rate it nine",
            "unsupported_note",
        ),
    ] {
        check(lang, &[(text, &[&format!("! {code}: {text}")])]);
    }
}

#[test]
fn replies_to_an_open_draft() {
    check(
        Lang::Ru,
        &[
            ("первый", &["#1"]),
            ("Первый сезон", &["S1"]),
            ("2019 год", &["Y2019"]),
            ("Я на 14-й", &["Progress(14)"]),
            ("минус одна", &["Delta(-1)"]),
            ("ещё три", &["Delta(3)"]),
            ("всего три", &["Progress(3)"]),
            ("Убери Фрирен", &["Фрирен Exclude"]),
            ("Верни Фрирен", &["Фрирен Restore"]),
            (
                "Клинок, рассекающий демонов",
                &["Клинок, рассекающий демонов | Клинок + рассекающий демонов"],
            ),
        ],
    );
    for (text, want) in [
        ("Нет, Фрирен три серии", "Фрирен Count(3)"),
        ("Нет, три", "#3"),
    ] {
        let parsed = parse(text, Lang::Ru, &[]);
        assert!(parsed.correction);
        assert_eq!(render(text, &parsed), [want]);
    }
    for (lang, text, want) in [
        (Lang::Ru, "Отмена", Control::Cancel),
        (Lang::Ru, "Нет, не надо", Control::Cancel),
        (Lang::Ru, "Нет.", Control::No),
        (Lang::Ru, "Записать", Control::Save),
        (Lang::En, "Never mind", Control::Cancel),
        (Lang::En, "Save it", Control::Save),
    ] {
        let parsed = parse(text, lang, &[]);
        assert_eq!(parsed.control, Some(want), "{text}");
        assert!(parsed.mentions.is_empty() && parsed.unparsed.is_empty());
    }
    let parsed = parse("Фрирен в планы и запиши", Lang::Ru, &[]);
    assert_eq!(parsed.control, Some(Control::Save));
    assert_eq!(parsed.mentions.len(), 1);
}

/// Название, в котором есть слова команд: вызывающий видит его среди кусков `wider` и разбирает фразу заново.
#[test]
fn a_known_title_beats_the_grammar() {
    for (lang, text, title, want) in [
        (
            Lang::Ru,
            "Второй сезон любви в планы",
            "Второй сезон любви",
            "Второй сезон любви planned",
        ),
        (
            Lang::Ru,
            "Посмотрел Клинок, рассекающий демонов до конца",
            "Клинок, рассекающий демонов",
            "Клинок, рассекающий демонов completed",
        ),
        (
            Lang::En,
            "Read or Die to my plan",
            "Read or Die",
            "Read or Die planned",
        ),
    ] {
        let first = parse(text, lang, &[]);
        assert_ne!(render(text, &first), [want]);
        let found = first.wider.iter().find(|n| n.text == title);
        let span = found.unwrap_or_else(|| panic!("{title}")).span;
        assert_eq!(render(text, &parse(text, lang, &[span])), [want]);
    }
}

#[test]
fn watched_episodes_depend_on_the_progress() {
    for (n, progress, want) in [
        (5, Some(12), Counted::Delta(5)),
        (5, None, Counted::Progress(5)),
        (5, Some(0), Counted::Progress(5)),
        (3, Some(1), Counted::Ask),
        (3, Some(3), Counted::Ask),
        (3, Some(4), Counted::Delta(3)),
    ] {
        assert_eq!(counted(n, progress), want, "{n} при {progress:?}");
    }
}

/// Любой набор слов разбирается без паники, а все куски лежат внутри фразы и режутся по границам слов.
#[test]
fn any_mix_of_words_is_parsed() {
    let ru = "фрирен и , . ещё две серии 100 не я поставь оценку второй сезон в планы до конца убери заметку нет из 7,5 - + всё год";
    let en = "frieren's and , . more two episodes 100 not i rate rating second season to my plan the end remove note no of 7.5 - + all s2";
    let mut seed = 7_u64;
    for (lang, words) in [(Lang::Ru, ru), (Lang::En, en)] {
        let words: Vec<&str> = words.split(' ').collect();
        for round in 0..1000 {
            let mut text = String::new();
            for _ in 0..=round % 12 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                text += words[(seed >> 33) as usize % words.len()];
                text.push(' ');
            }
            let parsed = parse(&text, lang, &[]);
            let len = text.chars().count();
            let spans = parsed
                .unparsed
                .iter()
                .map(|u| u.span)
                .chain(parsed.mentions.iter().map(|m| m.span))
                .chain(parsed.wider.iter().map(|n| n.span));
            for span in spans {
                assert!(span.start < span.end && span.end <= len, "{text}");
                let known = parse(&text, lang, &[span]);
                assert!(known.mentions.len() + known.unparsed.len() <= 12, "{text}");
            }
        }
    }
    let long = ["1 ".repeat(250), "ещё ".repeat(125), "а, ".repeat(160)];
    for text in ["", " ", ", . !", "нет", "🦔"]
        .into_iter()
        .chain(long.iter().map(String::as_str))
    {
        parse(text, Lang::Ru, &[]);
    }
}
