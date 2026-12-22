//! Новости источников для рубрики канала. Отбор и пересказ — в редакции (`services/editorial/stories.rs`), здесь только запас записей:
//! выпуск не зависит от того, отвечает ли источник именно сейчас.
use super::*;

/// Старше этого новость уже не выйдет. Взятые в выпуск записи остаются: по ним видно, о чём уже писали.
const KEEP_DAYS: i32 = 30;

pub async fn sync_news(db: &PgPool, reg: &Registry) -> Result<usize> {
    let mut total = 0;
    for provider in reg.all() {
        let code = provider.code();
        let news = match provider.news(Call::worker()).await {
            Ok(news) => news,
            Err(err) => {
                stop(code, "editorial_news", &err);
                continue;
            }
        };
        for n in news {
            total += sqlx::query(
                "insert into hub.editorial_news(provider,id,title,body,tags,anime_id,comments,url,published_at)
                values($1,$2,$3,$4,$5,$6,$7,$8,$9)
                on conflict (provider,id) do update set title=excluded.title,body=excluded.body,tags=excluded.tags,
                    anime_id=excluded.anime_id,comments=excluded.comments",
            )
            .bind(code)
            .bind(n.id)
            .bind(n.title)
            .bind(n.body)
            .bind(n.tags)
            .bind(n.anime_id)
            .bind(n.comments)
            .bind(n.url)
            .bind(n.at)
            .execute(db)
            .await?
            .rows_affected() as usize;
        }
    }
    sqlx::query("delete from hub.editorial_news where post_id is null and published_at<now()-make_interval(days=>$1)")
        .bind(KEEP_DAYS)
        .execute(db)
        .await?;
    Ok(total)
}
