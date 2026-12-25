use super::*;

/// Сколько ждём результат параллельного такого же запроса, прежде чем спросить источник самим.
pub(super) const FLIGHT_WAIT: Duration = Duration::from_secs(3);

pub(super) const FLIGHT_LOCK_MS: u64 = 8_000;

#[derive(Serialize, Deserialize)]
pub(super) struct Cached {
    pub(super) items: Vec<SourceTitle>,
    pub(super) has_more: bool,
}

pub(super) fn cache_key(prefix: &str, source: &str, norm: &str, page: i64, limit: i64) -> String {
    let digest = Sha256::digest(norm.as_bytes());
    let hash: String = digest.iter().take(12).map(|b| format!("{b:02x}")).collect();
    format!("{prefix}srcsearch:{source}:{limit}:{page}:{hash}")
}

pub(super) async fn read_cache(state: &AppState, key: &str) -> Option<Cached> {
    let mut conn = state.redis.clone();
    let raw: Option<String> = conn.get(key).await.ok().flatten();
    raw.and_then(|r| serde_json::from_str(&r).ok())
}

/// Чей бюджет тратит запрос пользователя. Бюджеты раздельные: добавление тайтлов не съедает поиск, поиск не съедает добавление.
#[derive(Clone, Copy)]
pub(in super::super) enum Quota {
    /// Поиск по источнику (только промахи кеша).
    Search,
    /// Справочные запросы: запись тайтла при добавлении, состав франшизы, источник тайтла.
    Lookup,
}

/// Квота живых запросов пользователя в минуту: атомарный счётчик с окном. `Err(секунды)` — квота исчерпана.
pub(in super::super) async fn take_quota(
    state: &AppState,
    user_id: i64,
    quota: Quota,
) -> Result<(), u64> {
    let cfg = state.providers.config();
    let (limit, name) = match quota {
        Quota::Search => (cfg.search_quota_per_min, "search"),
        Quota::Lookup => (cfg.lookup_quota_per_min, "lookup"),
    };
    const SCRIPT: &str = "local n = redis.call('INCR', KEYS[1])
        if n == 1 then redis.call('EXPIRE', KEYS[1], tonumber(ARGV[1])) end
        return {n, redis.call('TTL', KEYS[1])}";
    let key = format!("{}srcquota:{name}:{user_id}", state.config.rate.prefix);
    let mut conn = state.redis.clone();
    let res: Result<(i64, i64), _> = redis::Script::new(SCRIPT)
        .key(&key)
        .arg(60)
        .invoke_async(&mut conn)
        .await;
    match res {
        Ok((n, ttl)) if n > i64::from(limit) => Err(ttl.max(1) as u64),
        // Redis недоступен: квота не должна ронять поиск, лимитер источника всё равно защищает чужой API.
        _ => Ok(()),
    }
}

/// Номера аниме и манги у источника пересекаются, поэтому манга лежит под своим ключом.
pub(super) fn record_key(
    prefix: &str,
    media: MediaType,
    source: &str,
    external_id: &str,
) -> String {
    match media {
        MediaType::Anime => format!("{prefix}srcrec:{source}:{external_id}"),
        MediaType::Manga => format!("{prefix}srcrec:manga:{source}:{external_id}"),
    }
}

pub(in super::super) async fn cache_record(
    state: &AppState,
    settings: &ProviderSettings,
    t: &SourceTitle,
) {
    if settings.cache_ttl.is_zero() {
        return;
    }
    if let Ok(raw) = serde_json::to_string(t) {
        let mut conn = state.redis.clone();
        let key = record_key(
            &state.config.rate.prefix,
            t.media,
            settings.code,
            &t.external_id,
        );
        let _: Result<(), _> = conn
            .set_ex::<_, _, ()>(&key, raw, settings.cache_ttl.as_secs().max(1))
            .await;
    }
}
