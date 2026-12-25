//! Советы маскотов и то, чему человек последовал: основа наград «Любимец маскота» (`docs/stories.md`).
//!
//! Совет — это пост канала в рубрике, которая советует ([`EditorialRubric::recommending`]), или тайтл из ответа в чате сайта. Мы не знаем, кто читал пост,
//! поэтому судим по времени: тайтл добавлен или начат после совета и не слишком поздно. Наградам засчитывается первый просмотр до конца.
use anime_mascots::Mascot;
use sqlx::{PgConnection, PgPool};
use std::collections::HashMap;

use super::editorial::EditorialRubric;
use crate::error::ApiError;

/// Сколько дней после совета добавленное или начатое считается его заслугой. Личный совет помнят дольше, чем пост в ленте.
const CHAT_DAYS: i32 = 90;
const CHANNEL_DAYS: i32 = 30;

/// Сколько советов каждого маскота человек досмотрел; порядок — `Mascot::ALL`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Followed([i64; 4]);

impl Followed {
    /// Счёт одного маскота, а без маскота — наименьший из четырёх: награда «за всех» ждёт самого обделённого.
    pub fn of(&self, mascot: Option<Mascot>) -> i64 {
        Mascot::ALL
            .iter()
            .zip(self.0)
            .filter(|(m, _)| mascot.is_none_or(|x| x == **m))
            .map(|(_, n)| n)
            .min()
            .unwrap_or(0)
    }

    fn add(&mut self, mascot: Mascot, n: i64) {
        if let Some(i) = Mascot::ALL.iter().position(|m| *m == mascot) {
            self.0[i] += n;
        }
    }
}

/// Запоминает тайтлы, которые маскот посоветовал в чате. Начатое и досмотренное пропускаем: это уже не его заслуга.
pub async fn remember(
    db: &PgPool,
    user_id: i64,
    mascot: Mascot,
    titles: &[i64],
) -> Result<(), ApiError> {
    if titles.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "insert into diary.mascot_picks (user_id, title_id, mascot)
         select $1, t, $2 from unnest($3::bigint[]) t
          where not exists (select from diary.entries e where e.user_id = $1 and e.title_id = t and e.status <> 'planned')
         on conflict (user_id, title_id, mascot) do update set recommended_at = now()",
    )
    .bind(user_id)
    .bind(mascot.key())
    .bind(titles)
    .execute(db)
    .await?;
    Ok(())
}

/// Запись дневника, которая появилась по совету.
#[derive(sqlx::FromRow)]
struct Credit {
    title_id: i64,
    /// Имя («Ая») из канала или ключ («aya») из чата.
    mascot: String,
    completed: bool,
}

impl Credit {
    fn mascot(&self) -> Option<Mascot> {
        Mascot::from_name(&self.mascot)
            .or_else(|| Mascot::ALL.into_iter().find(|m| m.key() == self.mascot))
    }
}

/// Кто посоветовал то, что есть в дневнике: одно правило на награды и на подпись «Посоветовала Ая». `titles` — только эти тайтлы, `None` — все.
///
/// Тайтл засчитывается одному маскоту: личный совет важнее поста, среди равных — последний до начала просмотра. Совет действует, если после него,
/// но не позже срока, человек начал смотреть или добавил тайтл в дневник; запланированное раньше личный совет тоже подхватывает.
///
/// Не считается: досмотренное раньше совета (даже если запись удалили и завели заново) и отмеченное быстрее, чем это можно посмотреть
/// на двойной скорости, — так отсекаем «давно видел» и отметки ради награды.
async fn credits(
    conn: &mut PgConnection,
    user_id: i64,
    titles: Option<&[i64]>,
) -> Result<Vec<Credit>, ApiError> {
    Ok(sqlx::query_as(concat!(
        "with advice as (
             select title_id, mascot, recommended_at as at, true as personal, make_interval(days => $3) as term
               from diary.mascot_picks where user_id = $1
             union all
             select i.title_id, v.author, c.posted_at, false, make_interval(days => $4)
               from hub.editorial_items i
               join hub.editorial_versions v on v.id = i.post_id and v.state = 'published'
               join hub.channel_posts c on c.post_id = i.post_id and c.message_id = v.message_id
              where i.rubric = any($2)
         ), mine as (
             select e.title_id, e.status, e.created_at as added, e.finished_at,
                    case when e.status <> 'planned' then coalesce(e.started_at, e.created_at) end as begun,
                    case t.media_type when 'manga' then greatest(coalesce(t.chapters_total, 1) - e.known_chapters, 1) * interval '1 minute'
                         else greatest(coalesce(t.episodes_total, 1), 1) * coalesce(t.duration_min, 24) * interval '30 seconds' end as shortest
               from diary.entries e join catalog.titles t on t.id = e.title_id and ", visible_any!("t"), "
              where e.user_id = $1 and ($5::bigint[] is null or e.title_id = any($5))
         )
         select distinct on (m.title_id) m.title_id, a.mascot, m.status = 'completed' as completed
           from mine m join advice a using (title_id)
          where (m.begun is null or m.begun > a.at)
            and ((m.added > a.at and m.added <= a.at + a.term)
              or m.begun <= a.at + a.term
              or (m.begun is null and a.personal and now() <= a.at + a.term))
            and (m.status <> 'completed'
              or m.finished_at >= case when a.personal then a.at else m.begun end + m.shortest)
            and not exists (select from diary.events ev where ev.user_id = $1 and ev.title_id = m.title_id and ev.created_at <= a.at
                              and ((ev.kind = 'added' and ev.payload->>'status' = 'completed')
                                or (ev.kind = 'status' and ev.payload->>'to' = 'completed')))
          order by m.title_id, a.personal desc, a.at desc"
    ))
    .bind(user_id)
    .bind(EditorialRubric::recommending())
    .bind(CHAT_DAYS)
    .bind(CHANNEL_DAYS)
    .bind(titles)
    .fetch_all(conn)
    .await?)
}

/// Сколько советов человек досмотрел: для наград.
pub async fn followed(db: &PgPool, user_id: i64) -> Result<Followed, ApiError> {
    let mut out = Followed::default();
    for credit in credits(&mut *db.acquire().await?, user_id, None).await? {
        if let Some(m) = credit.mascot().filter(|_| credit.completed) {
            out.add(m, 1);
        }
    }
    Ok(out)
}

/// Кто посоветовал эти тайтлы дневника: для подписи у записи.
pub async fn advisers(
    conn: &mut PgConnection,
    user_id: i64,
    titles: &[i64],
) -> Result<HashMap<i64, Mascot>, ApiError> {
    if titles.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(credits(conn, user_id, Some(titles))
        .await?
        .into_iter()
        .filter_map(|c| Some((c.title_id, c.mascot()?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_award_for_everyone_waits_for_the_least_followed() {
        let mut f = Followed::default();
        for (m, n) in Mascot::ALL.into_iter().zip([5, 2, 7, 3]) {
            f.add(m, n);
        }
        assert_eq!(f.of(Some(Mascot::ALL[2])), 7);
        assert_eq!(f.of(None), 2);
        assert_eq!(Followed::default().of(None), 0);
    }
}
