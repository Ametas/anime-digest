//! Реестр постов канала: публикации, сверка с ботом, удаление и лента сайта.
use super::{
    channel_memory::{PLAIN, morning, published, think},
    editorial::CHANNEL,
};
use anime_api::services::{
    channel_feed::{ChannelFeed, ChannelFeedQuery, feed},
    channel_titles,
    diary::Status,
    providers::ProvidersConfig,
};
use anime_publisher::services::{
    channel_posts::{ChannelSeen, ChannelSync, ChannelWork, remove, sync},
    editorial::*,
};
use chrono::Utc;
use sqlx::PgPool;

fn quiet() -> ChannelSync {
    ChannelSync {
        channel: CHANNEL,
        username: None,
        seen: vec![],
        gone: vec![],
        refused: vec![],
        claim: false,
    }
}
async fn claim(db: &PgPool) -> ChannelWork {
    let r = ChannelSync {
        claim: true,
        ..quiet()
    };
    sync(db, r).await.unwrap()
}
async fn gone(db: &PgPool, id: i32) {
    let r = ChannelSync {
        gone: vec![id],
        ..quiet()
    };
    sync(db, r).await.unwrap();
}
async fn page(db: &PgPool, before: Option<i32>) -> ChannelFeed {
    feed(db, Some(CHANNEL), ChannelFeedQuery { before })
        .await
        .unwrap()
}
/// Записывает опубликованные выпуски в реестр, как это делает подтверждение публикации.
async fn register(db: &PgPool) {
    sqlx::query(
        "insert into hub.channel_posts(channel,message_id,post_id) select p.channel,v.message_id,p.id
        from hub.editorial_versions v join hub.editorial_posts p using(id) where v.state='published' on conflict do nothing",
    )
    .execute(db)
    .await
    .unwrap();
}

/// Удалённый пост маскоты больше не вспоминают: ни когда его убрали руками, ни когда удаление только попросили.
#[sqlx::test]
async fn mascots_forget_a_deleted_post(db: PgPool) {
    published(&db, 1, "Кай", "Смотрю всё залпом!", 41, None).await;
    published(&db, 2, "Юки", "Помню первую серию.", 40, None).await;
    register(&db).await;
    assert!(think(&db, PLAIN).await.1.contains("Смотрю всё залпом!"));
    remove(&db, "admin", Some(CHANNEL), 41).await.unwrap();
    let asked = think(&db, PLAIN).await.1;
    assert!(
        !asked.contains("Смотрю всё залпом!") && asked.contains("Помню первую серию"),
        "{asked}"
    );
    gone(&db, 40).await;
    assert!(!think(&db, PLAIN).await.1.contains("Память редакции"));
}

#[sqlx::test]
async fn the_bot_checks_recent_posts_and_removes_on_request(db: PgPool) {
    for id in 1..=12 {
        let r = ChannelSync {
            seen: vec![ChannelSeen {
                message_id: id,
                text: format!("Пост {id}"),
                posted_at: Utc::now(),
                buttons: id == 12,
            }],
            ..quiet()
        };
        sync(&db, r).await.unwrap();
    }
    // пост с чужими кнопками не проверяем; за раз не больше десяти, и сразу повторно они не выдаются
    let first = claim(&db).await;
    assert_eq!(first.check.len(), 10);
    assert!(!first.check.contains(&12) && first.remove.is_empty());
    assert_eq!(claim(&db).await.check, [1]);
    assert!(claim(&db).await.check.is_empty());

    remove(&db, "admin", Some(CHANNEL), 5).await.unwrap();
    let work = claim(&db).await;
    assert_eq!(
        work.remove.iter().map(|r| r.message_id).collect::<Vec<_>>(),
        [5]
    );
    // повторная просьба и чужой номер — «не найдено»
    for id in [5, 99] {
        let err = remove(&db, "admin", Some(CHANNEL), id).await.unwrap_err();
        assert_eq!(err.code(), "not_found");
    }
    // Telegram не разрешил: пост снова в ленте, просьбу можно повторить
    assert!(page(&db, None).await.posts.iter().all(|p| p.id != 5));
    let r = ChannelSync {
        refused: vec![5],
        ..quiet()
    };
    sync(&db, r).await.unwrap();
    assert!(claim(&db).await.remove.is_empty());
    remove(&db, "admin", Some(CHANNEL), 5).await.unwrap();
    gone(&db, 5).await;
    assert!(claim(&db).await.remove.is_empty());
}

#[sqlx::test]
async fn the_feed_shows_what_is_in_the_channel(db: PgPool) {
    let title = |name: &'static str, key: i64, adult: bool| {
        sqlx::query_scalar::<_, i64>(
            "insert into catalog.titles(name_orig,release_status,shikimori_id,synced_at,is_adult) values($1,'released',$2,now(),$3) returning id",
        )
        .bind(name)
        .bind(key)
        .bind(adult)
        .fetch_one(&db)
    };
    let (good, adult) = (
        title("Monster", 1, false).await.unwrap(),
        title("Hidden", 2, true).await.unwrap(),
    );
    published(
        &db,
        0,
        "Ая",
        "Фильм выйдет\n\nПодробности.\n\nMonster\nДрама\n\n💜 Ая",
        21,
        None,
    )
    .await;
    published(&db, 1, "Кай", "Скрытое\n\nТекст.", 20, None).await;
    for (id, name, message) in [(good, "Monster", 21), (adult, "Hidden", 20)] {
        sqlx::query("update hub.editorial_posts p set facts=$1 from hub.editorial_versions v where v.id=p.id and v.message_id=$2")
            .bind(serde_json::json!({"titles":[{"id":id,"name":name}]}))
            .bind(message)
            .execute(&db)
            .await
            .unwrap();
    }
    register(&db).await;
    let digest = morning(&db).await;
    sqlx::query("with d as (update hub.channel_digest set state='published',message_id=30,caption=E'Доброе утро\\nСерий много.\\n\\n22.12' where id=$1 returning id)
        insert into hub.channel_posts(channel,message_id,digest_id) select $2,30,id from d")
        .bind(digest)
        .bind(CHANNEL)
        .execute(&db)
        .await
        .unwrap();
    let r = ChannelSync {
        username: Some("anime_hub".into()),
        seen: (1..=11)
            .map(|id| ChannelSeen {
                message_id: id,
                text: format!("Пост {id}"),
                posted_at: Utc::now(),
                buttons: false,
            })
            .collect(),
        ..quiet()
    };
    sync(&db, r).await.unwrap();
    let first = page(&db, None).await;
    let morning_post = first.digest.unwrap();
    assert_eq!(
        (morning_post.title.as_deref(), morning_post.text.as_str()),
        (Some("Доброе утро"), "Серий много.")
    );
    // скрытый тайтл в ленту не попадает вместе с постом
    assert_eq!(
        first.posts.iter().map(|p| p.id).collect::<Vec<_>>(),
        [21, 11, 10, 9, 8, 7, 6, 5, 4]
    );
    let news = &first.posts[0];
    assert_eq!(
        (news.title.as_deref(), news.text.as_str(), news.url.as_str()),
        (
            Some("Фильм выйдет"),
            "Подробности.",
            "https://t.me/anime_hub/21"
        )
    );
    assert_eq!((news.titles.len(), news.titles[0].id), (1, good));
    assert!(first.posts[1].author.is_none() && first.posts[1].text == "Пост 11");
    let second = page(&db, first.next).await;
    assert_eq!(
        second.posts.iter().map(|p| p.id).collect::<Vec<_>>(),
        [3, 2, 1]
    );
    assert!(second.next.is_none() && second.digest.is_none());
    // удалённый дайджест пропадает и больше не обновляется
    gone(&db, 30).await;
    assert!(page(&db, None).await.digest.is_none());
    let state: String = sqlx::query_scalar("select state from hub.channel_digest where id=$1")
        .bind(digest)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(state, "rejected");
    let history = whole_history(&db).await.unwrap();
    let gone = history.iter().find(|p| p.rubric.is_none()).unwrap();
    assert!(gone.deleted && !gone.deletable);
    assert!(
        history
            .iter()
            .any(|p| p.message_id == Some(21) && p.deletable)
    );
}

#[sqlx::test]
async fn the_digest_lists_its_titles_with_the_diary_status(db: PgPool) {
    let mut ids = vec![];
    for (key, name, adult) in [
        (1, "Monster", false),
        (2, "Mushishi", false),
        (3, "Hidden", true),
    ] {
        let id: i64 = sqlx::query_scalar(
            "insert into catalog.titles(name_orig,release_status,shikimori_id,synced_at,is_adult,episodes_total) values($1,'ongoing',$2,now(),$3,12) returning id",
        )
        .bind(name)
        .bind(key as i64)
        .bind(adult)
        .fetch_one(&db)
        .await
        .unwrap();
        ids.push(id);
    }
    // у первого сегодня две серии, вторая — финал; у второго премьера с уже вышедшей озвучкой
    for (title, episode, kind, hour) in [
        (ids[0], 12, "air_jp", 12),
        (ids[0], 11, "air_jp", 11),
        (ids[1], 1, "air_jp", 1),
        (ids[1], 1, "dub_ru", 0),
        (ids[2], 1, "air_jp", 1),
    ] {
        sqlx::query(
            "insert into catalog.schedule_events(title_id,episode,kind,at,precision,provider)
             values($1,$2,$3,(date_trunc('day',now() at time zone 'Europe/Moscow') + make_interval(hours=>$4)) at time zone 'Europe/Moscow','exact','shikimori')",
        )
        .bind(title)
        .bind(episode)
        .bind(kind)
        .bind(hour)
        .execute(&db)
        .await
        .unwrap();
    }
    let digest = morning(&db).await;
    sqlx::query("insert into hub.channel_posts(channel,message_id,digest_id) values($1,30,$2)")
        .bind(CHANNEL)
        .bind(digest)
        .execute(&db)
        .await
        .unwrap();
    let user: i64 =
        sqlx::query_scalar("insert into hub.users(display_name) values('Гость') returning id")
            .fetch_one(&db)
            .await
            .unwrap();
    sqlx::query("insert into diary.entries(user_id,title_id,status) values($1,$2,'watching')")
        .bind(user)
        .bind(ids[0])
        .execute(&db)
        .await
        .unwrap();
    let cfg = ProvidersConfig::defaults();
    let get = |id| channel_titles::get(&db, &cfg, Some(CHANNEL), user, id);
    let list = get(30).await.unwrap().titles;
    // 18+ нет, серии одного тайтла вместе
    assert_eq!(
        list.iter().map(|t| t.title.id).collect::<Vec<_>>(),
        [ids[1], ids[0]]
    );
    assert!(list[0].dub && list[0].premiere && !list[0].finale && list[0].status.is_none());
    assert_eq!(list[1].episodes, [11.0, 12.0]);
    assert!(list[1].finale && !list[1].dub && list[1].status == Some(Status::Watching));
    // время — первой из серий
    assert!(list[1].at.unwrap() > list[0].at.unwrap());
    assert_eq!(get(99).await.err().unwrap().code(), "not_found");
    gone(&db, 30).await;
    assert_eq!(get(30).await.err().unwrap().code(), "not_found");
}
