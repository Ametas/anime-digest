//! Английские названия и описания каталога из Kitsu (`docs/i18n-design.md`). Условия API не опубликованы, поэтому ходим щадяще: один запрос за проход,
//! до 20 тайтлов в нём. Сначала известные тайтлы, которых ещё не проверяли; потом изредка перепроверяем остальные.
use super::*;
use crate::services::providers::kitsu_texts::TEXTS_BATCH;

const SOURCE: &str = "kitsu";
const LANG: &str = "en";

async fn next(db: &PgPool, media: MediaType) -> Result<Vec<(i64, String)>> {
    Ok(sqlx::query_as(concat!(
        "select t.id, x.external_id
         from catalog.titles t
         join lateral (
            -- номера Shikimori и MyAnimeList — одни и те же
            select x.external_id from catalog.title_external_ids x
            where x.title_id = t.id and x.provider in ('mal', 'shikimori') and (x.media_type = 'anime') = ($1 = 'anime')
            order by x.provider limit 1
         ) x on true
         left join catalog.title_texts d on d.title_id = t.id and d.lang = $2
         where ",
        visible_media!("t", "$1"),
        " and (d.title_id is null or d.checked_at < now() - case
                when d.description is not null then interval '180 days'
                when t.release_status = 'released' then interval '90 days'
                else interval '14 days' end)
         order by d.title_id is null desc, t.members desc nulls last, t.id limit $3"
    ))
    .bind(media.as_str())
    .bind(LANG)
    .bind(TEXTS_BATCH as i64)
    .fetch_all(db)
    .await?)
}

/// Один запрос к источнику; результат — у скольких тайтлов появилось или обновилось описание. Источник выключен или проверять нечего — ноль.
pub async fn sync_title_texts(db: &PgPool, reg: &Registry) -> Result<usize> {
    let Some(provider) = reg.get(SOURCE).filter(|_| reg.is_enabled(SOURCE)) else {
        return Ok(0);
    };
    let mut batch = (MediaType::Anime, next(db, MediaType::Anime).await?);
    if batch.1.is_empty() && reg.config().manga.get() {
        batch = (MediaType::Manga, next(db, MediaType::Manga).await?);
    }
    let (media, titles) = batch;
    if titles.is_empty() {
        return Ok(0);
    }
    let ids: Vec<String> = titles.iter().map(|(_, id)| id.clone()).collect();
    let texts = match provider.texts_by_mal(media, Call::worker(), &ids).await {
        Ok(texts) => texts,
        Err(err) => {
            stop(SOURCE, "title_texts", &err);
            return Ok(0);
        }
    };
    let mut found = 0;
    let mut tx = db.begin().await?;
    for (title, mal_id) in titles {
        let text = texts.iter().find(|t| t.mal_id == mal_id);
        found += usize::from(text.is_some_and(|t| t.description.is_some()));
        // пропавшее у источника не стираем
        sqlx::query(
            "insert into catalog.title_texts (title_id, lang, name, description, credit, source) values ($1, $2, $3, $4, $5, $6)
             on conflict (title_id, lang) do update set
                name = coalesce(excluded.name, title_texts.name),
                credit = case when excluded.description is null then title_texts.credit else excluded.credit end,
                description = coalesce(excluded.description, title_texts.description),
                source = excluded.source, checked_at = now()",
        )
        .bind(title)
        .bind(LANG)
        .bind(text.and_then(|t| t.name.as_deref()))
        .bind(text.and_then(|t| t.description.as_deref()))
        .bind(text.and_then(|t| t.credit.as_deref()))
        .bind(SOURCE)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(found)
}
