//! Советы маскотов и то, чему человек последовал: основа наград «Любимец маскота» (`docs/stories.md`).
//!
//! Совет — это пост канала в рубрике, которая советует ([`EditorialRubric::recommending`]), или тайтл из ответа в чате сайта. Мы не знаем, кто читал пост,
//! поэтому судим по времени: просмотр начат после совета и не слишком поздно. Засчитывается первый просмотр до конца.
use anime_mascots::Mascot;
use sqlx::PgPool;

use super::editorial::EditorialRubric;
use crate::error::ApiError;

/// Сколько дней после совета начало просмотра считается его заслугой. Личный совет помнят дольше, чем пост в ленте.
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

/// Чему человек последовал. Тайтл засчитывается одному маскоту: личный совет важнее поста, среди равных — последний до начала просмотра.
///
/// Не считается: досмотренное раньше совета (даже если запись удалили и завели заново) и отмеченное быстрее, чем это можно посмотреть
/// на двойной скорости, — так отсекаем «давно видел» и отметки ради награды.
pub async fn followed(db: &PgPool, user_id: i64) -> Result<Followed, ApiError> {
    let rows: Vec<(String, i64)> = sqlx::query_as(concat!(
        "with advice as (
             select title_id, mascot, recommended_at as at, true as personal, make_interval(days => $3) as term
               from diary.mascot_picks where user_id = $1
             union all
             select i.title_id, v.author, c.posted_at, false, make_interval(days => $4)
               from hub.editorial_items i
               join hub.editorial_versions v on v.id = i.post_id and v.state = 'published'
               join hub.channel_posts c on c.post_id = i.post_id and c.message_id = v.message_id
              where i.rubric = any($2)
         ), watched as (
             select e.title_id, coalesce(e.started_at, e.created_at) as begun, e.finished_at,
                    greatest(coalesce(t.episodes_total, 1), 1) * coalesce(t.duration_min, 24) * interval '30 seconds' as shortest
               from diary.entries e join catalog.titles t on t.id = e.title_id and ", visible!("t"), "
              where e.user_id = $1 and e.status = 'completed' and e.finished_at is not null and t.media_type = 'anime'
         ), credited as (
             select distinct on (w.title_id) w.title_id, a.mascot
               from watched w join advice a using (title_id)
              where w.begun > a.at and w.begun <= a.at + a.term
                and w.finished_at >= case when a.personal then a.at else w.begun end + w.shortest
                and not exists (select from diary.events ev where ev.user_id = $1 and ev.title_id = w.title_id and ev.created_at <= a.at
                                  and ((ev.kind = 'added' and ev.payload->>'status' = 'completed')
                                    or (ev.kind = 'status' and ev.payload->>'to' = 'completed')))
              order by w.title_id, a.personal desc, a.at desc
         )
         select mascot, count(*) from credited group by mascot"
    ))
    .bind(user_id)
    .bind(EditorialRubric::recommending())
    .bind(CHAT_DAYS)
    .bind(CHANNEL_DAYS)
    .fetch_all(db)
    .await?;
    let mut out = Followed::default();
    for (name, n) in rows {
        // канал хранит имя автора («Ая»), чат — ключ («aya»)
        let mascot = Mascot::from_name(&name).or(Mascot::ALL.into_iter().find(|m| m.key() == name));
        if let Some(m) = mascot {
            out.add(m, n);
        }
    }
    Ok(out)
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
