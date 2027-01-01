//! Команды дневника: поиск и выбор тайтла по фразе (`docs/voice-commands.md`, «Поиск тайтла и сезона») на настоящем Postgres.

use anime_api::services::diary::commands::{
    Targets,
    choose::{Choice, TitleOption},
    understand,
};
use anime_commands::Lang;
use sqlx::PgPool;

/// Тайтл каталога: номер, русское название, оригинальное, дата выхода, серии.
type Row = (i64, &'static str, &'static str, &'static str, i32);

const FRIEREN: Row = (
    101,
    "Провожающая в последний путь Фрирен",
    "Sousou no Frieren",
    "2023-09-29",
    28,
);
const FRIEREN_2: Row = (
    102,
    "Провожающая в последний путь Фрирен 2",
    "Sousou no Frieren 2nd Season",
    "2026-01-16",
    10,
);
const BATTLE: Row = (201, "Магическая битва", "Jujutsu Kaisen", "2020-10-03", 24);
const BATTLE_2: Row = (
    202,
    "Магическая битва 2",
    "Jujutsu Kaisen 2nd Season",
    "2023-07-06",
    23,
);

struct Stand {
    db: PgPool,
    user: i64,
}

impl Stand {
    async fn empty(db: PgPool) -> Self {
        let user = sqlx::query_scalar("select hub.ensure_user('telegram', '77', null, null)")
            .fetch_one(&db)
            .await
            .unwrap();
        let stand = Self { db, user };
        stand
            .run("update hub.users set language = 'ru' where id = $1", user)
            .await;
        stand
    }

    async fn run(&self, sql: &'static str, id: i64) {
        sqlx::query(sql).bind(id).execute(&self.db).await.unwrap();
    }

    async fn title(&self, (id, ru, orig, day, episodes): Row) {
        sqlx::query(
            "insert into catalog.titles (id, shikimori_id, name_ru, name_orig, kind, release_status, aired_on, episodes_total, episodes_aired, synced_at)
             overriding system value values ($1, $1, nullif($2, ''), $3, 'tv', 'released', $4::date, $5, $5, now())",
        )
        .bind(id)
        .bind(ru)
        .bind(orig)
        .bind(day.parse::<chrono::NaiveDate>().ok())
        .bind(episodes)
        .execute(&self.db)
        .await
        .unwrap();
        for (name, kind) in [(ru, "main"), (orig, "orig")] {
            if !name.is_empty() {
                self.name(id, name, kind).await;
            }
        }
    }

    async fn name(&self, id: i64, name: &str, kind: &str) {
        sqlx::query("insert into catalog.title_names (title_id, name, kind) values ($1, $2, $3)")
            .bind(id)
            .bind(name)
            .bind(kind)
            .execute(&self.db)
            .await
            .unwrap();
    }

    async fn franchise(&self, ids: &[i64]) {
        sqlx::query(
            "with f as (insert into catalog.franchises default values returning id)
             insert into catalog.franchise_titles (title_id, franchise_id, side_story)
             select unnest($1::bigint[]), id, false from f",
        )
        .bind(ids)
        .execute(&self.db)
        .await
        .unwrap();
    }

    async fn watch(&self, id: i64, status: &str, progress: i32) {
        sqlx::query(
            "insert into diary.entries (user_id, title_id, status, progress) values ($1, $2, $3, $4)",
        )
        .bind(self.user)
        .bind(id)
        .bind(status)
        .bind(progress)
        .execute(&self.db)
        .await
        .unwrap();
    }

    /// Каталог и дневник из документа. Набор А — без 102 и 201, набор Б — полный.
    async fn documented(db: PgPool, full: bool) -> Self {
        let stand = Self::empty(db).await;
        for row in [
            FRIEREN,
            BATTLE_2,
            (303, "Ковбой Бибоп", "Cowboy Bebop", "1998-04-03", 26),
            (304, "Моб Психо 100", "Mob Psycho 100", "2016-07-12", 12),
            (305, "Ты и я", "Kimi to Boku.", "2011-10-04", 13),
            (306, "Тестовый онгоинг", "Test Ongoing", "2026-10-01", 12),
        ] {
            stand.title(row).await;
        }
        stand
            .name(101, "Frieren: Beyond Journey's End", "synonym")
            .await;
        if full {
            stand.title(FRIEREN_2).await;
            stand.title(BATTLE).await;
            stand.franchise(&[101, 102]).await;
            stand.franchise(&[201, 202]).await;
            stand.watch(201, "completed", 24).await;
        }
        stand.watch(101, "watching", 12).await;
        stand.watch(202, "watching", 18).await;
        stand.watch(306, "watching", 5).await;
        stand
    }

    /// Что выбрано по фразе, строкой: «202 S2», «choose_season 101 S1, 102 S2», «not_found Запрос». Лишнее число — «#9».
    async fn ask(&self, text: &str) -> Vec<String> {
        let lang = if text.is_ascii() { Lang::En } else { Lang::Ru };
        let got = understand(&self.db, self.user, text, lang).await.unwrap();
        let mut out = Vec::new();
        for targets in got.targets {
            match targets {
                Targets::Unnamed => out.push("unnamed".into()),
                Targets::TooMany => out.push("too many".into()),
                Targets::Found(list) => out.extend(list.iter().map(|t| {
                    let number = t.number.map(|n| format!(" #{}", n.value));
                    show(&t.query, &t.choice) + &number.unwrap_or_default()
                })),
            }
        }
        out
    }

    #[track_caller]
    fn check(got: Vec<String>, want: &[&str], text: &str) {
        assert_eq!(got, want, "{text}");
    }
}

fn option(o: &TitleOption) -> String {
    let season = o.season.map(|n| format!(" S{n}")).unwrap_or_default();
    let part = o.part.map(|n| format!("P{n}")).unwrap_or_default();
    format!("{}{season}{part}", o.title_id)
}

fn show(query: &str, choice: &Choice) -> String {
    match choice {
        Choice::Found(o) => option(o),
        Choice::NotFound => format!("not_found {query}"),
        Choice::Ask {
            question,
            options,
            more,
        } => {
            let list: Vec<String> = options.iter().map(option).collect();
            let more = if *more { " и ещё" } else { "" };
            format!("{} {}{more}", question.code(), list.join(", "))
        }
    }
}

/// Таблица сходства: поиск каталога находит каждый случай, а решает уровень совпадения.
#[sqlx::test]
async fn the_similarity_table(db: PgPool) {
    let stand = Stand::empty(db).await;
    for row in [
        FRIEREN,
        BATTLE,
        (303, "Ковбой Бибоп", "Cowboy Bebop", "1998-04-03", 26),
        (304, "Моб Психо 100", "Mob Psycho 100", "2016-07-12", 12),
        (307, "Атака титанов", "Shingeki no Kyojin", "2013-04-07", 25),
        (
            308,
            "Стальной алхимик",
            "Hagane no Renkinjutsushi",
            "2003-10-04",
            51,
        ),
        (
            309,
            "Клинок, рассекающий демонов",
            "Kimetsu no Yaiba",
            "2019-04-06",
            26,
        ),
        (310, "Ван-Пис", "One Piece", "1999-10-20", 1100),
        (311, "Боруто", "Boruto", "2017-04-05", 293),
    ] {
        stand.title(row).await;
    }
    for (said, want) in [
        ("фрирен", "101 S1"),
        ("фририн", "choose_title 101 S1"),
        ("магическую битву", "201 S1"),
        ("ковбоя бибопа", "303 S1"),
        ("атаку титана", "307 S1"),
        ("стального алхимика", "308 S1"),
        ("моба психо 100", "304 S1"),
        ("клинок", "309 S1"),
        ("клинка рассекающего демонов", "choose_title 309 S1"),
        ("ванпис", "choose_title 310 S1"),
        ("наруто", "not_found наруто"),
    ] {
        let text = format!("{said} в планы");
        Stand::check(stand.ask(&text).await, &[want], &text);
    }
    // сходства из документа измерены на другой версии Postgres
    for (said, name, whole, inside) in [
        ("фрирен", FRIEREN.1, 0.21, 1.0),
        ("фририн", FRIEREN.1, 0.11, 0.57),
        ("магическую битву", "магическая битва", 0.55, 0.60),
        ("ванпис", "ван-пис", 0.50, 0.50),
        ("наруто", "боруто", 0.27, 0.43),
    ] {
        let got: (f32, f32) =
            sqlx::query_as("select similarity(lower($2), $1), word_similarity($1, lower($2))")
                .bind(said)
                .bind(name)
                .fetch_one(&stand.db)
                .await
                .unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < 0.006;
        assert!(near(got.0, whole) && near(got.1, inside), "{said}: {got:?}");
    }
}

/// Набор А: сезон один, вопросов о сезоне нет.
#[sqlx::test]
async fn one_season_is_taken_without_a_question(db: PgPool) {
    let stand = Stand::documented(db, false).await;
    for (text, want) in [
        ("Ещё две серии Фрирен", &["101 S1"][..]),
        ("Two more episodes of Frieren", &["101 S1"]),
        ("Магическую битву до конца, оценка девять", &["202 S2"]),
        (
            "Finished Jujutsu Kaisen season two, rate it nine",
            &["202 S2"],
        ),
        ("Ковбоя Бибопа в планы", &["303 S1"]),
        ("Add Cowboy Bebop to my plan", &["303 S1"]),
        ("Досмотрел Тестовый онгоинг", &["306 S1"]),
        ("Моб Психо 100 в планы", &["304 S1"]),
        ("Моб Психо сто в планы", &["304 S1"]),
        ("Ты и я в планы", &["305 S1"]),
        ("Фрирен и Ковбой Бибоп в планы", &["101 S1", "303 S1"]),
        ("Ты и я и Фрирен в планы", &["305 S1", "101 S1"]),
        ("Ковбой Бибоп 1998 в планы", &["303 S1"]),
        ("Фрирен 9", &["101 S1 #9"]),
        ("Поставь девять", &["unnamed"]),
        // сезона, который назвали, в каталоге нет: первый вместо него не подставляем
        ("второй сезон Фрирен в планы", &["choose_season 101 S1"]),
        (
            "Фрирен и Ковбой Бибок в планы",
            &["not_found Фрирен и Ковбой Бибок"],
        ),
        ("Агент 007 в планы", &["not_found Агент 007"]),
    ] {
        Stand::check(stand.ask(text).await, want, text);
    }
}

/// Набор Б: сезон не назван — вопрос, «Смотрю» первым; назван — выбор без вопроса.
#[sqlx::test]
async fn several_seasons_are_asked_about(db: PgPool) {
    let stand = Stand::documented(db, true).await;
    for (text, want) in [
        (
            "Ещё две серии Фрирен",
            &["choose_season 101 S1, 102 S2"][..],
        ),
        (
            "Магическую битву до конца",
            &["choose_season 202 S2, 201 S1"],
        ),
        ("второй сезон Магической битвы до конца", &["202 S2"]),
        ("первый сезон Магической битвы до конца", &["201 S1"]),
        ("Магическая битва 2 в планы", &["202 S2"]),
        ("Магическая битва два в планы", &["202 S2"]),
        ("Фрирен 2 в планы", &["102 S2"]),
        ("Jujutsu Kaisen season two to my plan", &["202 S2"]),
        ("Jujutsu Kaisen 2 to my plan", &["202 S2"]),
        ("Фрирен 9", &["choose_season 101 S1, 102 S2 #9"]),
        ("Фририн в планы", &["choose_title 101 S1, 102 S2"]),
        (
            "третий сезон Фрирен в планы",
            &["choose_season 101 S1, 102 S2"],
        ),
        (
            "вторая часть Магической битвы в планы",
            &["choose_season 202 S2, 201 S1"],
        ),
        (
            "Ещё две серии Фрирен, второй сезон Магической битвы до конца и поставь девять",
            &["choose_season 101 S1, 102 S2", "202 S2"],
        ),
    ] {
        Stand::check(stand.ask(text).await, want, text);
    }
}

/// Фильм и OVA сезонами не считаются, их выбирают по собственному названию.
#[sqlx::test]
async fn films_and_ova_are_chosen_by_their_own_name(db: PgPool) {
    let stand = Stand::documented(db, true).await;
    stand
        .title((
            203,
            "Магическая битва 0. Фильм",
            "Jujutsu Kaisen 0 Movie",
            "2021-12-24",
            1,
        ))
        .await;
    stand
        .title((
            204,
            "Магическая битва: Скрытый запас",
            "Jujutsu Kaisen: Kaigyoku",
            "2022-05-01",
            2,
        ))
        .await;
    stand
        .run(
            "update catalog.titles set kind = 'movie' where id = $1",
            203,
        )
        .await;
    stand
        .run("update catalog.titles set kind = 'ova' where id = $1", 204)
        .await;
    for id in [203, 204] {
        stand
            .run(
                "insert into catalog.franchise_titles (title_id, franchise_id, side_story)
                 select $1, franchise_id, $1 = 204 from catalog.franchise_titles where title_id = 201",
                id,
            )
            .await;
    }
    for (text, want) in [
        ("Магическую битву до конца", "choose_season 202 S2, 201 S1"),
        ("Магическая битва 0 фильм в планы", "203"),
        ("Магическая битва скрытый запас в планы", "204"),
        ("скрытый запас в планы", "choose_title 204"),
    ] {
        Stand::check(stand.ask(text).await, &[want], text);
    }
}

#[sqlx::test]
async fn parts_of_one_season_are_asked_about(db: PgPool) {
    let stand = Stand::empty(db).await;
    for row in [
        (1, "Семья шпиона", "Spy x Family", "2022-04-09", 12),
        (
            2,
            "Семья шпиона. Часть 2",
            "Spy x Family Part 2",
            "2022-10-01",
            13,
        ),
        (
            3,
            "Семья шпиона 2",
            "Spy x Family Season 2",
            "2023-10-07",
            12,
        ),
    ] {
        stand.title(row).await;
    }
    stand.franchise(&[1, 2, 3]).await;
    for (text, want) in [
        (
            "первый сезон Семьи шпиона до конца",
            "choose_part 1 S1, 2 S1P2",
        ),
        ("первый сезон Семьи шпиона вторая часть до конца", "2 S1P2"),
        ("второй сезон Семьи шпиона до конца", "3 S2"),
        ("Семью шпиона до конца", "choose_season 1 S1, 2 S1P2, 3 S2"),
    ] {
        Stand::check(stand.ask(text).await, &[want], text);
    }
}

/// Ремейк, пропавший сезон и неизвестная дата: номер по порядку выхода был бы догадкой.
#[sqlx::test]
async fn a_guess_is_not_shown_as_a_season(db: PgPool) {
    let stand = Stand::empty(db).await;
    for row in [
        (1, "Корзинка фруктов", "Fruits Basket", "2001-07-05", 26),
        (
            2,
            "Корзинка фруктов (2019)",
            "Fruits Basket (2019)",
            "2019-04-06",
            25,
        ),
        (11, "Хвост феи", "Fairy Tail", "2009-10-12", 175),
        (12, "Хвост феи: Финал", "Fairy Tail: Final Series", "", 51),
        (21, "Повелитель", "Overlord", "2015-07-07", 13),
        (24, "Повелитель IV", "Overlord IV", "2022-07-05", 13),
        (
            25,
            "Повелитель: Новая глава",
            "Overlord: Sequel",
            "2024-07-05",
            13,
        ),
    ] {
        stand.title(row).await;
    }
    stand.franchise(&[1, 2]).await;
    stand.franchise(&[11, 12]).await;
    stand.franchise(&[21, 24, 25]).await;
    // ремейк помечен побочной историей
    stand
        .run(
            "update catalog.franchise_titles set side_story = true where title_id = $1",
            2,
        )
        .await;
    for (text, want) in [
        ("Корзинку фруктов в планы", "choose_season 1, 2"),
        (
            "второй сезон Корзинки фруктов в планы",
            "choose_season 1, 2",
        ),
        ("Корзинка фруктов 2019 года в планы", "2"),
        ("второй сезон Хвоста феи в планы", "choose_season 11, 12"),
        ("четвертый сезон Повелителя в планы", "24 S4"),
        (
            "пятый сезон Повелителя в планы",
            "choose_season 24 S4, 21, 25",
        ),
        // у продолжения своё название, сезон называть не нужно
        ("Хвост феи финал в планы", "12"),
    ] {
        Stand::check(stand.ask(text).await, &[want], text);
    }
}

#[sqlx::test]
async fn a_hidden_title_looks_like_a_missing_one(db: PgPool) {
    let stand = Stand::documented(db, true).await;
    stand
        .run(
            "update catalog.titles set is_adult = true where id = $1",
            303,
        )
        .await;
    stand
        .run(
            "update catalog.titles set is_hidden = true where id = $1",
            102,
        )
        .await;
    Stand::check(
        stand.ask("Ковбоя Бибопа в планы").await,
        &["not_found Ковбоя Бибопа"],
        "18+",
    );
    Stand::check(
        stand.ask("Ещё две серии Фрирен").await,
        &["101 S1"],
        "скрытый сезон",
    );
}

/// Неоднозначность считаем по всему каталогу, показываем пять, записи дневника первыми.
#[sqlx::test]
async fn five_options_out_of_many(db: PgPool) {
    let stand = Stand::empty(db).await;
    for (id, name) in (1..).zip([
        "Клинок ветра",
        "Клинок огня",
        "Клинок воды",
        "Клинок земли",
        "Клинок луны",
        "Клинок солнца",
        "Клинок судьбы",
    ]) {
        stand.title((id, name, "Blade", "2020-01-10", 12)).await;
    }
    stand.watch(7, "planned", 0).await;
    let got = stand.ask("Клинок в планы").await.remove(0);
    assert!(
        got.starts_with("choose_title 7 S1, ") && got.ends_with(" и ещё"),
        "{got}"
    );
    assert_eq!(got.matches(" S1").count(), 5, "{got}");
}

/// Слова команды внутри известного названия остаются названием.
#[sqlx::test]
async fn a_title_with_words_of_a_command(db: PgPool) {
    let stand = Stand::empty(db).await;
    for row in [
        (
            1,
            "Второй сезон любви",
            "Koi no Second Season",
            "2020-01-10",
            12,
        ),
        (2, "", "Read or Die", "2001-05-23", 3),
        (
            3,
            "Клинок, рассекающий демонов",
            "Kimetsu no Yaiba",
            "2019-04-06",
            26,
        ),
    ] {
        stand.title(row).await;
    }
    for (text, want) in [
        ("Второй сезон любви в планы", "1 S1"),
        ("Read or Die to my plan", "2 S1"),
        ("Посмотрел Клинок, рассекающий демонов до конца", "3 S1"),
    ] {
        Stand::check(stand.ask(text).await, &[want], text);
    }
}

/// Разбор фразы ничего не пишет и останавливается на пределе поисков.
#[sqlx::test]
async fn searches_are_limited_and_nothing_is_written(db: PgPool) {
    let stand = Stand::documented(db, true).await;
    let count = || async {
        sqlx::query_scalar::<_, i64>(
            "select (select count(*) from diary.entries) + (select count(*) from hub.outbox)
                  + (select count(*) from catalog.titles)",
        )
        .fetch_one(&stand.db)
        .await
        .unwrap()
    };
    let before = count().await;
    let names: Vec<String> = ["альфа", "бета", "гамма", "дельта", "эпсилон", "дзета"]
        .iter()
        .map(|n| format!("{n} один, {n} раз, {n} мир в планы."))
        .collect();
    let got = stand.ask(&names.join(" ")).await;
    assert!(got.first().unwrap().starts_with("not_found"), "{got:?}");
    assert_eq!(got.last().unwrap(), "too many");
    assert_eq!(count().await, before);
}
