//! Лента канала для главной страницы сайта: последние посты из реестра (`channel_posts`) и свежий утренний дайджест.
use crate::{
    error::ApiError,
    services::{
        catalog::brief::{TitleBrief, TitleBriefRow},
        channel_reaction::Reaction,
        editorial::EditorialRubric,
    },
};
use anime_mascots::Mascot;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};

const PAGE: i64 = 10;
/// Обложек у одного поста.
const TITLES: usize = 6;

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct ChannelFeedQuery {
    /// Посты старше этого номера (`next` предыдущей страницы).
    pub before: Option<i32>,
}

#[derive(Serialize, ToSchema)]
pub struct ChannelFeed {
    /// Утренний дайджест за сегодня или вчера; только на первой странице.
    pub digest: Option<ChannelPost>,
    pub posts: Vec<ChannelPost>,
    /// Номер для следующей страницы; пусто — постов больше нет.
    pub next: Option<i32>,
}

#[derive(Serialize, ToSchema)]
pub struct ChannelPost {
    /// Номер сообщения в канале.
    pub id: i32,
    /// Рубрика; пусто у дайджеста и у поста, написанного человеком.
    pub rubric: Option<EditorialRubric>,
    /// Чьим голосом написан; пусто — человек.
    pub author: Option<Mascot>,
    pub title: Option<String>,
    /// Простой текст, абзацы разделены пустой строкой.
    pub text: String,
    /// Реакция другого маскота под постом.
    pub reaction: Option<Reaction>,
    pub posted_at: DateTime<Utc>,
    /// Ссылка на пост в Telegram.
    pub url: String,
    /// Тайтлы поста, которые есть в каталоге.
    pub titles: Vec<TitleBrief>,
}

#[derive(FromRow)]
struct Row {
    message_id: i32,
    posted_at: DateTime<Utc>,
    username: Option<String>,
    rubric: Option<EditorialRubric>,
    author: Option<String>,
    caption: String,
    #[sqlx(json(nullable))]
    reaction: Option<Reaction>,
    /// Тайтлы снимка: id и название, под которым тайтл стоит в тексте.
    ids: Vec<i64>,
    names: Vec<String>,
}

// Свою подпись и текст пост берёт у выпуска или дайджеста, у написанного человеком текст хранится в реестре.
macro_rules! feed_rows {
    ($where:literal) => {
        concat!(
            "select c.message_id,c.posted_at,h.username,p.rubric,coalesce(v.author,d.author) as author,
            coalesce(v.caption,d.caption,c.text) as caption,coalesce(v.reaction,d.reaction) as reaction,
            array(select (t->>'id')::bigint from jsonb_array_elements(case when jsonb_typeof(p.facts->'titles')='array' then p.facts->'titles' else '[]' end) t) as ids,
            array(select coalesce(t->>'name','') from jsonb_array_elements(case when jsonb_typeof(p.facts->'titles')='array' then p.facts->'titles' else '[]' end) t) as names
            from hub.channel_posts c
            left join hub.channels h on h.id=c.channel
            left join hub.editorial_posts p on p.id=c.post_id
            left join hub.editorial_versions v on v.id=p.id and v.message_id=c.message_id and v.state='published'
            left join hub.channel_digest d on d.id=c.digest_id
            where c.channel=$1 and c.deleted_at is null and c.removal is null and ",
            $where
        )
    };
}

pub async fn feed(
    db: &PgPool,
    channel: Option<i64>,
    q: ChannelFeedQuery,
) -> Result<ChannelFeed, ApiError> {
    let mut rows: Vec<Row> = sqlx::query_as(feed_rows!(
        "c.digest_id is null and ($2::int is null or c.message_id<$2) order by c.message_id desc limit $3"
    ))
    .bind(channel)
    .bind(q.before)
    .bind(PAGE + 1)
    .fetch_all(db)
    .await?;
    let next = (rows.len() as i64 > PAGE).then(|| {
        rows.truncate(PAGE as usize);
        rows.last().map(|r| r.message_id)
    });
    let digest: Option<Row> =
        match q.before {
            Some(_) => None,
            None => sqlx::query_as(feed_rows!(
                "d.day>=(now() at time zone 'Europe/Moscow')::date-1 order by d.day desc limit 1"
            ))
            .bind(channel)
            .fetch_optional(db)
            .await?,
        };
    let ids: Vec<i64> = rows.iter().flat_map(|r| r.ids.iter().copied()).collect();
    let titles = briefs(db, &ids).await?;
    let post = |r| present(r, channel.unwrap_or_default(), &titles);
    Ok(ChannelFeed {
        digest: digest.and_then(post),
        posts: rows.into_iter().filter_map(post).collect(),
        next: next.flatten(),
    })
}

pub(super) async fn briefs(
    db: &PgPool,
    ids: &[i64],
) -> Result<HashMap<i64, TitleBrief>, sqlx::Error> {
    #[derive(FromRow)]
    struct Found {
        #[sqlx(flatten)]
        title: TitleBriefRow,
    }
    let rows: Vec<Found> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        " from catalog.titles t where t.id=any($1) and ",
        visible!("t")
    ))
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| TitleBrief::from(r.title))
        .map(|t| (t.id, t))
        .collect())
}

/// Пост для сайта. `None` — все его тайтлы скрыты из каталога: 18+ и убранное не показываем нигде.
fn present(r: Row, channel: i64, titles: &HashMap<i64, TitleBrief>) -> Option<ChannelPost> {
    let found: Vec<_> = r
        .ids
        .iter()
        .filter_map(|id| titles.get(id))
        .cloned()
        .collect();
    if !r.ids.is_empty() && found.is_empty() {
        return None;
    }
    let author = r.author.as_deref().and_then(Mascot::from_name);
    let (title, text) = match author {
        Some(author) => split(&r.caption, author, &r.names),
        None => (None, r.caption),
    };
    Some(ChannelPost {
        id: r.message_id,
        rubric: r.rubric,
        author,
        title,
        text,
        reaction: r.reaction,
        posted_at: r.posted_at,
        url: link(channel, r.username.as_deref(), r.message_id),
        titles: found.into_iter().take(TITLES).collect(),
    })
}

/// Заголовок и сам текст выпуска. У подборок и дайджеста реплика стоит в первом абзаце под заголовком, дальше идут карточки и расписание:
/// на сайте они показаны иначе. У остальных рубрик текст — всё после заголовка, кроме карточки тайтла и подписи маскота.
fn split(caption: &str, author: Mascot, names: &[String]) -> (Option<String>, String) {
    let (first, rest) = caption.split_once("\n\n").unwrap_or((caption, ""));
    if let Some((title, remark)) = first.split_once('\n') {
        return (Some(title.to_owned()), remark.to_owned());
    }
    let (sign, _) = super::channel_voice::signature(author);
    let mut text = rest.strip_suffix(&sign).unwrap_or(rest).trim_end();
    if let Some(at) = names
        .iter()
        .filter(|n| !n.is_empty())
        .filter_map(|n| text.rfind(&format!("\n\n{n}\n")))
        .min()
    {
        text = &text[..at];
    }
    (Some(first.to_owned()), text.to_owned())
}

/// Публичный канал открывается по имени, закрытый — только у участников по внутреннему номеру.
fn link(channel: i64, username: Option<&str>, message_id: i32) -> String {
    match username {
        Some(name) => format!("https://t.me/{name}/{message_id}"),
        None => {
            let id = channel.unsigned_abs().to_string();
            let id = id.strip_prefix("100").unwrap_or(&id);
            format!("https://t.me/c/{id}/{message_id}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_shows_only_the_text_of_a_post() {
        let names = vec!["Хайкю!!".to_owned()];
        let news =
            "Фильм выйдет в июне\n\nПервый абзац.\n\n— Жду.\n\nХайкю!!\nСпорт · 2027\n\n💜 Ая";
        assert_eq!(
            split(news, Mascot::Aya, &names),
            (
                Some("Фильм выйдет в июне".into()),
                "Первый абзац.\n\n— Жду.".into()
            )
        );
        let list = "Что посмотреть\nБерите плед.\n\nХайкю!!\nСпорт\n\n💜 Ая";
        assert_eq!(
            split(list, Mascot::Aya, &names),
            (Some("Что посмотреть".into()), "Берите плед.".into())
        );
    }

    #[test]
    fn links_open_public_and_private_channels() {
        assert_eq!(
            link(-1001234, Some("anime_hub"), 7),
            "https://t.me/anime_hub/7"
        );
        assert_eq!(link(-1001234, None, 7), "https://t.me/c/1234/7");
    }
}
