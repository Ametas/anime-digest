//! Приём записей источников в каталог: сопоставление, слияние, карантин, 18+, расписание. Нужен DATABASE_URL (sqlx::test).

use anime_api::services::{
    catalog::{
        self,
        ingest::{self, Outcome, QuarantineKind},
        visibility,
    },
    providers::{
        BadRecord, CrossId, GenreEntry, NameEntry, NameKind, ProvidersConfig, ReleaseStatus,
        ScheduleEvent, ScheduleKind, SourceTitle, TimePrecision, anilibria, text::normalize,
    },
};
use chrono::{DateTime, Utc};
use sqlx::PgPool;

fn cfg(extra: &[(&str, &str)]) -> ProvidersConfig {
    let mut vars: Vec<(String, String)> = vec![
        (
            "CATALOG_PROVIDERS".into(),
            "shikimori,anilist,mal,anilibria".into(),
        ),
        ("MAL_CLIENT_ID".into(), "x".into()),
        ("CATALOG_ALLOW_UNCONFIRMED".into(), "true".into()),
        // тесты проверяют источник, который тайтлов не создаёт (по умолчанию AniLiberty их создаёт)
        ("ANILIBRIA_CAN_CREATE".into(), "false".into()),
    ];
    for (k, v) in extra {
        vars.retain(|(key, _)| key != k);
        vars.push((k.to_string(), v.to_string()));
    }
    ProvidersConfig::from_lookup(&|key| vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
        .unwrap()
}

fn all(_: &str) -> bool {
    true
}

fn name(n: &str, kind: NameKind, lang: Option<&str>) -> NameEntry {
    NameEntry {
        name: n.into(),
        kind,
        lang: lang.map(str::to_string),
    }
}

fn rec(provider: &str, ext: &str, f: impl FnOnce(&mut SourceTitle)) -> SourceTitle {
    let mut r = SourceTitle {
        provider: provider.into(),
        external_id: ext.into(),
        names: vec![name(&format!("Title {ext}"), NameKind::Orig, None)],
        release_status: Some(ReleaseStatus::Released),
        kind: Some("tv".into()),
        ..Default::default()
    };
    f(&mut r);
    r
}

fn mal(id: &str) -> Vec<CrossId> {
    vec![CrossId {
        provider: "mal".into(),
        id: id.into(),
    }]
}

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string()))
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn ingest(pool: &PgPool, r: &SourceTitle) -> Outcome {
    ingest::ingest_title(pool, &cfg(&[]), &all, r)
        .await
        .unwrap()
}

fn solo_shikimori() -> SourceTitle {
    rec("shikimori", "52299", |r| {
        r.names = vec![
            name("Поднятие уровня в одиночку", NameKind::Main, Some("ru")),
            name("Ore dake Level Up na Ken", NameKind::Orig, None),
            name("Solo Leveling", NameKind::Synonym, Some("en")),
        ];
        r.cross_ids = mal("52299");
        r.episodes_total = Some(12);
        r.score = Some(8.1);
        r.description = Some("Описание Shikimori".into());
        r.genres = vec![GenreEntry {
            key: "1".into(),
            name_ru: Some("Экшен".into()),
            name_en: Some("Action".into()),
        }];
        r.adult = Some(false);
        r.url = Some("https://shikimori.io/animes/52299".into());
    })
}

fn solo_anilist() -> SourceTitle {
    rec("anilist", "151807", |r| {
        r.names = vec![
            name("Ore dake Level Up na Ken", NameKind::Orig, None),
            name("Solo Leveling", NameKind::Synonym, Some("en")),
        ];
        r.cross_ids = mal("52299");
        r.episodes_total = Some(12);
        r.score = Some(8.0);
        r.description = Some("English synopsis".into());
        r.genres = vec![
            GenreEntry {
                key: "Action".into(),
                name_ru: None,
                name_en: Some("Action".into()),
            },
            GenreEntry {
                key: "Fantasy".into(),
                name_ru: None,
                name_en: Some("Fantasy".into()),
            },
        ];
        r.adult = Some(false);
        r.url = Some("https://anilist.co/anime/151807".into());
    })
}

fn solo_liberty() -> SourceTitle {
    rec("anilibria", "9600", |r| {
        r.names = vec![
            name("Поднятие уровня в одиночку", NameKind::Main, Some("ru")),
            name("Ore dake Level Up na Ken", NameKind::Orig, None),
        ];
        r.cross_ids = vec![
            CrossId {
                provider: "shikimori".into(),
                id: "52299".into(),
            },
            CrossId {
                provider: "mal".into(),
                id: "52299".into(),
            },
        ];
        r.adult = Some(false);
        r.genres = vec![GenreEntry {
            key: "29".into(),
            name_ru: Some("Фэнтези".into()),
            name_en: None,
        }];
    })
}

// ---------- создание и склейка ----------

#[sqlx::test]
async fn a_new_title_is_created_with_ids_names_genres_and_provenance(pool: PgPool) {
    let out = ingest(&pool, &solo_shikimori()).await;
    let Outcome::Created(id) = out else {
        panic!("{out:?}")
    };
    let row: (String, Option<String>, Option<i64>, Option<i64>, bool, serde_json::Value) = sqlx::query_as(
        "select name_orig, name_ru, shikimori_id, mal_id, is_adult, field_sources from catalog.titles where id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row.0, "Ore dake Level Up na Ken");
    assert_eq!(row.1.as_deref(), Some("Поднятие уровня в одиночку"));
    assert_eq!((row.2, row.3, row.4), (Some(52299), Some(52299), false));
    assert_eq!(
        row.5["score"]["p"], "shikimori",
        "известно, из какого источника и когда пришло значение"
    );
    assert!(row.5["score"]["at"].is_string());
    assert_eq!(
        count(
            &pool,
            &format!("select count(*) from catalog.title_external_ids where title_id = {id}")
        )
        .await,
        2,
        "shikimori и mal (по перекрёстной ссылке)"
    );
    assert_eq!(
        count(&pool, "select count(*) from catalog.source_records").await,
        1
    );
    assert_eq!(count(&pool, &format!("select count(*) from catalog.title_names where title_id = {id} and provider = 'shikimori'")).await, 3);
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.genres where code = 'action'"
        )
        .await,
        1
    );
    // тайтл виден в поиске и карточке
    visibility::require_visible(&mut pool.acquire().await.unwrap(), id)
        .await
        .unwrap();
    assert_eq!(
        catalog::card(&pool, &cfg(&[]), 1, id)
            .await
            .unwrap()
            .title
            .name,
        "Поднятие уровня в одиночку"
    );
    // повторный приём той же записи ничего не меняет
    assert_eq!(
        ingest(&pool, &solo_shikimori()).await,
        Outcome::Unchanged(id)
    );
}

#[sqlx::test]
async fn all_four_sources_merge_into_one_title_in_any_order(pool: PgPool) {
    let recs = [solo_shikimori(), solo_anilist(), solo_liberty()];
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0], [2, 0, 1]] {
        sqlx::query("truncate catalog.title_external_ids, catalog.source_records, catalog.quarantine, catalog.titles restart identity cascade").execute(&pool).await.unwrap();
        for i in order {
            ingest(&pool, &recs[i]).await;
        }
        // AniLiberty не создаёт тайтлы: если она пришла раньше остальных, её запись ждала в карантине, и фоновый разбор её привязывает
        ingest::resolve_quarantine(&pool, &cfg(&[]), &all, 100)
            .await
            .unwrap();
        assert_eq!(
            count(&pool, "select count(*) from catalog.titles").await,
            1,
            "порядок {order:?}: без дублей"
        );
        let ids: Vec<(String, String)> = sqlx::query_as(
            "select provider, external_id from catalog.title_external_ids order by provider",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            ids,
            [
                ("anilibria", "9600"),
                ("anilist", "151807"),
                ("mal", "52299"),
                ("shikimori", "52299")
            ]
            .map(|(a, b)| (a.to_string(), b.to_string())),
            "порядок {order:?}"
        );
        assert_eq!(
            count(&pool, "select count(*) from catalog.source_records").await,
            3,
            "порядок {order:?}: записи всех трёх источников привязаны"
        );
        let t: (Option<String>, Option<f64>, Option<String>) =
            sqlx::query_as("select name_ru, score::float8, description from catalog.titles")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(t.0.as_deref(), Some("Поднятие уровня в одиночку"));
        assert_eq!(t.1, Some(8.1), "оценка по приоритету Shikimori");
        assert_eq!(t.2.as_deref(), Some("Описание Shikimori"));
    }
}

#[sqlx::test]
async fn sources_that_cannot_create_titles_wait_in_quarantine_until_the_title_appears(
    pool: PgPool,
) {
    let liberty = solo_liberty();
    assert_eq!(
        ingest(&pool, &liberty).await,
        Outcome::Quarantined(QuarantineKind::UnknownEntity)
    );
    assert_eq!(
        count(&pool, "select count(*) from catalog.titles").await,
        0,
        "мусорные тайтлы не создаются"
    );
    assert_eq!(count(&pool, "select count(*) from catalog.quarantine where status = 'open' and kind = 'unknown_entity'").await, 1);
    // повторный приём не плодит записи карантина
    ingest(&pool, &liberty).await;
    assert_eq!(
        count(&pool, "select count(*) from catalog.quarantine").await,
        1
    );
    // тайтл появился из Shikimori: фоновый разбор привязывает AniLiberty по перекрёстному id
    ingest(&pool, &solo_shikimori()).await;
    assert_eq!(
        ingest::resolve_quarantine(&pool, &cfg(&[]), &all, 10)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.quarantine where status = 'open'"
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.title_external_ids where provider = 'anilibria'"
        )
        .await,
        1
    );
    assert_eq!(count(&pool, "select count(*) from catalog.titles").await, 1);
}

// ---------- ложные склейки и конфликты ----------

#[sqlx::test]
async fn equal_names_without_a_shared_id_are_never_merged_automatically(pool: PgPool) {
    let first = rec("shikimori", "120", |r| {
        r.names = vec![name("Fruits Basket", NameKind::Orig, None)]
    });
    let Outcome::Created(a) = ingest(&pool, &first).await else {
        panic!()
    };
    // ремейк с тем же названием и другим id: на карантин с кандидатом, а не склейка и не дубль
    let second = rec("anilist", "105334", |r| {
        r.names = vec![name("Fruits Basket", NameKind::Orig, None)]
    });
    assert_eq!(
        ingest(&pool, &second).await,
        Outcome::Quarantined(QuarantineKind::AmbiguousMatch)
    );
    let candidates: serde_json::Value = sqlx::query_scalar(
        "select candidates from catalog.quarantine where kind = 'ambiguous_match'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(candidates[0]["title_id"], a);
    assert_eq!(count(&pool, "select count(*) from catalog.titles").await, 1);
    // разные названия — разные тайтлы
    assert!(matches!(
        ingest(&pool, &rec("shikimori", "121", |_| {})).await,
        Outcome::Created(_)
    ));
    assert!(matches!(
        ingest(&pool, &rec("shikimori", "122", |_| {})).await,
        Outcome::Created(_)
    ));
    assert_eq!(count(&pool, "select count(*) from catalog.titles").await, 3);
    // человек решает: закрепить за найденным кандидатом
    ingest::pin(
        &pool,
        &cfg(&[]),
        &all,
        &ingest::PinRequest {
            provider: "anilist",
            external_id: "105334",
            title_id: a,
            note: Some("тот же сериал"),
            by: "admin:test",
        },
    )
    .await
    .unwrap();
    assert_eq!(count(&pool, "select count(*) from catalog.title_external_ids where title_id = (select min(id) from catalog.titles) and provider = 'anilist'").await, 1);
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.quarantine where status = 'open'"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn conflicting_ids_go_to_quarantine_and_never_merge_titles(pool: PgPool) {
    let Outcome::Created(a) =
        ingest(&pool, &rec("shikimori", "1", |r| r.cross_ids = mal("1"))).await
    else {
        panic!()
    };
    let Outcome::Created(b) =
        ingest(&pool, &rec("shikimori", "2", |r| r.cross_ids = mal("2"))).await
    else {
        panic!()
    };
    // запись AniLiberty ссылается сразу на два разных тайтла
    let both = rec("anilist", "77", |r| {
        r.cross_ids = vec![
            CrossId {
                provider: "mal".into(),
                id: "1".into(),
            },
            CrossId {
                provider: "shikimori".into(),
                id: "2".into(),
            },
        ]
    });
    assert_eq!(
        ingest(&pool, &both).await,
        Outcome::Quarantined(QuarantineKind::IdConflict)
    );
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.title_external_ids where provider = 'anilist'"
        )
        .await,
        0
    );
    // у тайтла уже есть id AniList, а новая запись AniList с тем же mal id — другой тайтл AniList
    ingest(&pool, &rec("anilist", "10", |r| r.cross_ids = mal("1"))).await;
    assert_eq!(
        ingest(&pool, &rec("anilist", "11", |r| r.cross_ids = mal("1"))).await,
        Outcome::Quarantined(QuarantineKind::IdConflict)
    );
    // существующее соответствие побеждает: перекрёстный id другого тайтла лишь фиксируется в карантине
    let drift = rec("anilist", "10", |r| {
        r.cross_ids = mal("2");
        r.score = Some(7.0);
    });
    assert!(matches!(ingest(&pool, &drift).await, Outcome::Updated(t) if t == a));
    assert_eq!(count(&pool, &format!("select count(*) from catalog.title_external_ids where title_id = {b} and provider = 'anilist'")).await, 0);
    assert!(
        count(
            &pool,
            "select count(*) from catalog.quarantine where kind = 'id_conflict' and status = 'open'"
        )
        .await
            >= 2
    );
    assert_eq!(count(&pool, "select count(*) from catalog.titles").await, 2);
}

#[sqlx::test]
async fn manual_pin_and_unlink_work_and_unlink_survives_the_next_sync(pool: PgPool) {
    ingest(&pool, &solo_shikimori()).await;
    let Outcome::Linked(t) = ingest(&pool, &solo_anilist()).await else {
        panic!()
    };
    assert_eq!(
        count(
            &pool,
            "select score::float8::int::bigint from catalog.titles"
        )
        .await,
        8,
        "оценка Shikimori 8.1"
    );
    // разрыв: AniList больше не часть тайтла; его данные перестают влиять, а дальше не привязывается к нему автоматически
    assert_eq!(
        ingest::unlink(&pool, &cfg(&[]), &all, "anilist", "151807", "admin:test")
            .await
            .unwrap(),
        Some(t)
    );
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.title_external_ids where provider = 'anilist'"
        )
        .await,
        0
    );
    assert_eq!(count(&pool, &format!("select count(*) from catalog.title_names where title_id = {t} and provider = 'anilist'")).await, 0, "названия, пришедшие от AniList, убраны");
    assert_eq!(count(&pool, "select count(*) from catalog.genres g join catalog.title_genres tg on tg.genre_id = g.id where g.code = 'fantasy'").await, 0);
    let again = ingest(&pool, &solo_anilist()).await;
    assert!(
        matches!(again, Outcome::Created(n) if n != t),
        "запись разорванного соответствия образует отдельный тайтл: {again:?}"
    );
    assert_eq!(count(&pool, &format!("select count(*) from catalog.title_external_ids where title_id = {t} and provider = 'anilist'")).await, 0);
    // закрепление возвращает: тайтл-двойник освобождает id, и запись снова привязывается к исходному
    let Outcome::Created(dup) = again else {
        panic!()
    };
    ingest::unlink(&pool, &cfg(&[]), &all, "anilist", "151807", "admin:test")
        .await
        .unwrap();
    ingest::pin(
        &pool,
        &cfg(&[]),
        &all,
        &ingest::PinRequest {
            provider: "anilist",
            external_id: "151807",
            title_id: t,
            note: None,
            by: "admin:test",
        },
    )
    .await
    .unwrap();
    assert_eq!(count(&pool, &format!("select count(*) from catalog.title_external_ids where title_id = {t} and provider = 'anilist' and origin = 'manual'")).await, 1);
    assert_eq!(ingest(&pool, &solo_anilist()).await, Outcome::Unchanged(t));
    assert_ne!(dup, t);
    // закрепление нельзя поставить поверх чужого id того же провайдера
    let err = ingest::pin(
        &pool,
        &cfg(&[]),
        &all,
        &ingest::PinRequest {
            provider: "anilist",
            external_id: "999",
            title_id: t,
            note: None,
            by: "x",
        },
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("already has"), "{err}");
}

#[sqlx::test]
async fn unparseable_records_are_quarantined_without_failing_the_sync(pool: PgPool) {
    let bad = BadRecord {
        external_id: Some("\"55\"".into()),
        error: "anime without name".into(),
        payload: serde_json::json!({"id": "55"}),
    };
    ingest::ingest_bad(&pool, "shikimori", &bad).await.unwrap();
    ingest::ingest_bad(&pool, "shikimori", &bad).await.unwrap();
    ingest::ingest_bad(
        &pool,
        "anilist",
        &BadRecord {
            external_id: None,
            error: "x".into(),
            payload: serde_json::json!({"junk": 1}),
        },
    )
    .await
    .unwrap();
    assert_eq!(count(&pool, "select count(*) from catalog.quarantine where kind = 'parse_error' and provider = 'shikimori'").await, 1, "повтор не плодит записи");
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.quarantine where external_id like 'hash:%'"
        )
        .await,
        1
    );
    // запись без названия не создаёт тайтл, а идёт в карантин
    let nameless = rec("shikimori", "70", |r| r.names.clear());
    assert_eq!(
        ingest(&pool, &nameless).await,
        Outcome::Quarantined(QuarantineKind::ParseError)
    );
    assert_eq!(count(&pool, "select count(*) from catalog.titles").await, 0);
}

#[sqlx::test]
async fn two_workers_ingesting_the_same_new_title_make_exactly_one(pool: PgPool) {
    for _ in 0..5 {
        sqlx::query("truncate catalog.title_external_ids, catalog.source_records, catalog.quarantine, catalog.titles restart identity cascade").execute(&pool).await.unwrap();
        let (a, b, c) = (pool.clone(), pool.clone(), pool.clone());
        let ta = tokio::spawn(async move {
            ingest::ingest_title(&a, &cfg(&[]), &all, &solo_shikimori())
                .await
                .unwrap()
        });
        let tb = tokio::spawn(async move {
            ingest::ingest_title(&b, &cfg(&[]), &all, &solo_anilist())
                .await
                .unwrap()
        });
        let tc = tokio::spawn(async move {
            ingest::ingest_title(&c, &cfg(&[]), &all, &solo_shikimori())
                .await
                .unwrap()
        });
        let _ = (ta.await.unwrap(), tb.await.unwrap(), tc.await.unwrap());
        assert_eq!(
            count(&pool, "select count(*) from catalog.titles").await,
            1,
            "гонка не создаёт дубль"
        );
        assert_eq!(
            count(&pool, "select count(*) from catalog.title_external_ids").await,
            3
        );
    }
}

// ---------- приоритеты, пересборка без сети, purge ----------

#[sqlx::test]
async fn the_title_is_rebuilt_from_stored_records_without_any_network(pool: PgPool) {
    for r in [solo_shikimori(), solo_anilist(), solo_liberty()] {
        ingest(&pool, &r).await;
    }
    ingest::resolve_quarantine(&pool, &cfg(&[]), &all, 10)
        .await
        .unwrap();
    let t = count(&pool, "select id from catalog.titles").await;
    let desc = |pool: &PgPool| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, Option<String>>("select description from catalog.titles")
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(desc(&pool).await.as_deref(), Some("Описание Shikimori"));
    // приоритет сменили конфигурацией: итог пересобирается из хранимых записей, источники не опрашиваются
    let c = cfg(&[("CATALOG_PRIORITY_DESCRIPTION", "anilist,shikimori")]);
    ingest::remerge_title(&pool, &c, &all, t).await.unwrap();
    assert_eq!(desc(&pool).await.as_deref(), Some("English synopsis"));
    let src: serde_json::Value = sqlx::query_scalar("select field_sources from catalog.titles")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(src["description"]["p"], "anilist");
    // источник выключили: его данные перестают показываться, а голос 18+ остаётся
    let no_anilist = |p: &str| p != "anilist";
    ingest::remerge_title(&pool, &c, &no_anilist, t)
        .await
        .unwrap();
    assert_eq!(desc(&pool).await.as_deref(), Some("Описание Shikimori"));
}

#[sqlx::test]
async fn purge_removes_what_a_provider_gave_and_keeps_titles_and_ids(pool: PgPool) {
    ingest(&pool, &solo_shikimori()).await;
    ingest(&pool, &solo_anilist()).await;
    let t = count(&pool, "select id from catalog.titles").await;
    let n = ingest::purge_provider(&pool, &cfg(&[]), &all, "anilist")
        .await
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.source_records where provider = 'anilist'"
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.title_external_ids where provider = 'anilist'"
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &pool,
            &format!("select count(*) from catalog.titles where id = {t}")
        )
        .await,
        1,
        "тайтл и его id остаются: на него ссылается дневник"
    );
    assert_eq!(
        count(
            &pool,
            "select count(*) from catalog.title_names where provider = 'anilist'"
        )
        .await,
        0
    );
    let (score, desc): (Option<f64>, Option<String>) =
        sqlx::query_as("select score::float8, description from catalog.titles")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (score, desc.as_deref()),
        (Some(8.1), Some("Описание Shikimori")),
        "данные другого источника целы"
    );
    // purge единственного источника значений очищает поля, пришедшие от него
    ingest::purge_provider(&pool, &cfg(&[]), &all, "shikimori")
        .await
        .unwrap();
    let (score, desc, name_ru): (Option<f64>, Option<String>, Option<String>) =
        sqlx::query_as("select score::float8, description, name_ru from catalog.titles")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((score, desc, name_ru), (None, None, None));
}

// ---------- 18+ ----------

#[sqlx::test]
async fn adult_content_never_leaks_for_any_combination_of_sources(pool: PgPool) {
    let votes: [(&str, Option<bool>); 3] =
        [("none", None), ("no", Some(false)), ("yes", Some(true))];
    let mut n = 0;
    for (la, a) in votes {
        for (lb, b) in votes {
            for (lc, c) in votes {
                n += 1;
                let mal_id = format!("{}", 9000 + n);
                let name = format!("Combo {la}-{lb}-{lc}");
                let mk = |provider: &str, ext: String, vote: Option<bool>| {
                    rec(provider, &ext, |r| {
                        r.names = vec![name_orig(&name)];
                        r.cross_ids = if provider == "shikimori" || provider == "anilist" {
                            mal(&mal_id)
                        } else {
                            vec![CrossId {
                                provider: "shikimori".into(),
                                id: mal_id.clone(),
                            }]
                        };
                        r.adult = vote;
                    })
                };
                let recs = [
                    mk("shikimori", mal_id.clone(), a),
                    mk("anilist", format!("a{n}"), b),
                    mk("anilibria", format!("{n}"), c),
                ];
                // порядок: сначала источник, который может создать тайтл, затем остальные
                for r in &recs {
                    ingest(&pool, r).await;
                }
                ingest::resolve_quarantine(&pool, &cfg(&[]), &all, 50)
                    .await
                    .unwrap();
                let (id, adult): (i64, bool) =
                    sqlx::query_as("select id, is_adult from catalog.titles where name_orig = $1")
                        .bind(&name)
                        .fetch_one(&pool)
                        .await
                        .unwrap();
                // голос AniLiberty не считается (R18_PLUS ставят и этти, и насилию): скрывает только флаг других источников
                let expect = [a, b].contains(&Some(true));
                let _ = c;
                assert_eq!(adult, expect, "{name}");
                // и поиск, и карточка, и проверка видимости (дневник, импорт) видят одно и то же
                let mut tx = pool.begin().await.unwrap();
                catalog::apply_search_settings(&mut tx, name.chars().count())
                    .await
                    .unwrap();
                let found: Vec<catalog::SearchItem> = sqlx::query_as(catalog::SEARCH_SQL)
                    .bind(normalize(&name))
                    .bind(1i64)
                    .bind(20i64)
                    .bind(0_i64)
                    .bind("anime")
                    .fetch_all(&mut *tx)
                    .await
                    .unwrap();
                tx.rollback().await.unwrap();
                assert_eq!(found.iter().any(|i| i.id == id), !expect, "поиск: {name}");
                assert_eq!(
                    catalog::card(&pool, &cfg(&[]), 1, id).await.is_ok(),
                    !expect,
                    "карточка: {name}"
                );
                assert_eq!(
                    visibility::require_visible(&mut pool.acquire().await.unwrap(), id)
                        .await
                        .is_ok(),
                    !expect,
                    "дневник и импорт: {name}"
                );
            }
        }
    }
}

/// Поиск идёт по названиям из всех источников сразу: русские, английские, ромадзи и японские, синонимы; тайтл в выдаче один.
#[sqlx::test]
async fn search_finds_one_title_by_names_from_every_source_and_language(pool: PgPool) {
    ingest(&pool, &solo_shikimori()).await;
    ingest(&pool, &solo_anilist()).await;
    ingest(&pool, &solo_liberty()).await;
    let mal_record = rec("mal", "52299", |r| {
        r.names = vec![
            name("Ore dake Level Up na Ken", NameKind::Orig, None),
            name("俺だけレベルアップな件", NameKind::Synonym, Some("ja")),
            name("Na Honjaman Level Up", NameKind::Synonym, None),
        ];
        r.adult = Some(false);
    });
    ingest(&pool, &mal_record).await;
    // другой тайтл с похожими словами, чтобы поиск различал, а не отдавал всё подряд
    ingest(
        &pool,
        &rec("shikimori", "777", |r| {
            r.names = vec![
                name(
                    "Повышение уровня в другой жизни",
                    NameKind::Main,
                    Some("ru"),
                ),
                name("Another Life Level", NameKind::Orig, None),
            ];
            r.cross_ids = mal("777");
        }),
    )
    .await;
    assert_eq!(
        count(&pool, "select count(*) from catalog.titles").await,
        2,
        "четыре источника — один тайтл"
    );
    let target: i64 = sqlx::query_scalar("select title_id from catalog.title_external_ids where provider = 'mal' and external_id = '52299'")
        .fetch_one(&pool)
        .await
        .unwrap();

    async fn found(pool: &PgPool, q: &str) -> Vec<i64> {
        let mut tx = pool.begin().await.unwrap();
        catalog::apply_search_settings(&mut tx, q.chars().count())
            .await
            .unwrap();
        let items: Vec<catalog::SearchItem> = sqlx::query_as(catalog::SEARCH_SQL)
            .bind(normalize(q))
            .bind(1i64)
            .bind(20i64)
            .bind(0_i64)
            .bind("anime")
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        items.iter().map(|i| i.id).collect()
    }
    for q in [
        "Поднятие уровня в одиночку", // русское основное название (Shikimori, AniLiberty)
        "ПОДНЯТИЕ УРОВНЯ",            // регистр и неполный запрос
        "Подьём уровня в одиночку",   // опечатка
        "Solo Leveling",              // английское (AniList)
        "Solo Levelling",             // опечатка в английском
        "ore dake level up",          // ромадзи
        "Na Honjaman Level Up",       // синоним MAL
        "俺だけレベルアップな件",     // японское написание (MAL)
    ] {
        let ids = found(&pool, q).await;
        assert!(ids.contains(&target), "«{q}» не нашёл тайтл: {ids:?}");
        assert_eq!(
            ids.iter().filter(|i| **i == target).count(),
            1,
            "«{q}»: тайтл в выдаче один раз"
        );
    }
    // русское название соседнего тайтла не находит целевой
    let other = found(&pool, "Повышение уровня в другой жизни").await;
    assert!(
        other.first().is_some_and(|i| *i != target),
        "первым идёт соседний тайтл: {other:?}"
    );
}

fn name_orig(n: &str) -> NameEntry {
    name(n, NameKind::Orig, None)
}

// ---------- расписание ----------

fn ev(provider: &str, ext: &str, kind: ScheduleKind, episode: f64, secs: i64) -> ScheduleEvent {
    ScheduleEvent {
        provider: provider.into(),
        external_id: ext.into(),
        kind,
        episode,
        at: DateTime::<Utc>::from_timestamp(1_800_000_000 + secs, 0).unwrap(),
        precision: TimePrecision::Exact,
    }
}

#[sqlx::test]
async fn schedule_kinds_never_mix_and_ingestion_is_idempotent(pool: PgPool) {
    ingest(&pool, &solo_shikimori()).await;
    ingest(&pool, &solo_liberty()).await;
    ingest::resolve_quarantine(&pool, &cfg(&[]), &all, 10)
        .await
        .unwrap();
    let events = [
        ev("shikimori", "52299", ScheduleKind::AirJp, 5.0, 0),
        ev("anilibria", "9600", ScheduleKind::DubRu, 5.0, 3 * 3600),
        ev("anilibria", "9600", ScheduleKind::DubRu, 6.0, 7 * 86400),
        ev("anilist", "000", ScheduleKind::AirJp, 1.0, 0),
    ];
    assert_eq!(
        ingest::ingest_events(&pool, &events).await.unwrap(),
        3,
        "событие неизвестного тайтла отброшено"
    );
    let rows: Vec<(String, String, f64)> = sqlx::query_as("select kind, provider, episode::float8 from catalog.schedule_events order by kind, episode").fetch_all(&pool).await.unwrap();
    assert_eq!(
        rows,
        [
            ("air_jp", "shikimori", 5.0),
            ("dub_ru", "anilibria", 5.0),
            ("dub_ru", "anilibria", 6.0)
        ]
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c))
    );
    // серия 5 вышла в Японии и с русской озвучкой в разное время: это две разные строки
    let times: Vec<DateTime<Utc>> = sqlx::query_scalar(
        "select at from catalog.schedule_events where episode = 5 order by kind",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!((times[1] - times[0]).num_hours(), 3);
    // повтор идемпотентен, изменение времени обновляет строку, а не дублирует её
    assert_eq!(ingest::ingest_events(&pool, &events).await.unwrap(), 0);
    let moved = [ev("anilibria", "9600", ScheduleKind::DubRu, 6.0, 8 * 86400)];
    assert_eq!(ingest::ingest_events(&pool, &moved).await.unwrap(), 1);
    assert_eq!(
        count(&pool, "select count(*) from catalog.schedule_events").await,
        3
    );
    // скрытый тайтл расписания не получает
    sqlx::query("update catalog.titles set is_hidden = true")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        ingest::ingest_events(
            &pool,
            &[ev("anilibria", "9600", ScheduleKind::DubRu, 7.0, 0)]
        )
        .await
        .unwrap(),
        0
    );
}

#[sqlx::test]
async fn a_record_with_the_next_japanese_episode_creates_an_air_jp_event(pool: PgPool) {
    let at = DateTime::<Utc>::from_timestamp(1_800_100_000, 0).unwrap();
    let r = rec("anilist", "5", |r| {
        r.release_status = Some(ReleaseStatus::Ongoing);
        r.next_episode_at = Some(at);
        r.next_episode = Some(7);
        r.cross_ids = mal("5");
    });
    ingest(&pool, &r).await;
    let row: (String, String, f64, DateTime<Utc>) =
        sqlx::query_as("select kind, provider, episode::float8, at from catalog.schedule_events")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(row, ("air_jp".to_string(), "anilist".to_string(), 7.0, at));
    // взрослый тайтл расписания не получает
    let adult = rec("anilist", "6", |r| {
        r.release_status = Some(ReleaseStatus::Ongoing);
        r.next_episode_at = Some(at);
        r.adult = Some(true);
    });
    ingest(&pool, &adult).await;
    assert_eq!(
        count(&pool, "select count(*) from catalog.schedule_events").await,
        1
    );
}

// ---------- потоковые ссылки и торренты ----------

#[sqlx::test]
async fn stream_links_and_torrents_are_stored_nowhere(pool: PgPool) {
    // настоящие ответы AniLiberty (с вычищенными полями) плюс «грязный» ответ, в котором потоки и торренты всё же пришли
    let dirty = serde_json::json!([{
        "id": 4242, "name": {"main": "Грязный", "english": "Dirty"}, "is_ongoing": false, "type": {"value": "TV"},
        "shikimori": {"id": 4242}, "mal": {"id": 4242}, "age_rating": {"value": "R16_PLUS", "is_adult": false},
        "external_player": "https://player.example/x", "episodes": [{"hls_1080": "https://cdn.example/a.m3u8", "ordinal": 1}],
        "torrents": [{"magnet": "magnet:?xt=urn:btih:abc", "url": "/torrent/1"}]
    }]);
    let fixtures = [
        include_str!("../fixtures/providers/anilibria_search.json").to_string(),
        include_str!("../fixtures/providers/anilibria_latest.json").to_string(),
        dirty.to_string(),
    ];
    ingest(&pool, &solo_shikimori()).await;
    ingest(
        &pool,
        &rec("shikimori", "4242", |r| r.cross_ids = mal("4242")),
    )
    .await;
    for f in fixtures {
        let page = anilibria::parse_release_list(
            &serde_json::from_str(&f).unwrap(),
            "https://anilibria.top",
        )
        .unwrap();
        for r in &page.items {
            ingest(&pool, r).await;
        }
        for b in &page.bad {
            ingest::ingest_bad(&pool, "anilibria", b).await.unwrap();
        }
    }
    ingest::resolve_quarantine(&pool, &cfg(&[]), &all, 100)
        .await
        .unwrap();
    // всё, что лежит в базе (записи, карантин, происхождение, названия, события), не содержит потоков и торрентов
    let dump: String = sqlx::query_scalar(
        "select coalesce(string_agg(x, ' '), '') from (
             select payload::text as x from catalog.source_records
             union all select coalesce(payload::text, '') || candidates::text || coalesce(detail, '') from catalog.quarantine
             union all select field_sources::text || coalesce(description, '') || coalesce(poster_url, '') from catalog.titles
             union all select name from catalog.title_names
             union all select coalesce(url, '') from catalog.title_external_ids
         ) q",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    for forbidden in [
        "hls",
        "m3u8",
        "magnet",
        "torrent",
        "external_player",
        "player.example",
        "rutube",
        "youtube",
    ] {
        assert!(
            !dump.to_lowercase().contains(forbidden),
            "в базе нашлось {forbidden:?}"
        );
    }
    assert!(
        count(
            &pool,
            "select count(*) from catalog.source_records where provider = 'anilibria'"
        )
        .await
            >= 1
    );
}

/// R18_PLUS у AniLiberty — не голос «18+» (решение владельца: скрывается только хентай): тайтл с такой записью виден, а уже сохранённая пометка
/// 18+ после смены правила снимается пересборкой; хентай по флагу другого источника остаётся скрытым.
#[sqlx::test]
async fn the_anilibria_18_plus_rating_does_not_hide_a_title_and_old_marks_heal_on_rebuild(
    pool: PgPool,
) {
    let key = "52299";
    let shiki = rec("shikimori", key, |r| {
        r.names = vec![name_orig("Mato")];
        r.adult = Some(false);
        r.cross_ids = mal(key);
    });
    ingest(&pool, &shiki).await;
    let liberty = rec("anilibria", "9606", |r| {
        r.names = vec![name_orig("Mato")];
        r.adult = Some(true); // R18_PLUS у источника
        r.cross_ids = vec![CrossId {
            provider: "shikimori".into(),
            id: key.into(),
        }];
    });
    ingest(&pool, &liberty).await;
    let (id, adult): (i64, bool) =
        sqlx::query_as("select id, is_adult from catalog.titles where name_orig = 'Mato'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!adult, "голос AniLiberty не скрывает тайтл");
    assert!(
        visibility::require_visible(&mut pool.acquire().await.unwrap(), id)
            .await
            .is_ok()
    );
    // старая пометка из времён прежнего правила снимается пересборкой из сохранённых записей
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    ingest::remerge_title(&pool, &cfg(&[]), &all, id)
        .await
        .unwrap();
    let healed: bool = sqlx::query_scalar("select is_adult from catalog.titles where id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!healed);
    // настоящий хентай (флаг Shikimori) рядом с той же записью AniLiberty остаётся скрытым
    let hentai = rec("shikimori", "7777", |r| {
        r.names = vec![name_orig("Explicit")];
        r.adult = Some(true);
        r.cross_ids = mal("7777");
    });
    ingest(&pool, &hentai).await;
    ingest(
        &pool,
        &rec("anilibria", "9999", |r| {
            r.names = vec![name_orig("Explicit")];
            r.adult = Some(true);
            r.cross_ids = vec![CrossId {
                provider: "shikimori".into(),
                id: "7777".into(),
            }];
        }),
    )
    .await;
    let hidden: bool =
        sqlx::query_scalar("select is_adult from catalog.titles where name_orig = 'Explicit'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(hidden);
}

/// Тайтл, скрытый только из-за отметки `isCensored`, после миграции 0091 перепроверяется и возвращается; настоящий 18+ остаётся скрытым.
#[sqlx::test]
async fn a_title_hidden_by_a_censored_mark_alone_comes_back(pool: PgPool) {
    use crate::common::{
        TestApp,
        shiki::{Fixture, MockShiki},
    };
    use anime_api::jobs::catalog::{CatalogConfig, sync_pending_details};
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let note = Fixture::new(1535, "Death Note", "Тетрадь смерти", "released")
        .rating("none")
        .marked();
    let real = Fixture::new(1536, "Adult", "Взрослое", "released").rating("rx");
    mock.add(note.clone()).add(real.clone());
    let (note, real) = (app.seed(&note).await, app.seed(&real).await);
    // как было до исправления: источник проголосовал «18+» одной отметкой
    sqlx::query("update catalog.source_records set payload = jsonb_set(payload, '{adult}', 'true') where title_id = $1")
        .bind(note)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("update catalog.titles set is_adult = true where id = $1")
        .bind(note)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0091_adult_by_genres.sql"))
        .execute(&pool)
        .await
        .unwrap();
    sync_pending_details(&pool, &app.providers, &CatalogConfig::default())
        .await
        .unwrap();
    let visible: Vec<i64> = sqlx::query_scalar(
        "select id from catalog.titles where not is_adult and synced_at is not null",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(visible, [note], "взрослый {real} остался скрытым");
}

/// Аниме с жанром «Эротика» после миграции 0092 открывается до рейтинга R+ и показывает свой жанр; рейтинг Rx, яой и анонс без рейтинга скрыты.
#[sqlx::test]
async fn erotica_opens_up_to_r_plus_and_the_rest_stays_hidden(pool: PgPool) {
    use crate::common::{
        TOK_DIARY, TestApp,
        shiki::{Fixture, MockShiki},
    };
    use anime_api::jobs::catalog::{CatalogConfig, sync_pending_details};
    let mock = MockShiki::start().await;
    let app = TestApp::with_shiki(pool.clone(), &mock).await;
    let show = |id: i64, rating: &str| {
        Fixture::new(id, &format!("E{id}"), &format!("Э{id}"), "released")
            .rating(rating)
            .genre(539, "Erotica", "Эротика")
    };
    let mut ids = vec![];
    for f in [
        show(1, "r_plus"),
        show(2, "rx"),
        show(3, "none"),
        show(4, "r_plus").genre(33, "Yaoi", "Яой"),
    ] {
        mock.add(f.clone());
        ids.push(app.seed(&f).await);
    }
    // как было до решения: эротика скрыта вместе с хентаем
    for sql in [
        "update catalog.source_records set payload = jsonb_set(payload, '{adult}', 'true')",
        "update catalog.titles set is_adult = true",
        "update catalog.genres set is_adult = true where code = 'erotica'",
        include_str!("../../migrations/0092_erotica_up_to_r_plus.sql"),
    ] {
        sqlx::raw_sql(sql).execute(&pool).await.unwrap();
    }
    sync_pending_details(&pool, &app.providers, &CatalogConfig::default())
        .await
        .unwrap();
    let visible: Vec<i64> = sqlx::query_scalar(
        "select id from catalog.titles where not is_adult and synced_at is not null",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(visible, ids[..1]);
    let path = format!("/v1/catalog/titles/{}", ids[0]);
    let card = app.get(&path, TOK_DIARY, 9702).await.body;
    let genres = card["title"]["genres"].as_array().unwrap();
    assert!(genres.iter().any(|g| g == "Эротика"), "{card}");
}
