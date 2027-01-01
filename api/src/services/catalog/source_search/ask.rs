//! Живой запрос к источнику при промахе кеша: квота, объединение одинаковых запросов, ответ источника и запись в кеш.

use super::*;

/// Один запрос к источнику: что ищем и под каким ключом лежит ответ.
pub(super) struct Ask<'a> {
    pub(super) state: &'a AppState,
    pub(super) user_id: i64,
    pub(super) settings: &'a ProviderSettings,
    pub(super) provider: &'a dyn Provider,
    /// Каталог манги источника, если ищем мангу.
    pub(super) manga: Option<&'a dyn MangaCatalog>,
    pub(super) query: &'a str,
    pub(super) key: &'a str,
    pub(super) page: i64,
    pub(super) limit: i64,
}

/// Почему ответа нет: экран показывает пустую страницу с этим состоянием.
pub(super) struct Refusal {
    pub(super) status: SearchStatus,
    pub(super) retryable: bool,
    pub(super) wait: Option<u64>,
}

impl Ask<'_> {
    /// Найденное и то, пришло ли оно из кеша (его успел заполнить такой же запрос).
    pub(super) async fn run(&self) -> Result<(Cached, bool), Refusal> {
        // квота: только промахи кеша бьют в чужой API
        if let Err(wait) = take_quota(self.state, self.user_id, Quota::Search).await {
            return Err(Refusal {
                status: SearchStatus::RateLimited,
                retryable: true,
                wait: Some(wait),
            });
        }
        // одинаковые одновременные запросы: один идёт в источник, остальные ждут его результат из кеша
        let caching = !self.settings.cache_ttl.is_zero();
        let lock_key = format!("{}:lock", self.key);
        let locked = caching && self.lock(&lock_key).await;
        if caching
            && !locked
            && let Some(found) = self.wait_for_twin().await
        {
            return Ok((found, true));
        }
        let fetched = self.fetch().await;
        if locked {
            let mut conn = self.state.redis.clone();
            let _: Result<(), _> = conn.del::<_, ()>(&lock_key).await;
        }
        match fetched {
            Ok(page) => Ok((self.keep(page).await, false)),
            Err(err) => {
                tracing::warn!(source = self.settings.code, error = %err, "live search failed");
                let (status, retryable, wait) = map_error(&err);
                Err(Refusal {
                    status,
                    retryable,
                    wait,
                })
            }
        }
    }

    async fn lock(&self, lock_key: &str) -> bool {
        let mut conn = self.state.redis.clone();
        redis::cmd("SET")
            .arg(lock_key)
            .arg(1)
            .arg("NX")
            .arg("PX")
            .arg(FLIGHT_LOCK_MS)
            .query_async::<Option<String>>(&mut conn)
            .await
            .ok()
            .flatten()
            .is_some()
    }

    /// Результат такого же запроса, который уже ушёл в источник; `None` — не дождались.
    async fn wait_for_twin(&self) -> Option<Cached> {
        let deadline = tokio::time::Instant::now() + FLIGHT_WAIT;
        while tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(120)).await;
            if let Some(c) = read_cache(self.state, self.key).await {
                return Some(c);
            }
        }
        None
    }

    async fn fetch(&self) -> Result<Page<SourceTitle>, ProviderError> {
        // Источник, который ищет только по японскому названию (Annict), получает его от другого источника (перекрёстный поиск)
        let query = if self.provider.capabilities().search_japanese_only {
            japanese_query(self.state, self.user_id, self.settings.code, self.query).await
        } else {
            self.query.to_string()
        };
        let (nth, size) = (self.page as u32, self.limit as u32);
        match self.manga {
            Some(m) => m.search_manga(Call::api(), &query, nth, size).await,
            None => {
                self.provider
                    .search_page(Call::api(), &query, nth, size)
                    .await
            }
        }
    }

    /// Проверяет 18+ и кладёт в кеш страницу и каждую запись отдельно: карточка и добавление не ходят в источник, пока кеш жив.
    async fn keep(&self, page: Page<SourceTitle>) -> Cached {
        let (state, settings) = (self.state, self.settings);
        let Page {
            mut items,
            has_more,
            bad,
        } = page;
        let checked = self.manga.is_some() || verify_adult(state, &mut items).await;
        if !bad.is_empty() {
            // Запись, которую не удалось разобрать, пропускаем; в карантин живой поиск не пишет (каталог не пополняется).
            tracing::warn!(
                source = settings.code,
                bad = bad.len(),
                "live search: records skipped (cannot parse)"
            );
        }
        let c = Cached { items, has_more };
        if !settings.cache_ttl.is_zero()
            && let Ok(raw) = serde_json::to_string(&c)
        {
            let mut conn = state.redis.clone();
            let _: Result<(), _> = conn
                .set_ex::<_, _, ()>(self.key, raw, lifetime(settings, checked).as_secs().max(1))
                .await;
            for t in &c.items {
                cache_record(state, settings, t, checked).await;
            }
        }
        c
    }
}
