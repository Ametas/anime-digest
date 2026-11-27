//! Мок Shikimori: настоящий HTTP-сервер на локальном порту (реальной сети в тестах нет).
//! Повторяет формы ответов, снятые с живого API: список без деталей, `episodes: 0` у идущих, `score` строкой,
//! 404 для неизвестного ника, `censored=true` отсекает 18+. Записывает запросы и умеет ломаться по команде.
#![allow(dead_code)]

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};

const ADULT_GENRES: [i64; 9] = [12, 59, 61, 539, 540, 33, 65, 34, 75];

#[derive(Clone, Debug)]
pub struct Fixture {
    pub id: i64,
    pub name: String,
    pub russian: Option<String>,
    pub status: String,
    pub episodes: i64,
    pub episodes_aired: i64,
    pub kind: String,
    pub rating: String,
    pub genres: Vec<(i64, String, String)>,
    pub synonyms: Vec<String>,
    pub members: i64,
    pub duration: i64,
    pub next_episode_at: Option<String>,
    pub aired_on: String,
    pub score: String,
}

impl Fixture {
    pub fn new(id: i64, name: &str, russian: &str, status: &str) -> Self {
        Self {
            id,
            name: name.into(),
            russian: Some(russian.into()),
            status: status.into(),
            episodes: 12,
            episodes_aired: if status == "released" { 12 } else { 0 },
            kind: "tv".into(),
            rating: "pg_13".into(),
            genres: vec![(1, "Action".into(), "Экшен".into())],
            synonyms: vec![],
            members: 100,
            duration: 24,
            next_episode_at: None,
            aired_on: "2020-04-01".into(),
            score: "7.50".into(),
        }
    }
    pub fn episodes(mut self, total: i64, aired: i64) -> Self {
        self.episodes = total;
        self.episodes_aired = aired;
        self
    }
    pub fn rating(mut self, r: &str) -> Self {
        self.rating = r.into();
        self
    }
    pub fn genre(mut self, id: i64, name: &str, ru: &str) -> Self {
        self.genres.push((id, name.into(), ru.into()));
        self
    }
    pub fn synonym(mut self, s: &str) -> Self {
        self.synonyms.push(s.into());
        self
    }
    pub fn members(mut self, m: i64) -> Self {
        self.members = m;
        self
    }
    pub fn next_episode(mut self, at: &str) -> Self {
        self.next_episode_at = Some(at.into());
        self
    }
    pub fn adult(&self) -> bool {
        self.rating == "rx"
            || self
                .genres
                .iter()
                .any(|(id, _, _)| ADULT_GENRES.contains(id))
    }

    pub fn list_json(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "russian": self.russian,
            "image": {"original": format!("/system/animes/original/{}.jpg?1", self.id),
                      "preview": format!("/system/animes/preview/{}.jpg?1", self.id)},
            "url": format!("/animes/{}", self.id), "kind": self.kind, "score": self.score,
            "status": self.status, "episodes": self.episodes, "episodes_aired": self.episodes_aired,
            "aired_on": self.aired_on, "released_on": null
        })
    }

    pub fn detail_json(&self) -> Value {
        let mut v = self.list_json();
        let o = v.as_object_mut().unwrap();
        o.insert("english".into(), json!([self.name]));
        o.insert("japanese".into(), json!([]));
        o.insert("synonyms".into(), json!(self.synonyms));
        o.insert("rating".into(), json!(self.rating));
        o.insert("duration".into(), json!(self.duration));
        o.insert("description".into(), json!("[b]Описание[/b] тайтла"));
        o.insert("next_episode_at".into(), json!(self.next_episode_at));
        o.insert("myanimelist_id".into(), json!(self.id));
        o.insert(
            "genres".into(),
            json!(
                self.genres
                    .iter()
                    .map(|(id, n, r)| json!({"id": id, "name": n, "russian": r, "kind": "genre"}))
                    .collect::<Vec<_>>()
            ),
        );
        o.insert(
            "rates_statuses_stats".into(),
            json!([{"name": "Смотрю", "value": self.members}]),
        );
        v
    }
}

#[derive(Clone, Debug)]
pub struct RateFixture {
    pub anime_id: i64,
    pub status: String,
    pub score: i64,
    pub episodes: i64,
    pub text: Option<String>,
}

impl RateFixture {
    pub fn new(anime_id: i64, status: &str, score: i64, episodes: i64) -> Self {
        Self {
            anime_id,
            status: status.into(),
            score,
            episodes,
            text: None,
        }
    }

    pub fn note(mut self, text: &str) -> Self {
        self.text = Some(text.into());
        self
    }
}

#[derive(Clone, Debug)]
pub struct MockUser {
    pub id: i64,
    pub rates: Vec<RateFixture>,
    /// Список закрыт: 403 с JSON.
    pub private: bool,
}

#[derive(Clone, Debug)]
pub struct Req {
    pub path: String,
    pub query: HashMap<String, String>,
    pub user_agent: Option<String>,
    pub at: Instant,
}

#[derive(Default)]
pub struct MockState {
    pub animes: HashMap<i64, Fixture>,
    pub users: HashMap<String, MockUser>,
    pub requests: Vec<Req>,
    /// Ближайшие N ответов подменяются ошибкой: (осталось, статус, Retry-After).
    pub fail: Option<(usize, u16, Option<u64>)>,
    pub delay: Option<Duration>,
    /// Имитация утечки: список отдаёт 18+ даже при `censored=true` (нашу защиту по деталям это не должно обойти).
    pub ignore_censored: bool,
    /// Сколько ответов 5xx на детали конкретного тайтла (по id) ещё осталось.
    pub detail_fail: HashMap<i64, usize>,
}

#[derive(Clone)]
pub struct MockShiki {
    pub url: String,
    pub state: Arc<Mutex<MockState>>,
}

type Shared = Arc<Mutex<MockState>>;

fn record(state: &Shared, path: &str, q: &HashMap<String, String>, h: &HeaderMap) {
    state.lock().unwrap().requests.push(Req {
        path: path.to_string(),
        query: q.clone(),
        user_agent: h
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string),
        at: Instant::now(),
    });
}

/// Общая «поломка по команде»: возвращает готовый ответ, если пора ломаться.
async fn maybe_fail(state: &Shared) -> Option<Response> {
    let delay = state.lock().unwrap().delay;
    if let Some(d) = delay {
        tokio::time::sleep(d).await;
    }
    let mut st = state.lock().unwrap();
    if let Some((left, status, retry_after)) = st.fail.as_mut()
        && *left > 0
    {
        *left -= 1;
        let (status, retry_after) = (*status, *retry_after);
        if *left == 0 {
            st.fail = None;
        }
        let mut resp = (
            StatusCode::from_u16(status).unwrap(),
            [("content-type", "application/json")],
            json!({"message": "mock failure", "code": status}).to_string(),
        )
            .into_response();
        if let Some(secs) = retry_after {
            resp.headers_mut()
                .insert("retry-after", secs.to_string().parse().unwrap());
        }
        return Some(resp);
    }
    None
}

fn csv(q: &HashMap<String, String>, key: &str) -> Option<Vec<String>> {
    q.get(key)
        .map(|v| v.split(',').map(str::to_string).collect())
}

async fn list(
    State(state): State<Shared>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    record(&state, "/api/animes", &q, &headers);
    if let Some(r) = maybe_fail(&state).await {
        return r;
    }
    let st = state.lock().unwrap();
    let statuses = csv(&q, "status");
    let search = q.get("search").map(|s| s.to_lowercase());
    let censored = q.get("censored").map(|v| v == "true").unwrap_or(true);
    let mut items: Vec<&Fixture> = st
        .animes
        .values()
        .filter(|a| statuses.as_ref().is_none_or(|s| s.contains(&a.status)))
        .filter(|a| {
            search.as_ref().is_none_or(|s| {
                a.name.to_lowercase().contains(s)
                    || a.russian
                        .as_deref()
                        .is_some_and(|r| r.to_lowercase().contains(s))
            })
        })
        .filter(|a| !(censored && !st.ignore_censored && a.adult()))
        .collect();
    if q.get("order").map(String::as_str) == Some("popularity") {
        items.sort_by_key(|a| (std::cmp::Reverse(a.members), a.id));
    } else {
        items.sort_by_key(|a| a.id);
    }
    let page: usize = q.get("page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let limit: usize = q.get("limit").and_then(|p| p.parse().ok()).unwrap_or(50);
    let out: Vec<Value> = items
        .into_iter()
        .skip((page - 1) * limit)
        .take(limit)
        .map(Fixture::list_json)
        .collect();
    Json(out).into_response()
}

async fn detail(
    State(state): State<Shared>,
    Path(id): Path<i64>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    record(&state, &format!("/api/animes/{id}"), &q, &headers);
    if let Some(r) = maybe_fail(&state).await {
        return r;
    }
    let mut st = state.lock().unwrap();
    if let Some(left) = st.detail_fail.get_mut(&id)
        && *left > 0
    {
        *left -= 1;
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            [("content-type", "application/json")],
            "{}".to_string(),
        )
            .into_response();
    }
    match st.animes.get(&id) {
        Some(a) => Json(a.detail_json()).into_response(),
        None => not_found(),
    }
}

fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        [("content-type", "application/json")],
        json!({"message": "Страница не найдена", "code": 404}).to_string(),
    )
        .into_response()
}

async fn user(
    State(state): State<Shared>,
    Path(nick): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    record(&state, &format!("/api/users/{nick}"), &q, &headers);
    if let Some(r) = maybe_fail(&state).await {
        return r;
    }
    let st = state.lock().unwrap();
    match st.users.get(&nick) {
        Some(u) => Json(json!({"id": u.id, "nickname": nick})).into_response(),
        None => not_found(),
    }
}

async fn rates(
    State(state): State<Shared>,
    Path(id): Path<i64>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    record(
        &state,
        &format!("/api/users/{id}/anime_rates"),
        &q,
        &headers,
    );
    if let Some(r) = maybe_fail(&state).await {
        return r;
    }
    let st = state.lock().unwrap();
    let Some(u) = st.users.values().find(|u| u.id == id) else {
        return not_found();
    };
    if u.private {
        return (
            StatusCode::FORBIDDEN,
            [("content-type", "application/json")],
            json!({"message": "forbidden", "code": 403}).to_string(),
        )
            .into_response();
    }
    let censored = q.get("censored").map(|v| v == "true").unwrap_or(false);
    let page: usize = q.get("page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let limit: usize = q.get("limit").and_then(|p| p.parse().ok()).unwrap_or(50);
    let out: Vec<Value> = u
        .rates
        .iter()
        .filter_map(|r| {
            // Тайтл есть в списке пользователя, но нет на Shikimori (удалён): список его показывает, детали дают 404.
            let anime = match st.animes.get(&r.anime_id) {
                Some(a) => {
                    if censored && a.adult() {
                        return None;
                    }
                    a.list_json()
                }
                None => json!({"id": r.anime_id, "name": "Ghost", "russian": null, "image": null, "kind": "tv",
                               "score": "0.0", "status": "released", "episodes": 12, "episodes_aired": 12,
                               "aired_on": null, "released_on": null}),
            };
            Some(json!({
                "id": r.anime_id * 10, "score": r.score, "status": r.status, "text": r.text,
                "episodes": r.episodes, "chapters": 0, "volumes": 0, "rewatches": 0,
                "user": {"id": u.id, "nickname": "x"},
                "anime": anime, "manga": null
            }))
        })
        .skip((page - 1) * limit)
        .take(limit)
        .collect();
    Json(out).into_response()
}

impl MockShiki {
    pub async fn start() -> Self {
        let state: Shared = Arc::default();
        let app = Router::new()
            .route("/api/animes", get(list))
            .route("/api/animes/{id}", get(detail))
            .route("/api/users/{nick}", get(user))
            .route("/api/users/{id}/anime_rates", get(rates))
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            axum::serve(listener, app).await.ok();
        });
        Self { url, state }
    }

    pub fn add(&self, f: Fixture) -> &Self {
        self.state.lock().unwrap().animes.insert(f.id, f);
        self
    }

    pub fn update(&self, id: i64, change: impl FnOnce(&mut Fixture)) {
        change(self.state.lock().unwrap().animes.get_mut(&id).unwrap());
    }

    pub fn add_user(&self, nick: &str, id: i64, rates: Vec<RateFixture>, private: bool) {
        self.state
            .lock()
            .unwrap()
            .users
            .insert(nick.into(), MockUser { id, rates, private });
    }

    pub fn fail_next(&self, n: usize, status: u16, retry_after: Option<u64>) {
        self.state.lock().unwrap().fail = Some((n, status, retry_after));
    }

    pub fn set_delay(&self, d: Option<Duration>) {
        self.state.lock().unwrap().delay = d;
    }

    pub fn requests(&self) -> Vec<Req> {
        self.state.lock().unwrap().requests.clone()
    }

    pub fn count(&self, path_prefix: &str) -> usize {
        self.requests()
            .iter()
            .filter(|r| r.path.starts_with(path_prefix))
            .count()
    }

    pub fn clear_requests(&self) {
        self.state.lock().unwrap().requests.clear();
    }
}
