//! IndexNow: сообщаем поисковикам (Яндекс, Bing и остальные участники получают адреса друг от друга) о новых и изменившихся страницах сайта, чтобы
//! они не ждали обхода карты сайта. Google в протоколе не участвует, ему хватает карты. Наружу уходят только адреса открытых страниц и ключ,
//! который и так лежит на сайте. Работает только при `SITE_INDEXING=true` и известном адресе сайта.

use std::{collections::HashMap, time::Duration};

use anyhow::{Result, ensure};
use serde_json::json;
use sqlx::PgPool;

use crate::services::catalog::{
    language::Lang,
    public::{
        index_now_key,
        listed::{Listed, Section},
        site::Site,
    },
};

const ENDPOINT: &str = "https://api.indexnow.org/indexnow";
/// Страниц за прогон (адресов до двух на страницу, по языкам). Протокол берёт до 10 000, но весь каталог разом похож на спам; первыми уходят тайтлы,
/// популярные вперёд.
const PER_RUN: usize = 1000;
pub const INTERVAL: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone)]
pub struct IndexNow {
    /// Адрес сайта, `https://host`.
    pub site: String,
    pub endpoint: String,
}

impl IndexNow {
    pub fn new(site: String) -> Self {
        Self {
            site,
            endpoint: ENDPOINT.into(),
        }
    }

    /// Один прогон; результат — о скольких страницах сообщили. Отказ поисковика ничего не отмечает: те же адреса уйдут в следующий раз.
    pub async fn run(&self, db: &PgPool, manga: bool) -> Result<usize> {
        let known: HashMap<String, String> =
            sqlx::query_as("select page, fingerprint from catalog.index_now_sent")
                .fetch_all(db)
                .await?
                .into_iter()
                .collect();
        let mut fresh: Vec<Listed> = Vec::new();
        for section in Section::all(manga) {
            let listed = section.list(db, manga).await?;
            fresh.extend(
                listed
                    .into_iter()
                    .filter(|p| known.get(&p.key) != Some(&p.fingerprint)),
            );
        }
        fresh.truncate(PER_RUN);
        if fresh.is_empty() {
            return Ok(0);
        }
        self.send(db, &fresh).await?;
        let (pages, prints): (Vec<String>, Vec<String>) =
            fresh.into_iter().map(|p| (p.key, p.fingerprint)).unzip();
        sqlx::query(
            "insert into catalog.index_now_sent (page, fingerprint) select * from unnest($1::text[], $2::text[])
             on conflict (page) do update set fingerprint = excluded.fingerprint, sent_at = now()",
        )
        .bind(&pages)
        .bind(&prints)
        .execute(db)
        .await?;
        Ok(pages.len())
    }

    async fn send(&self, db: &PgPool, pages: &[Listed]) -> Result<()> {
        let urls: Vec<String> = pages
            .iter()
            .flat_map(|p| {
                let url = |lang: &Lang| {
                    Site {
                        origin: &self.site,
                        lang: *lang,
                    }
                    .url(&p.path)
                };
                p.langs.iter().map(url)
            })
            .collect();
        let body = json!({
            "host": self.site.trim_start_matches("https://"),
            "key": index_now_key(db).await?,
            "keyLocation": format!("{}/indexnow.txt", self.site),
            "urlList": urls,
        });
        let status = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()?
            .post(&self.endpoint)
            .json(&body)
            .send()
            .await?
            .status();
        ensure!(status.is_success(), "IndexNow answered {status}");
        Ok(())
    }
}
