//! Точечная дозагрузка по уже известным связям. Сеть не держит транзакцию.
use super::*;
use crate::services::providers::ScheduleKind;
use chrono::{Duration, Utc};

#[derive(sqlx::FromRow)]
struct Release {
    id: i64,
    title_id: i64,
    external_id: String,
    episodes_total: i32,
}

// Сначала недавние финалы. Для старых сезонов нужен хотя бы один сигнал
// в пределах хранения расписания, иначе нечего догружать.
async fn claim(db: &PgPool, provider: &str) -> Result<Option<Release>> {
    Ok(sqlx::query_as(concat!(
        "with candidate as (
          select x.id,t.episodes_total
          from catalog.title_external_ids x join catalog.titles t on t.id=x.title_id
          left join lateral (
            select max(e.at) filter(where e.episode=t.episodes_total) as finale,
                   count(distinct e.episode) filter(where e.kind='dub_ru' and e.provider=x.provider
                     and e.episode between 1 and t.episodes_total and e.episode=trunc(e.episode)) as dubbed,
                   max(e.at) as latest
            from catalog.schedule_events e where e.title_id=t.id and e.kind in ('air_jp','dub_ru')
              and e.at between now()-interval '400 days' and now()
          ) s on true
          where x.provider=$1 and x.media_type='anime' and t.media_type='anime'
            and (x.dub_history_after is null or x.dub_history_after<=now())
            and t.release_status='released' and t.episodes_total between 2 and 99999
            and (t.aired_on is null or t.aired_on>=current_date-400 or s.latest is not null)
            and s.dubbed<t.episodes_total and ", visible!("t"), "
          order by coalesce(s.finale>=now()-interval '7 days',false) desc,
                   x.dub_history_after nulls first, s.finale desc nulls last, t.aired_on desc nulls last,x.id
          limit 1 for update of x skip locked
        )
        update catalog.title_external_ids x set dub_history_after=now()+interval '15 minutes'
        from candidate c where c.id=x.id returning x.id,x.title_id,x.external_id,c.episodes_total"
    ))
    .bind(provider)
    .fetch_optional(db)
    .await?)
}

/// За проход один релиз каждого включённого источника русской озвучки.
pub async fn sync_dub_history(db: &PgPool, reg: &Registry) -> Result<usize> {
    let mut total = 0;
    for provider in reg.with(|c| c.schedule_ru_dub) {
        let code = provider.code();
        let Some(r) = claim(db, code).await? else {
            continue;
        };
        let mut events = match provider.dub_history(Call::worker(), &r.external_id).await {
            Ok(events) => events,
            Err(ProviderError::NotFound) => Vec::new(),
            Err(err) => {
                stop(code, "catalog_dub_history", &err);
                continue;
            }
        };
        let now = Utc::now();
        events.retain(|e| {
            e.provider == code
                && e.external_id == r.external_id
                && e.kind == ScheduleKind::DubRu
                && e.episode.fract() == 0.0
                && (1.0..=f64::from(r.episodes_total)).contains(&e.episode)
                && e.at <= now
                && e.at >= now - Duration::days(400)
        });
        let mut tx = db.begin().await?;
        // Администратор мог изменить связь или видимость во время запроса.
        let current = sqlx::query_scalar::<_, i64>(concat!(
            "select x.id from catalog.title_external_ids x join catalog.titles t on t.id=x.title_id
            where x.id=$1 and x.title_id=$2 and x.external_id=$3 and x.provider=$4
              and t.release_status='released' and t.episodes_total=$5 and ",
            visible!("t"),
            " for update of t,x"
        ))
        .bind(r.id)
        .bind(r.title_id)
        .bind(&r.external_id)
        .bind(code)
        .bind(r.episodes_total)
        .fetch_optional(&mut *tx)
        .await?;
        if current.is_some() {
            total += ingest::insert_dub_history(&mut tx, r.title_id, &events).await? as usize;
            sqlx::query("update catalog.title_external_ids set dub_history_after=now()+interval '1 day' where id=$1")
                .bind(r.id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
    }
    Ok(total)
}
