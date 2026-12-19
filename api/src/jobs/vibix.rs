//! Один запрос за такт. Курсор и пауза общие для всех экземпляров воркера.
use anyhow::{Context, Result, ensure};
use chrono::Utc;
use reqwest::{Client, header, redirect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Transaction};
use std::time::Duration;

const ROOT: &str = "https://vibix.org/api/v1/publisher/videos";
const FIELDS: &str = "id,type,name_original,name_rus,year,kp_id,imdb_id,iframe_url";

pub struct Sync {
    client: Option<Client>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Cursor {
    genre: Option<u64>,
    page: u32,
    limit: u32,
    last_request: i64,
    after: i64,
    failures: u32,
    blocked: Option<u16>,
}

impl Sync {
    pub fn from_env(enabled: bool) -> Result<Self> {
        let token = std::env::var("VIBIX_API_TOKEN").unwrap_or_default();
        if !enabled || token.trim().is_empty() {
            return Ok(Self { client: None });
        }
        let mut auth = header::HeaderValue::from_str(&format!("Bearer {token}"))?;
        auth.set_sensitive(true);
        let mut headers = header::HeaderMap::new();
        headers.insert(header::AUTHORIZATION, auth);
        headers.insert(
            header::ACCEPT,
            header::HeaderValue::from_static("application/json"),
        );
        let client = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(12))
            .redirect(redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()?;
        Ok(Self {
            client: Some(client),
        })
    }

    pub async fn tick(&self, db: &PgPool) -> Result<usize> {
        let Some(client) = &self.client else {
            return Ok(0);
        };
        let settings = crate::services::catalog::vibix::settings(db).await?;
        if !settings.enabled {
            return Ok(0);
        }
        let mut tx = db.begin().await?;
        let Some(sqlx::types::Json(mut cursor)) =
            sqlx::query_scalar::<_, sqlx::types::Json<Cursor>>(
                "select value from catalog.sync_state where key='vibix' for update skip locked",
            )
            .fetch_optional(&mut *tx)
            .await?
        else {
            return Ok(0);
        };
        let now = Utc::now().timestamp();
        // Обычный интервал меняется на ходу. Retry-After и суточная пауза действуют независимо.
        if cursor.blocked.is_some()
            || cursor.after > now
            || cursor.last_request + i64::from(settings.interval_secs) > now
        {
            return Ok(0);
        }
        if cursor.limit != settings.page_size as u32 {
            cursor = Cursor {
                limit: settings.page_size as u32,
                ..Default::default()
            };
        }
        let mut delay = 0;
        let result = fetch(client, &cursor, &mut delay).await;
        let result = match result {
            Ok(body) => ingest(&mut tx, &mut cursor, body, &mut delay).await,
            Err(e) => Err(e),
        };
        if let Err(e) = &result {
            cursor.failures = cursor.failures.saturating_add(1);
            delay = delay.max(60u64 << cursor.failures.min(6));
            if let Some(status) = e.downcast_ref::<reqwest::Error>().and_then(|e| e.status())
                && status.is_client_error()
                && !matches!(status.as_u16(), 408 | 429)
            {
                cursor.blocked = Some(status.as_u16());
                tracing::error!(%status,"Vibix sync paused until operator reset");
            }
        } else {
            cursor.failures = 0;
        }
        cursor.last_request = Utc::now().timestamp();
        cursor.after = cursor
            .last_request
            .saturating_add(i64::try_from(delay).unwrap_or(i64::MAX));
        sqlx::query("update catalog.sync_state set value=$1,updated_at=now() where key='vibix'")
            .bind(sqlx::types::Json(cursor))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        result
    }
}

async fn fetch(client: &Client, c: &Cursor, delay: &mut u64) -> Result<Value> {
    let request = if let Some(genre) = c.genre {
        client.get(format!("{ROOT}/links")).query(&[
            ("genre[]", genre.to_string()),
            ("fields", FIELDS.into()),
            ("page", c.page.to_string()),
            ("limit", c.limit.to_string()),
        ])
    } else {
        client.get(format!("{ROOT}/genres"))
    };
    let response = request.send().await?;
    if let Some(retry) = response
        .headers()
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        && let Some(seconds) = retry.parse().ok().or_else(|| {
            chrono::DateTime::parse_from_rfc2822(retry)
                .ok()
                .map(|date| (date.timestamp() - Utc::now().timestamp()).max(0) as u64)
        })
    {
        *delay = (*delay).max(seconds);
    }
    Ok(response.error_for_status()?.json().await?)
}

fn number(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| *n > 0)
}

fn row(v: &Value) -> Result<Value> {
    let id = number(&v["id"]).context("invalid Vibix id")?;
    ensure!(
        matches!(v["type"].as_str(), Some("serial" | "movie")),
        "unexpected Vibix type"
    );
    let imdb = v["imdb_id"].as_str().filter(|s| {
        s.strip_prefix("tt")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    });
    Ok(
        json!({"video_id":id,"kind":v["type"],"original":v["name_original"].as_str(),
        "russian":v["name_rus"].as_str(),"release_year":number(&v["year"]).filter(|n|*n<10000),
        "kp_id":number(&v["kp_id"]),"imdb_id":imdb,"iframe_url":v["iframe_url"].as_str()}),
    )
}

async fn ingest(
    tx: &mut Transaction<'_, Postgres>,
    c: &mut Cursor,
    body: Value,
    delay: &mut u64,
) -> Result<usize> {
    ensure!(body["success"] != false, "Vibix request unsuccessful");
    let data = body["data"].as_array().context("missing Vibix data")?;
    if c.genre.is_none() {
        let genre = data
            .iter()
            .find(|v| {
                v["name"]
                    .as_str()
                    .is_some_and(|s| s.trim().to_lowercase() == "аниме")
                    || v["name_eng"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case("anime"))
            })
            .and_then(|v| number(&v["id"]))
            .context("missing anime genre")?;
        c.genre = Some(genre as u64);
        c.page = 1;
        return Ok(0);
    }
    let meta = &body["meta"];
    let last = number(&meta["last_page"]).context("missing last_page")?;
    ensure!(
        number(&meta["current_page"]) == Some(i64::from(c.page))
            && last >= i64::from(c.page)
            && !data.is_empty(),
        "invalid or empty Vibix page"
    );
    let rows = data.iter().map(row).collect::<Result<Vec<_>>>()?;
    if c.page == 1 {
        sqlx::query("delete from catalog.vibix_stage")
            .execute(&mut **tx)
            .await?;
    }
    sqlx::query("insert into catalog.vibix_stage select * from jsonb_populate_recordset(null::catalog.vibix_stage,$1) on conflict do nothing")
        .bind(sqlx::types::Json(&rows)).execute(&mut **tx).await?;
    tracing::info!(page=c.page,last,received=rows.len(),per_page=?number(&meta["per_page"]),total=?number(&meta["total"]),"Vibix metadata");
    if i64::from(c.page) == last {
        let count: i64 = sqlx::query_scalar("select count(*) from catalog.vibix_stage")
            .fetch_one(&mut **tx)
            .await?;
        if number(&meta["total"]) != Some(count) {
            c.page = 1;
            anyhow::bail!("Vibix catalog changed during sync, restarting from page 1");
        }
        sqlx::query("delete from catalog.vibix_matches where origin='auto'")
            .execute(&mut **tx)
            .await?;
        sqlx::query("delete from catalog.vibix_videos")
            .execute(&mut **tx)
            .await?;
        sqlx::query("insert into catalog.vibix_videos select * from catalog.vibix_stage")
            .execute(&mut **tx)
            .await?;
        let matched = sqlx::query(include_str!("vibix_match.sql"))
            .execute(&mut **tx)
            .await?
            .rows_affected();
        tracing::info!(matched, "Vibix sync complete");
        c.genre = None;
        c.page = 0;
        *delay = (*delay).max(86400);
    } else {
        c.page += 1;
    }
    Ok(rows.len())
}

#[test]
fn projects_only_video_metadata() {
    let v=row(&json!({"id":813069,"type":"serial","year":"2024","imdb_id":"tt16156736","kp_id":"4747934","embed_code":"ignored"})).unwrap();
    assert_eq!(v["release_year"], 2024);
    assert_eq!(v["kp_id"], 4747934);
    assert!(v.get("embed_code").is_none());
    assert!(row(&json!({"id":0,"type":"movie"})).is_err());
}

#[cfg(all(test, feature = "db-tests"))]
#[sqlx::test]
async fn vibix_snapshot(db: PgPool) -> Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("insert into catalog.titles(shikimori_id,name_orig,kind,release_status,aired_on)
        values (50392,'Mato Seihei no Slave','tv','released','2024-01-01'),
               (58505,'Mato Seihei no Slave 2','tv','released','2026-01-01'),
               (33,'Same','movie','released','2024-02-01'),(34,'Same','movie','released','2024-03-01')")
        .execute(&mut *tx).await?;
    sqlx::query("insert into catalog.vibix_matches select id,813069,2,'manual' from catalog.titles where shikimori_id=58505").execute(&mut *tx).await?;
    let mut c = Cursor::default();
    let mut delay = 60;
    ingest(
        &mut tx,
        &mut c,
        json!({"data":[{"name":"Аниме","id":25}]}),
        &mut delay,
    )
    .await?;
    let page = json!({"data":[{"id":813069,"name_original":"Mato Seihei no Slave","type":"serial","year":"2024","kp_id":4747934,"imdb_id":"tt16156736"}],
       "meta":{"current_page":1,"last_page":2,"total":2}});
    ingest(&mut tx, &mut c, page.clone(), &mut delay).await?;
    assert!(ingest(&mut tx, &mut c, page, &mut delay).await.is_err());
    assert_eq!(c.page, 2);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from catalog.vibix_videos")
            .fetch_one(&mut *tx)
            .await?,
        0
    );
    let last = json!({"data":[{"id":7,"name_original":"Same","type":"movie","year":2024}],
       "meta":{"current_page":2,"last_page":2,"total":2}});
    ingest(&mut tx, &mut c, last, &mut delay).await?;
    let links:Vec<(i64,i32,i64)>=sqlx::query_as("select t.shikimori_id,m.season,v.kp_id from catalog.vibix_matches m join catalog.titles t on t.id=m.title_id join catalog.vibix_videos v using(video_id) order by season").fetch_all(&mut *tx).await?;
    assert_eq!(links, vec![(50392, 1, 4747934), (58505, 2, 4747934)]);
    assert_eq!(delay, 86400);
    Ok(())
}
