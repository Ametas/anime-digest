//! Готовые страницы подбора в памяти процесса. Подбор считается по двум тысячам кандидатов и признакам всего каталога, а главная ради трёх строк
//! просит его при каждой загрузке. Сбрасывать кеш вручную не надо: в ключ входит отпечаток всего, что человек может изменить сам (тайтлы, статусы
//! и оценки дневника, скрытое, источник названий). Поставил оценку — ключ другой, подбор свежий; отметил серию — советы те же.
//! Правки каталога видны не позже чем через [`TTL`], кроме скрытых тайтлов: их проверяем при каждой выдаче.

use std::{sync::Arc, time::Duration};

use moka::future::Cache;
use sqlx::PgPool;

use super::{
    browse::{self, Filters, Recommendations},
    rules::Options,
};
use crate::{error::ApiError, services::providers::ProvidersConfig};

const TTL: Duration = Duration::from_secs(3600);
/// Потолок памяти и примерный вес одной карточки (названия, теги, сюжет), байт.
const CACHE_BYTES: u64 = 32 * 1024 * 1024;
const ITEM_BYTES: usize = 2 * 1024;

#[derive(Clone)]
pub struct RecommendCache(Cache<String, Arc<Recommendations>>);

impl Default for RecommendCache {
    fn default() -> Self {
        Self(
            Cache::builder()
                .weigher(|k: &String, v: &Arc<Recommendations>| {
                    u32::try_from(k.len() + (v.items.len() + 1) * ITEM_BYTES).unwrap_or(u32::MAX)
                })
                .max_capacity(CACHE_BYTES)
                .time_to_live(TTL)
                .build(),
        )
    }
}

/// Отпечаток того, от чего зависит подбор человека. Прогресс и заметки сюда не входят: правила подбора на них не смотрят.
async fn fingerprint(db: &PgPool, user_id: i64) -> Result<String, ApiError> {
    Ok(sqlx::query_scalar(
        "select md5(concat_ws('|',
             (select string_agg(concat_ws(':', title_id, status, coalesce(rating, 0)), ',' order by title_id) from diary.entries where user_id = u.id),
             '#', (select string_agg(title_id::text, ',' order by title_id) from diary.recommendation_dismissals where user_id = u.id),
             '#', (select string_agg(concat_ws(':', title_id, source), ',' order by title_id) from diary.title_source_prefs where user_id = u.id),
             '#', (select preferred_source from diary.settings where user_id = u.id), '#', u.language))
           from hub.users u where u.id = $1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?)
}

/// Все ли показанные тайтлы по-прежнему видимы: скрытое и 18+ не должно жить в кеше ни минуты.
async fn still_visible(db: &PgPool, page: &Recommendations) -> Result<bool, ApiError> {
    let mut ids: Vec<i64> = page
        .items
        .iter()
        .flat_map(|i| std::iter::once(i.title.id).chain(i.after.as_ref().map(|t| t.id)))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let visible: i64 = sqlx::query_scalar(concat!(
        "select count(*) from catalog.titles t where t.id = any($1) and ",
        visible_any!("t")
    ))
    .bind(&ids)
    .fetch_one(db)
    .await?;
    Ok(visible == ids.len() as i64)
}

impl RecommendCache {
    /// Страница подбора: из кеша, если дневник с тех пор не менялся, иначе считается заново.
    #[allow(clippy::too_many_arguments)]
    pub async fn page(
        &self,
        db: &PgPool,
        cfg: &ProvidersConfig,
        user_id: i64,
        filters: &Filters,
        opts: &Options,
        limit: i64,
        offset: i64,
    ) -> Result<Recommendations, ApiError> {
        let print = fingerprint(db, user_id).await?;
        let key = format!("{user_id}:{print}:{limit}:{offset}:{opts:?}:{filters:?}");
        if let Some(hit) = self.0.get(&key).await
            && still_visible(db, &hit).await?
        {
            return Ok(hit.as_ref().clone());
        }
        let page = browse::recommend(db, cfg, user_id, filters, opts, limit, offset).await?;
        self.0.insert(key, Arc::new(page.clone())).await;
        Ok(page)
    }
}
