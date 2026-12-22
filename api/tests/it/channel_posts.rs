//! Реестр постов канала: публикации, сверка с ботом, удаление и лента сайта.
use super::{
    channel_memory::{PLAIN, morning, published, think},
    editorial::CHANNEL,
};
use anime_api::services::{
    channel_feed::{ChannelFeed, ChannelFeedQuery, feed},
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
