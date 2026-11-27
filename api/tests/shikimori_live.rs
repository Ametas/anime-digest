//! Проверка клиента на ЖИВОМ Shikimori (нужна сеть; в CI не запускается, поэтому `#[ignore]`):
//!
//!     cargo test --features db-tests --test shikimori_live -- --ignored --nocapture
//!
//! Подтверждает, что реальные ответы GraphQL разбираются и маппятся в каталог (формы ответов могли измениться).
mod common;

use std::time::Duration;

use anime_api::services::{
    catalog::sync,
    shikimori::{Class, ShikiConfig, Shikimori, graphql::AnimeQuery},
};

fn client() -> Shikimori {
    let cfg = ShikiConfig::from_lookup(&|k| match k {
        "SHIKIMORI_APP_NAME" => Some("anime-hub-diary-livecheck".into()),
        _ => None,
    })
    .unwrap();
    let url = std::env::var("TEST_REDIS_URL").expect("TEST_REDIS_URL");
    let redis = redis::Client::open(url).unwrap();
    let conn = futures_lite_block(redis::aio::ConnectionManager::new(redis));
    Shikimori::new(
        cfg,
        conn,
        format!("live-{}:", uuid::Uuid::new_v4().simple()),
    )
    .unwrap()
}

fn futures_lite_block<T>(f: impl std::future::Future<Output = Result<T, redis::RedisError>>) -> T {
    tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(f)).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "ходит в настоящий Shikimori"]
async fn graphql_finds_the_whole_franchise_by_the_russian_title() {
    let shiki = client();
    let list = shiki
        .animes(
            Class::Api,
            Duration::from_secs(5),
            &AnimeQuery {
                search: Some("Поднятие уровня в одиночку".into()),
                page: 1,
                limit: 10,
                censored: Some(true),
                ..AnimeQuery::default()
            },
        )
        .await
        .expect("запрос к Shikimori");
    let names: Vec<_> = list
        .iter()
        .map(|a| a.russian.clone().unwrap_or_default())
        .collect();
    println!("{names:#?}");
    assert!(
        names
            .iter()
            .filter(|n| n.starts_with("Поднятие уровня в одиночку"))
            .count()
            >= 5,
        "{names:?}"
    );
    for a in &list {
        let row = sync::map_detail(a, &shiki.config().base_url, false).expect("маппинг");
        assert!(row.synced_hint(), "{}", a.id);
    }
}

trait Hint {
    fn synced_hint(&self) -> bool;
}
impl Hint for sync::TitleRow {
    /// У реального ответа есть всё, что нужно карточке: постер, рейтинг, жанры.
    fn synced_hint(&self) -> bool {
        self.poster_url.is_some() && self.age_rating.is_some() && !self.genres.is_empty()
    }
}
