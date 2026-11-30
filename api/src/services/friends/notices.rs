//! Друзья (воркер): истечение неотвеченных рекомендаций и рассылка уведомлений (`friends.notices` → событие `diary.friend_notice`).
//!
//! Уведомлений два вида: «ваше приглашение принято» и «вам прислали тайтл». Решение принимается в момент отправки, по актуальным данным:
//! * выключатель уведомлений хаба, статус бота (`blocked`/нет чата) и актуальность предмета (связь ещё есть, рекомендация ещё ожидает ответа,
//!   тайтл всё ещё виден по общему предикату) — иначе строка закрывается как `skipped` с причиной;
//! * тихие часы пользователя (в его часовом поясе) **откладывают**: строка остаётся `pending` и уйдёт после их окончания;
//! * уведомление старше недели не отправляется (`stale`): запоздавшее «вам прислали» только путает;
//! * событие и `sent` пишутся одной транзакцией, строка блокируется `skip locked`: событие ровно одно, воркеры не пересекаются.
//!
//! В событии — только имя друга (как он назван у друзей), название тайтла и чат получателя. Содержимого дневников, Telegram-идентификаторов друга
//! и сведений о его ботах нет.

use anyhow::Result;
use serde_json::json;
use sqlx::PgPool;

use crate::services::events::{self, topic};

/// Старше этого срока неотправленное уведомление закрывается без отправки.
const MAX_AGE: &str = "7 days";

#[derive(sqlx::FromRow)]
struct Due {
    id: i64,
    user_id: i64,
    kind: String,
    ref_id: i64,
    chat_id: Option<i64>,
    bot_status: Option<String>,
    notifications_enabled: bool,
    quiet: bool,
    stale: bool,
    language: String,
    timezone: String,
    /// Имя друга: у `invite_accepted` — принявший, у `share_received` — отправитель.
    friend_name: Option<String>,
    /// Предмет ещё актуален (связь существует, рекомендация ждёт ответа и тайтл виден).
    relevant: bool,
    title_id: Option<i64>,
    title_name: Option<String>,
}

/// Отправляет созревшие уведомления. Возвращает число обработанных строк (отправлено, закрыто; отложенные не считаются).
pub async fn emit_due(db: &PgPool, batch: i64) -> Result<usize> {
    let mut tx = db.begin().await?;
    let sql = format!(
        "select n.id, n.user_id, n.kind, n.ref_id,
                ub.chat_id, ub.status as bot_status, coalesce(us.notifications_enabled, true) as notifications_enabled,
                case
                    when us.quiet_from is null or us.quiet_to is null then false
                    when us.quiet_from <= us.quiet_to then l.lt >= us.quiet_from and l.lt < us.quiet_to
                    else l.lt >= us.quiet_from or l.lt < us.quiet_to
                end as quiet,
                n.created_at < now() - interval '{MAX_AGE}' as stale,
                u.language, u.timezone,
                coalesce(nullif(fs.alias, ''), nullif(fu.display_name, ''), 'Без имени') as friend_name,
                case n.kind
                    when 'invite_accepted' then lk.id is not null
                    else sh.id is not null and sh.state = 'pending' and sh.expires_at > now() and t.id is not null
                end as relevant,
                sh.title_id, coalesce(t.name_ru, t.name_orig) as title_name
         from friends.notices n
         join hub.users u on u.id = n.user_id
         left join hub.user_settings us on us.user_id = n.user_id
         left join hub.user_bots ub on ub.user_id = n.user_id and ub.bot_code = 'diary'
         cross join lateral (select (now() at time zone u.timezone)::time as lt) l
         left join friends.links lk on n.kind = 'invite_accepted' and lk.id = n.ref_id and n.user_id in (lk.user_a, lk.user_b)
         left join friends.shares sh on n.kind = 'share_received' and sh.id = n.ref_id and sh.recipient_id = n.user_id
         left join catalog.titles t on t.id = sh.title_id and {visible}
         left join hub.users fu on fu.id = case n.kind
                    when 'invite_accepted' then case when lk.user_a = n.user_id then lk.user_b else lk.user_a end
                    else sh.sender_id end
         left join friends.settings fs on fs.user_id = fu.id
         where n.state = 'pending'
         order by n.id limit $1
         for update of n skip locked",
        visible = visible!("t")
    );
    let due: Vec<Due> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(batch)
        .fetch_all(&mut *tx)
        .await?;
    let mut handled = 0;
    for d in &due {
        let reason = if d.stale {
            Some("stale")
        } else if !d.relevant {
            Some("not_relevant")
        } else if d.chat_id.is_none() || d.bot_status.as_deref() != Some("active") {
            Some("bot_unavailable")
        } else if !d.notifications_enabled {
            Some("notifications_disabled")
        } else if d.quiet {
            continue; // тихие часы: не теряем, отправим после их окончания
        } else {
            None
        };
        handled += 1;
        match reason {
            Some(reason) => {
                sqlx::query(
                    "update friends.notices set state = 'skipped', skip_reason = $2 where id = $1",
                )
                .bind(d.id)
                .bind(reason)
                .execute(&mut *tx)
                .await?;
            }
            None => {
                events::emit(
                    &mut tx,
                    topic::DIARY_FRIEND_NOTICE,
                    Some(d.user_id),
                    json!({
                        "kind": d.kind, "ref_id": d.ref_id, "friend": d.friend_name,
                        "title_id": d.title_id, "title": d.title_name,
                        "chat_id": d.chat_id, "lang": d.language, "tz": d.timezone,
                    }),
                )
                .await?;
                sqlx::query(
                    "update friends.notices set state = 'sent', sent_at = now() where id = $1",
                )
                .bind(d.id)
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(handled)
}
