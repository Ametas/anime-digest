//! Блоки главной сайта: «Популярное сегодня» и «Случайное».
use anime_api::services::{catalog::discover, diary::Status, providers::ProvidersConfig};
use sqlx::PgPool;

/// Видимый тайтл каталога: сериал с постером и оценкой 8.
async fn title(db: &PgPool, key: i64, status: &str, members: i32) -> i64 {
    sqlx::query_scalar(
        "insert into catalog.titles(name_orig,shikimori_id,release_status,members,media_type,kind,score,poster_url,aired_on,synced_at)
         values('T'||$1,$1,$2,$3,'anime','tv',8,'https://example.org/p.jpg',date '2000-01-01'+$1::int,now()) returning id",
    )
    .bind(key)
    .bind(status)
    .bind(members)
    .fetch_one(db)
    .await
    .unwrap()
}
async fn user(db: &PgPool) -> i64 {
    sqlx::query_scalar("insert into hub.users(display_name) values('Зритель') returning id")
        .fetch_one(db)
        .await
        .unwrap()
}
async fn entry(db: &PgPool, user: i64, title: i64) {
    sqlx::query("insert into diary.entries(user_id,title_id,status) values($1,$2,'watching')")
        .bind(user)
        .bind(title)
        .execute(db)
        .await
        .unwrap();
}
/// Отметка серии `hours` часов назад.
async fn watched(db: &PgPool, user: i64, title: i64, from: i32, to: i32, hours: i32) {
    sqlx::query(
        "insert into diary.events(user_id,title_id,kind,payload,created_at)
         values($1,$2,'progress',jsonb_build_object('from',$3::int,'to',$4::int),now()-make_interval(hours=>$5))",
    )
    .bind(user)
    .bind(title)
    .bind(from)
    .bind(to)
    .bind(hours)
    .execute(db)
    .await
    .unwrap();
}

#[sqlx::test]
async fn popular_today_counts_our_viewers_only_when_there_are_enough(db: PgPool) {
    let cfg = ProvidersConfig::defaults();
    let big = title(&db, 1, "ongoing", 900).await;
    let small = title(&db, 2, "ongoing", 100).await;
    let old = title(&db, 3, "released", 5000).await;
    let adult = title(&db, 4, "ongoing", 9000).await;
    sqlx::query("update catalog.titles set is_adult=true where id=$1")
        .bind(adult)
        .execute(&db)
        .await
        .unwrap();
    let mut users = vec![];
    for _ in 0..3 {
        users.push(user(&db).await);
    }
    let me = users[0];
    entry(&db, me, small).await;
    let ids = |p: &discover::PopularToday| {
        p.items
            .iter()
            .map(|i| (i.title.id, i.watchers))
            .collect::<Vec<_>>()
    };
    // двое зрителей, один и тот же человек дважды, отмена отметки и вчерашнее не считаются
    for (who, title, from, to, hours) in [
        (0, old, 0, 1, 1),
        (0, old, 1, 2, 1),
        (1, old, 0, 1, 2),
        (2, old, 3, 2, 1),
        (2, old, 0, 1, 30),
    ] {
        watched(&db, users[who], title, from, to, hours).await;
    }
    let now = discover::popular(&db, &cfg, me).await.unwrap();
    assert_eq!(ids(&now), [(big, None), (small, None)]);
    assert_eq!(now.items[1].status, Some(Status::Watching));
    assert!(now.items[0].status.is_none());
    // третий зритель: тайтл поднимается наверх, даже если давно вышел
    watched(&db, users[2], old, 0, 1, 3).await;
    let now = discover::popular(&db, &cfg, me).await.unwrap();
    assert_eq!(ids(&now), [(old, Some(3)), (big, None), (small, None)]);
}

#[sqlx::test]
async fn random_titles_are_a_good_start_and_new_to_the_person(db: PgPool) {
    let cfg = ProvidersConfig::defaults();
    let me = user(&db).await;
    let mut all = vec![];
    for key in 1..=8 {
        all.push(title(&db, key, "released", 10).await);
    }
    let [
        good,
        sequel,
        mine,
        hidden,
        hidden_sequel,
        weak,
        adult,
        ongoing,
    ] = all[..]
    else {
        unreachable!()
    };
    for (first, second) in [(good, sequel), (hidden, hidden_sequel)] {
        let franchise: i64 =
            sqlx::query_scalar("insert into catalog.franchises default values returning id")
                .fetch_one(&db)
                .await
                .unwrap();
        for id in [first, second] {
            sqlx::query(
                "insert into catalog.franchise_titles(franchise_id,title_id) values($1,$2)",
            )
            .bind(franchise)
            .bind(id)
            .execute(&db)
            .await
            .unwrap();
        }
    }
    entry(&db, me, mine).await;
    // скрыли продолжение — не предлагаем и первую часть
    sqlx::query("insert into diary.recommendation_dismissals(user_id,title_id) values($1,$2)")
        .bind(me)
        .bind(hidden_sequel)
        .execute(&db)
        .await
        .unwrap();
    for (id, set) in [
        (weak, "score=5"),
        (adult, "is_adult=true"),
        (ongoing, "release_status='ongoing'"),
    ] {
        let sql = format!("update catalog.titles set {set} where id={id}");
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&db)
            .await
            .unwrap();
    }
    let ids = |r: discover::RandomTitles| r.items.iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids(discover::random(&db, &cfg, me).await.unwrap()), [good]);
    // у другого человека свой дневник: ему подходят и остальные начала историй
    let other = user(&db).await;
    let mut found = ids(discover::random(&db, &cfg, other).await.unwrap());
    found.sort();
    assert_eq!(found, [good, mine, hidden]);
}
