//! Новости источников для рубрики канала. Отбор и пересказ — в редакции (`crates/publisher/src/services/editorial/stories.rs`), здесь только запас записей:
//! выпуск не зависит от того, отвечает ли источник именно сейчас.
use super::*;
use crate::services::providers::NewsItem;

/// Старше этого новость уже не выйдет. Взятые в выпуск записи остаются: по ним видно, о чём уже писали.
const KEEP_DAYS: i32 = 30;

pub async fn sync_news(db: &PgPool, reg: &Registry) -> Result<usize> {
    let mut total = 0;
    let mut kinds = vec![MediaType::Anime];
    if reg.config().manga.get() {
        kinds.push(MediaType::Manga);
    }
    for provider in reg.all() {
        for media in &kinds {
            match provider.news(*media, Call::worker()).await {
                Ok(news) => total += keep(db, provider.code(), *media, news).await?,
                Err(err) => {
                    stop(provider.code(), "editorial_news", &err);
                    break;
                }
            }
        }
    }
    sqlx::query("delete from hub.editorial_news where post_id is null and published_at<now()-make_interval(days=>$1)")
        .bind(KEEP_DAYS)
        .execute(db)
        .await?;
    Ok(total)
}

async fn keep(db: &PgPool, code: &str, media: MediaType, news: Vec<NewsItem>) -> Result<usize> {
    let mut saved = 0;
    for n in news {
        saved += sqlx::query(
            "insert into hub.editorial_news(provider,id,title,body,tags,anime_id,comments,url,published_at,media_type)
            values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
            on conflict (provider,id) do update set title=excluded.title,body=excluded.body,tags=excluded.tags,
                anime_id=excluded.anime_id,comments=excluded.comments,media_type=excluded.media_type",
        )
        .bind(code)
        .bind(n.id)
        .bind(n.title)
        .bind(n.body)
        .bind(n.tags)
        .bind(n.external_id)
        .bind(n.comments)
        .bind(n.url)
        .bind(n.at)
        .bind(media.as_str())
        .execute(db)
        .await?
        .rows_affected() as usize;
    }
    Ok(saved)
}
