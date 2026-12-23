//! Справка из каталога для новости: о чём история и что уже выходило. Анонс обычно в пару строк, а читателю, который тайтл не помнит,
//! нужен контекст. Собирает код, модель здесь не участвует.
use super::{
    titles::{Title, editorial_title_cols},
    *,
};
use crate::services::catalog::excerpt;

/// Знаков описания: пересказать завязку хватит.
const ABOUT: usize = 700;
/// Сколько вышедших частей называем.
const PARTS: i64 = 6;
/// За сколько дней поднимаем прежние новости о той же истории и сколько их берём.
const RECENT_DAYS: i32 = 21;
const RECENT: i64 = 3;

/// Строки справки; пусто — каталог о тайтле ничего не знает.
pub(super) async fn of(conn: &mut PgConnection, title: i64) -> Result<Vec<String>, sqlx::Error> {
    // только основная история: спешлы и рекапы в перечне мешали бы
    let parts: Vec<Title> = sqlx::query_as(concat!(
        "select ",
        editorial_title_cols!(),
        " from catalog.franchise_titles own join catalog.franchise_titles o using(franchise_id)
        join catalog.titles t on t.id=o.title_id
        where own.title_id=$1 and o.title_id<>$1 and o.side_story is not true
        and t.media_type='anime' and t.release_status<>'anons' and ",
        visible!("t"),
        " order by t.aired_on nulls last,t.id limit $2"
    ))
    .bind(title)
    .bind(PARTS)
    .fetch_all(&mut *conn)
    .await?;
    let own: Option<String> =
        sqlx::query_scalar("select description from catalog.titles where id=$1")
            .bind(title)
            .fetch_one(conn)
            .await?;
    // у анонса своего описания часто нет: завязку берём у первой части
    let about = own
        .filter(|a| !a.trim().is_empty())
        .or_else(|| parts.iter().find_map(|t| t.about.clone()));
    let mut lines = vec![];
    if let Some(about) = about {
        let about = excerpt::sentences(&about, ABOUT);
        if !about.is_empty() {
            lines.push(format!("О чём история: {about}"));
        }
    }
    if !parts.is_empty() {
        let parts: Vec<_> = parts.iter().map(Title::part).collect();
        lines.push(format!("Уже выходило: {}.", parts.join("; ")));
    }
    Ok(lines)
}

/// Недавние новости о той же истории, кроме `news`: дата, заголовок и текст.
pub(super) async fn earlier(
    conn: &mut PgConnection,
    title: i64,
    provider: &str,
    news: i64,
    day: NaiveDate,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select 'Новость от '||to_char(n.published_at at time zone 'Europe/Moscow','DD.MM.YYYY')||'. '||n.title||E'\\n'||left(n.body,1500)
        from hub.editorial_news n
        join catalog.title_external_ids x on x.provider=n.provider and x.media_type='anime' and x.external_id=n.anime_id
        where n.provider=$2 and n.id<>$3
        and n.published_at>=($4::date-$5::int)::timestamp at time zone 'Europe/Moscow'
        and n.published_at<($4::date+1)::timestamp at time zone 'Europe/Moscow'
        and (x.title_id=$1 or exists(select from catalog.franchise_titles own join catalog.franchise_titles o using(franchise_id)
            where own.title_id=$1 and o.title_id=x.title_id))
        order by n.published_at desc limit $6",
    )
    .bind(title)
    .bind(provider)
    .bind(news)
    .bind(day)
    .bind(RECENT_DAYS)
    .bind(RECENT)
    .fetch_all(conn)
    .await
}

impl Title {
    /// «Волейбол!!» (2014, 25 серий).
    fn part(&self) -> String {
        let size = match (self.kind.as_deref(), self.episodes) {
            (Some("movie"), _) => Some("фильм".to_owned()),
            (_, Some(n)) if n > 1 => Some(format!(
                "{n} {}",
                titles::plural(n.into(), "серия", "серии", "серий")
            )),
            _ => None,
        };
        let facts: Vec<_> = [self.year.map(|y| y.to_string()), size]
            .into_iter()
            .flatten()
            .collect();
        if facts.is_empty() {
            format!("«{}»", self.name)
        } else {
            format!("«{}» ({})", self.name, facts.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::titles::tests::title;

    #[test]
    fn a_part_is_named_with_its_year_and_size() {
        let mut t = title("Волейбол!!");
        assert_eq!(t.part(), "«Волейбол!!» (2011, 12 серий)");
        (t.kind, t.year) = (Some("movie".into()), None);
        assert_eq!(t.part(), "«Волейбол!!» (фильм)");
        (t.kind, t.episodes) = (None, None);
        assert_eq!(t.part(), "«Волейбол!!»");
    }
}
