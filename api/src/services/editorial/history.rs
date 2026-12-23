//! История канала: версии выпусков одной рубрики или всех сразу вместе с утренним дайджестом.
use super::*;
use crate::services::{
    channel_reaction::{Reaction, ReactionVerdict},
    editorial_flow,
};

#[derive(Serialize, ToSchema, FromRow)]
pub struct EditorialPost {
    /// Пусто — утренний дайджест: у него свои таблица, настройки и нумерация.
    pub rubric: Option<EditorialRubric>,
    pub id: i64,
    pub revision: i32,
    pub day: NaiveDate,
    pub test: bool,
    pub author: String,
    pub caption: String,
    pub state: EditorialState,
    pub created_at: DateTime<Utc>,
    /// Текст написала модель, а не шаблон.
    pub generated: bool,
    /// Модель, которой поручен текст; пусто — без модели или неизвестна.
    pub model: Option<String>,
    /// Сколько секунд идёт подготовка; пусто — не готовится.
    pub elapsed: Option<i32>,
    /// Версию ещё можно убрать из очереди.
    #[sqlx(skip)]
    pub removable: bool,
    /// Выпуск ждёт решения: его можно опубликовать сразу.
    #[sqlx(skip)]
    pub publishable: bool,
    pub message_id: Option<i32>,
    /// Реакция другого маскота под постом.
    #[sqlx(json(nullable))]
    pub reaction: Option<Reaction>,
    /// Почему реакция есть или её нет.
    #[sqlx(json(nullable))]
    pub verdict: Option<ReactionVerdict>,
    /// Пост есть в канале, и его можно оттуда удалить.
    #[sqlx(skip)]
    pub deletable: bool,
    /// Поста в канале больше нет.
    pub deleted: bool,
    /// Удаление из админки: `asked` — ждёт бота, `refused` — Telegram не разрешил.
    pub removal: Option<String>,
    /// Почему версия не вышла: `preparation`, `delivery`, `facts`, `unconfirmed`, `expired`, `voice`, `withdrawn`.
    pub reason: Option<String>,
}

// Свой пост без пересказа модели не отдаётся, поэтому модели у него нет.
macro_rules! versions {
    () => {
        "select p.rubric,v.id,v.revision,p.day,p.channel is null as test,v.author,v.caption,v.state,v.created_at,v.generated,
        case when p.facts->>'voice'='false' then null else v.model end as model,
        case when v.state='preparing' then greatest(0,extract(epoch from now()-v.started_at))::int end as elapsed,
        v.message_id,c.deleted_at is not null as deleted,c.removal,v.reason,v.reaction,v.reaction_verdict as verdict
        from hub.editorial_versions v join hub.editorial_posts p using(id)
        left join hub.channel_posts c on c.channel=p.channel and c.message_id=v.message_id"
    };
}

// Закреп и правка расписания — подробности уже вышедшего дайджеста, в общей истории это «опубликован».
macro_rules! digests {
    () => {
        "select null::text,d.id,d.revision::int,d.day,d.channel is null,d.author,d.caption,
        case when d.state in ('pin','pinning','unpin','unpinning','editing','edit_ready') then 'published' else d.state end,
        coalesce(d.finished_at,d.started_at,d.checked_at),d.remark is not null,null::text,
        case when d.state='preparing' then greatest(0,extract(epoch from now()-d.started_at))::int end,
        d.message_id,c.deleted_at is not null,c.removal,null::text,d.reaction,d.reaction_verdict
        from hub.channel_digest d left join hub.channel_posts c on c.channel=d.channel and c.message_id=d.message_id"
    };
}

/// Что с версией можно сделать из админки.
fn actions(mut posts: Vec<EditorialPost>) -> Vec<EditorialPost> {
    for p in &mut posts {
        p.deletable = !p.test
            && p.message_id.is_some()
            && p.state == EditorialState::Published
            && !p.deleted
            && p.removal.as_deref() != Some("asked");
        // дайджест обновляется сам и убирается отклонением в чате модерации
        p.removable = p.rubric.is_some() && editorial_flow::withdrawable(p.state);
        p.publishable = p.rubric.is_some()
            && editorial_flow::decision(p.state, "publish", "", p.test).is_some();
    }
    posts
}

/// Последние сто версий рубрики.
pub(super) async fn of_rubric(
    db: &PgPool,
    rubric: EditorialRubric,
) -> Result<Vec<EditorialPost>, sqlx::Error> {
    let posts = sqlx::query_as(concat!(
        versions!(),
        " where p.rubric=$1 order by v.created_at desc,v.id desc,v.revision desc limit 100"
    ))
    .bind(rubric)
    .fetch_all(db)
    .await?;
    Ok(actions(posts))
}

/// Последние двести версий всего канала.
pub async fn whole_history(db: &PgPool) -> Result<Vec<EditorialPost>, ApiError> {
    let posts = sqlx::query_as(concat!(
        "with whole as (",
        versions!(),
        " union all ",
        digests!(),
        ") select * from whole order by created_at desc,id desc,revision desc limit 200"
    ))
    .fetch_all(db)
    .await?;
    Ok(actions(posts))
}
