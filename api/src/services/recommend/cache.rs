//! Рейтинги подбора в памяти процесса. Рейтинг считается по двум тысячам кандидатов и признакам всего каталога, а просят его главная (ради трёх строк),
//! страница подбора и каждое «ещё»: все они режут свои страницы из одного расчёта, а одновременные запросы ждут его вместе. Сбрасывать кеш вручную не
//! надо: в ключ входит отпечаток всего, что человек может изменить сам (тайтлы, статусы и оценки дневника, скрытое). Поставил оценку — ключ другой,
//! подбор свежий; отметил серию — советы те же. Правки каталога видны не позже чем через [`TTL`], кроме скрытых тайтлов: их проверяем при каждой выдаче.

use std::{sync::Arc, time::Duration};

use moka::future::Cache;
use sqlx::PgPool;

use super::{
    browse::{self, Filters, Recommendations},
    ranking::{self, Depth, Ranking},
    rules::Options,
};
use crate::{error::ApiError, services::providers::ProvidersConfig};

const TTL: Duration = Duration::from_secs(3600);
/// Потолок памяти и примерный вес одного места рейтинга (жанры, теги, названия похожих), байт.
const CACHE_BYTES: u64 = 32 * 1024 * 1024;
const PLACE_BYTES: usize = 1024;

#[derive(Clone)]
pub struct RecommendCache(Cache<String, Arc<Ranking>>);

impl Default for RecommendCache {
    fn default() -> Self {
        Self(
            Cache::builder()
                .weigher(|k: &String, v: &Arc<Ranking>| {
                    u32::try_from(k.len() + (v.places.len() + 1) * PLACE_BYTES).unwrap_or(u32::MAX)
                })
                .max_capacity(CACHE_BYTES)
                .time_to_live(TTL)
                .build(),
        )
    }
}

/// Отпечаток того, от чего зависит рейтинг человека. Прогресс и заметки сюда не входят: правила подбора на них не смотрят. Язык и источник названий тоже:
/// карточки собираются при каждой выдаче заново.
async fn fingerprint(db: &PgPool, user_id: i64) -> Result<String, ApiError> {
    Ok(sqlx::query_scalar(
        "select md5(concat_ws('|',
             (select string_agg(concat_ws(':', title_id, status, coalesce(rating, 0)), ',' order by title_id) from diary.entries where user_id = u.id),
             '#', (select string_agg(title_id::text, ',' order by title_id) from diary.recommendation_dismissals where user_id = u.id)))
           from hub.users u where u.id = $1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?)
}

impl RecommendCache {
    /// Страница подбора: из готового рейтинга, если дневник с тех пор не менялся, иначе он считается заново.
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
        browse::validate(filters, limit, offset)?;
        let depth = Depth::of(limit, offset);
        let print = fingerprint(db, user_id).await?;
        let key = format!("{user_id}:{print}:{depth:?}:{opts:?}:{filters:?}");
        let ranking = self
            .0
            .try_get_with_by_ref(&key, async {
                ranking::rank(db, user_id, filters, opts, depth)
                    .await
                    .map(Arc::new)
            })
            .await
            .map_err(shared)?;
        let (page, visible) = browse::page(db, cfg, user_id, &ranking, limit, offset).await?;
        if visible {
            return Ok(page);
        }
        // тайтл скрыли после расчёта: ни скрытое, ни 18+ не должно жить в кеше ни минуты
        let fresh = Arc::new(ranking::rank(db, user_id, filters, opts, depth).await?);
        self.0.insert(key, fresh.clone()).await;
        Ok(browse::page(db, cfg, user_id, &fresh, limit, offset)
            .await?
            .0)
    }
}

/// Ошибка общего расчёта, которого могли ждать несколько запросов. Запрос уже проверен, поэтому здесь остаются только внутренние сбои.
fn shared(err: Arc<ApiError>) -> ApiError {
    Arc::try_unwrap(err)
        .unwrap_or_else(|err| ApiError::internal(anyhow::anyhow!("recommendations: {err:?}")))
}
