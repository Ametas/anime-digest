//! Канал манги (`docs/manga/channel.md`): свои рубрики и адрес, общая очередь и модерация.
use super::editorial::{CHANNEL, client, req};
use anime_publisher::services::{channel_memory, editorial::*};
use chrono::{Duration, NaiveDate, TimeZone, Utc};
use sqlx::PgPool;

pub const MANGA: i64 = -777;
pub const BOTH: Channels = Channels {
    anime: Some(CHANNEL),
    manga: Some(MANGA),
};

fn today() -> NaiveDate {
    (Utc::now() + Duration::hours(3)).date_naive()
}

pub async fn poll(db: &PgPool, channel: i64) -> Option<EditorialTask> {
    let ask = EditorialRequest {
        channel,
        ..req("poll", 0, 0, 0)
    };
    exchange(db, ask).await.unwrap().task
}

/// Закончившаяся манга с жанром «драма»; известность растёт с номером.
pub async fn shelf(db: &PgPool, keys: std::ops::Range<i64>, members: i32) -> Vec<i64> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "insert into catalog.titles(name_orig,media_type,release_status,chapters_total,volumes_total,synced_at,kind,score,members,
            poster_url,description,aired_on,shikimori_id)
         select 'Manga '||i,'manga','released',40,5,now(),'manga',8.1,$3+i,'https://example.org/p.jpg',repeat('Описание. ',10),
            date '2010-01-01',i
         from generate_series($1::bigint,$2::bigint) i returning id",
    )
    .bind(keys.start)
    .bind(keys.end - 1)
    .bind(members)
    .fetch_all(db)
    .await
    .unwrap();
    sqlx::query(
        "with g as (insert into catalog.genres(name_ru,name_en,code) values('Драма','Drama','drama')
             on conflict (code) where code is not null do update set code=excluded.code returning id)
         insert into catalog.title_genres(title_id,genre_id) select unnest($1::bigint[]),g.id from g",
    )
    .bind(&ids)
    .execute(db)
    .await
    .unwrap();
    ids
}

async fn chapter(db: &PgPool, title: i64, number: f64, days_ago: i64) {
    let noon = (today() - Duration::days(days_ago))
        .and_hms_opt(9, 0, 0)
        .unwrap();
    sqlx::query("insert into catalog.schedule_events(title_id,provider,kind,episode,at) values($1,'mangaupdates','chapter_en',$2,$3)")
        .bind(title)
        .bind(number)
        .bind(Utc.from_utc_datetime(&noon))
        .execute(db)
        .await
        .unwrap();
}

async fn order(db: &PgPool, rubric: EditorialRubric, test: bool) -> Result<(), String> {
    let body = EditorialGenerate {
        test,
        day: None,
        now: false,
    };
    generate(db, rubric, "admin", body, Some(MANGA))
        .await
        .map_err(|e| e.code().to_owned())
}

async fn prepare(db: &PgPool) {
    let site = Some("https://site.example");
    assert!(
        prepare_one(db, &client(), crate::common::COVER, site, None)
            .await
            .unwrap()
    );
}

#[sqlx::test]
async fn yesterdays_chapters_go_to_the_manga_channel_only(db: PgPool) {
    let ids = shelf(&db, 100..104, 10).await;
    for number in [60.0, 61.0, 62.5] {
        chapter(&db, ids[0], number, 1).await;
    }
    chapter(&db, ids[1], 7.0, 1).await;
    chapter(&db, ids[2], 8.0, 0).await; // сегодняшняя войдёт в завтрашний выпуск
    assert_eq!(
        order(&db, EditorialRubric::MangaChapters, false).await,
        Err("conflict".into()),
        "двух тайтлов мало"
    );
    chapter(&db, ids[3], 9.0, 1).await;
    order(&db, EditorialRubric::MangaChapters, false)
        .await
        .unwrap();
    prepare(&db).await;
    assert!(
        poll(&db, CHANNEL).await.is_none(),
        "каналу аниме его не отдают"
    );
    let t = poll(&db, MANGA).await.unwrap();
    assert_eq!(t.topic, "Манга · Новые главы");
    assert!(
        t.markdown
            .contains("Manga 100</a></td><td align=\"right\">60–62.5</td>"),
        "{}",
        t.markdown
    );
    assert!(
        t.markdown.contains(&format!(
            "https://site.example/manga/{}-manga-101?from=channel-manga-chapters",
            ids[1]
        )),
        "{}",
        t.markdown
    );
    assert!(!t.markdown.contains("Manga 102") && !t.markdown.contains("MangaUpdates"));

    // решение по выпуску принимается только от имени его канала
    let act = |action: &str, channel| EditorialRequest {
        channel,
        ..req(action, t.id, 1, 7)
    };
    assert!(
        exchange(&db, act("reviewing", MANGA))
            .await
            .unwrap()
            .accepted
    );
    assert!(
        !exchange(&db, act("publish", CHANNEL))
            .await
            .unwrap()
            .accepted
    );
    assert!(exchange(&db, act("publish", MANGA)).await.unwrap().accepted);
    let t = poll(&db, MANGA).await.unwrap();
    assert_eq!(t.state, EditorialState::Publishing);
    let sent = EditorialRequest {
        message_id: 45,
        ..act("publishing", MANGA)
    };
    assert!(exchange(&db, sent).await.unwrap().accepted);
    let at: i64 = sqlx::query_scalar("select channel from hub.channel_posts where message_id=45")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(at, MANGA);
}

#[sqlx::test]
async fn a_test_without_a_date_shows_the_last_full_day(db: PgPool) {
    let ids = shelf(&db, 100..103, 10).await;
    for id in &ids {
        chapter(&db, *id, 5.0, 4).await;
    }
    chapter(&db, ids[0], 6.0, 1).await;
    order(&db, EditorialRubric::MangaChapters, true)
        .await
        .unwrap();
    prepare(&db).await;
    let t = poll(&db, CHANNEL).await.unwrap();
    assert_eq!(t.state, EditorialState::Testing);
    assert_eq!(
        t.markdown.matches("align=\"right\">5</td>").count(),
        3,
        "{}",
        t.markdown
    );
}

#[sqlx::test]
async fn manga_picks_take_manga_and_anime_picks_do_not(db: PgPool) {
    let ids = shelf(&db, 100..108, 9000).await;
    sqlx::query("update catalog.titles set chapters_total=300 where id=$1")
        .bind(ids[7])
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        order(&db, EditorialRubric::Weekend, true).await,
        Err("conflict".into())
    );
    order(&db, EditorialRubric::MangaWeekend, false)
        .await
        .unwrap();
    prepare(&db).await;
    let t = poll(&db, MANGA).await.unwrap();
    assert!(
        t.markdown
            .contains("**Что почитать на выходных: повод достать платок**"),
        "{}",
        t.markdown
    );
    assert_eq!(t.markdown.matches("40 глав").count(), 4);
    assert!(
        !t.markdown.contains("Manga 107"),
        "триста глав за выходные не прочесть"
    );
    assert_eq!(t.actions, ["rewrite", "reselect"]);
}

/// Сезон аниме `name`, снятый по манге; `ends` — заметка источника об окончании.
async fn season(db: &PgPool, manga: i64, key: i64, name: &str, ends: &str) {
    let anime: i64 = sqlx::query_scalar(
        "insert into catalog.titles(name_orig,name_ru,release_status,episodes_total,duration_min,shikimori_id,synced_at,kind,members,aired_on,origin)
         values('Story '||chr($2::int-435),$1,'released',12,24,$2,now(),'tv',1000+$2,current_date-100,'manga') returning id",
    )
    .bind(name)
    .bind(key)
    .fetch_one(db)
    .await
    .unwrap();
    sqlx::query("insert into catalog.title_external_ids(title_id,provider,media_type,external_id) values($1,'shikimori','manga',$2)
         on conflict (title_id,provider) do update set external_id=excluded.external_id")
        .bind(manga)
        .bind(format!("m{key}"))
        .execute(db)
        .await
        .unwrap();
    sqlx::query("insert into catalog.anime_sources(title_id,source_external_id) values($1,$2)")
        .bind(anime)
        .bind(format!("m{key}"))
        .execute(db)
        .await
        .unwrap();
    sqlx::query("insert into catalog.anime_coverage(title_id,starts,ends,latest_chapter) values($1,'Vol 1, Chap 1 (S1)',$2,40)")
        .bind(manga)
        .bind(ends)
        .execute(db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn after_the_final_episode_the_post_names_the_next_chapter(db: PgPool) {
    let ids = shelf(&db, 100..103, 10).await;
    season(&db, ids[0], 500, "Первый сезон", "Vol 2, Chap 15 (S1)").await;
    season(&db, ids[1], 501, "Рассказал всё", "Vol 5, Chap 40 (S1)").await;
    assert_eq!(
        order(&db, EditorialRubric::MangaAfter, false).await,
        Err("conflict".into()),
        "продолжение есть только у одного"
    );
    season(&db, ids[2], 502, "Третий сезон", "Vol 3, Chap 21 (S1)").await;
    order(&db, EditorialRubric::MangaAfter, false)
        .await
        .unwrap();
    prepare(&db).await;
    let t = poll(&db, MANGA).await.unwrap();
    assert!(
        t.markdown
            .contains("Аниме «Первый сезон» дошло до главы 15, читать с главы 16"),
        "{}",
        t.markdown
    );
    assert!(t.markdown.contains("читать с главы 22") && !t.markdown.contains("Рассказал всё"));
    let reserved: i64 =
        sqlx::query_scalar("select count(*) from hub.editorial_items where rubric='manga_after'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(reserved, 2, "повторно их не посоветуют");
}

#[sqlx::test]
async fn each_channel_has_its_own_week_memory_and_notes(db: PgPool) {
    let week = |kind| {
        let db = db.clone();
        async move { schedule(&db, &client(), kind, BOTH.of(kind)).await.unwrap() }
    };
    let mut manga = week(EditorialChannel::Manga).await;
    assert!(manga.plan.digest.is_none());
    assert_eq!(manga.plan.rubrics.len(), 9);
    assert!(
        manga
            .plan
            .rubrics
            .iter()
            .all(|r| r.rubric.channel() == EditorialChannel::Manga)
    );
    let anime = week(EditorialChannel::Anime).await;
    assert!(
        anime.plan.digest.is_some()
            && anime
                .plan
                .rubrics
                .iter()
                .all(|r| r.rubric.channel() == EditorialChannel::Anime)
    );

    // включение недели манги не трогает дайджест
    sqlx::query("update hub.digest_settings set enabled=true,publish_minute=555")
        .execute(&db)
        .await
        .unwrap();
    for r in &mut manga.plan.rubrics {
        r.mode = EditorialMode::Moderated;
    }
    save_schedule(&db, &client(), "admin", manga.plan)
        .await
        .unwrap();
    let kept: (bool, i16) =
        sqlx::query_as("select enabled,publish_minute from hub.digest_settings")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(kept, (true, 555));

    // автосбор: без адреса канала рубрики манги молчат
    let ids = shelf(&db, 100..103, 10).await;
    for id in &ids {
        chapter(&db, *id, 5.0, 1).await;
    }
    let nine = Utc.from_utc_datetime(&today().and_hms_opt(6, 0, 0).unwrap());
    let made = || {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, i64>(
                "select count(*) from hub.editorial_posts where channel=$1",
            )
            .bind(MANGA)
            .fetch_one(&db)
            .await
            .unwrap()
        }
    };
    refresh(
        &db,
        Channels {
            manga: None,
            ..BOTH
        },
        nine,
    )
    .await
    .unwrap();
    assert_eq!(made().await, 0);
    sqlx::query("update hub.editorial_rubrics set checked_at=null")
        .execute(&db)
        .await
        .unwrap();
    refresh(&db, BOTH, nine).await.unwrap();
    assert_eq!(made().await, 1);

    // свой пост уходит в выбранный канал
    let note = EditorialNote {
        channel: EditorialChannel::Manga,
        section: NoteSection::News,
        headline: "Заголовок".into(),
        text: "Текст заметки о новом томе.".into(),
        source: None,
        title_id: Some(ids[0]),
        voice: false,
        author: None,
        test: false,
    };
    submit(&db, "admin", note.clone(), BOTH).await.unwrap();
    submit(&db, "admin", note.clone(), BOTH).await.unwrap();
    assert_eq!(made().await, 3, "своих постов в день сколько угодно");
    let wrong = EditorialNote {
        channel: EditorialChannel::Anime,
        ..note
    };
    assert!(
        submit(&db, "admin", wrong, BOTH).await.is_err(),
        "манга в канал аниме не прикрепляется"
    );

    // коллеге отвечают в том же канале
    sqlx::query("update hub.editorial_versions set state='published',message_id=id,started_at=now(),caption='Пост'").execute(&db).await.unwrap();
    let recall = |kind| channel_memory::overview(&db, kind);
    assert_eq!(
        recall(EditorialChannel::Manga).await.unwrap().posts.len(),
        3
    );
    assert!(
        recall(EditorialChannel::Anime)
            .await
            .unwrap()
            .posts
            .is_empty()
    );
}
