//! IndexNow: сообщаем поисковикам (Яндекс, Bing и остальные участники получают адреса друг от друга) о новых и изменившихся страницах тайтлов, чтобы
//! они не ждали обхода карты сайта. Google в протоколе не участвует, ему хватает карты. Наружу уходят только адреса открытых страниц и ключ,
//! который и так лежит на сайте. Работает только при `SITE_INDEXING=true` и известном адресе сайта.

use std::time::Duration;

use anyhow::{Result, ensure};
use serde_json::json;
use sqlx::PgPool;

use crate::services::catalog::{
    language::Lang,
    public::{index_now_key, pages, site::Site},
};

const ENDPOINT: &str = "https://api.indexnow.org/indexnow";
/// Тайтлов за прогон (адресов до двух на тайтл, по языкам). Протокол берёт до 10 000, но весь каталог разом похож на спам; популярные уходят первыми.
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

    /// Один прогон; результат — сколько адресов отправлено. Отказ поисковика ничего не отмечает: те же адреса уйдут в следующий раз.
    pub async fn run(&self, db: &PgPool, manga: bool) -> Result<usize> {
        let known: std::collections::HashMap<i64, String> =
            sqlx::query_as("select title_id, fingerprint from catalog.index_now_pages")
                .fetch_all(db)
                .await?
                .into_iter()
                .collect();
        let fresh: Vec<_> = pages::list(db, manga)
            .await?
            .into_iter()
            .filter(|p| known.get(&p.id) != Some(&p.fingerprint))
            .take(PER_RUN)
            .collect();
        if fresh.is_empty() {
            return Ok(0);
        }
        let urls: Vec<String> = fresh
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
        let (ids, prints): (Vec<i64>, Vec<String>) =
            fresh.into_iter().map(|p| (p.id, p.fingerprint)).unzip();
        sqlx::query(
            "insert into catalog.index_now_pages (title_id, fingerprint)
             select p.id, p.print from unnest($1::bigint[], $2::text[]) p(id, print)
             join catalog.titles t on t.id = p.id
             on conflict (title_id) do update set fingerprint = excluded.fingerprint, sent_at = now()",
        )
        .bind(&ids)
        .bind(&prints)
        .execute(db)
        .await?;
        Ok(ids.len())
    }
}
