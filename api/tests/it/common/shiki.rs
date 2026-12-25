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

const ADULT_GENRES: [&str; 4] = ["Hentai", "Erotica", "Yaoi", "Yuri"];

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
    /// Отметка `isCensored` у тайтла без взрослых жанров, как у «Тетради смерти».
    pub marked: bool,
    /// Манга и ранобэ, по которым снято аниме, и откуда сюжет.
    pub sources: Vec<i64>,
    pub origin: String,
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
            marked: false,
            sources: vec![],
            origin: "manga".into(),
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
    /// Снято по манге с этими номерами; `year` — когда вышло.
    pub fn based_on(mut self, manga: &[i64], year: i32) -> Self {
        self.sources = manga.to_vec();
        self.aired_on = format!("{year}-04-01");
        self
    }
    pub fn marked(mut self) -> Self {
        self.marked = true;
        self
    }
    /// `isCensored`: фильтр источника `censored=true` прячет всё, у чего она есть.
    pub fn adult(&self) -> bool {
        self.marked
            || self.rating == "rx"
            || self
                .genres
                .iter()
                .any(|(_, name, _)| ADULT_GENRES.contains(&name.as_str()))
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

    /// Форма ответа GraphQL: id строкой, `english`/`japanese` строками, постер, статистика списков.
    pub fn graphql_json(&self) -> Value {
        json!({
            "id": self.id.to_string(), "malId": self.id.to_string(), "name": self.name, "russian": self.russian,
            "english": self.name, "japanese": null, "synonyms": self.synonyms, "kind": self.kind, "rating": self.rating,
            "score": self.score.parse::<f64>().unwrap_or(0.0), "status": self.status, "episodes": self.episodes,
            "episodesAired": self.episodes_aired, "duration": self.duration,
            "airedOn": {"date": self.aired_on}, "nextEpisodeAt": self.next_episode_at, "isCensored": self.adult(),
            "poster": {"originalUrl": format!("/uploads/poster/animes/{}/original.jpeg", self.id), "mainUrl": null},
            "genres": self.genres.iter().map(|(id, n, r)| json!({"id": id.to_string(), "name": n, "russian": r, "kind": "genre"})).collect::<Vec<_>>(),
            "description": "[b]Описание[/b] тайтла",
            "statusesStats": [{"status": "planned", "count": self.members}], "origin": self.origin,
            "related": self.sources.iter().map(|id| json!({"relationKind": "adaptation", "manga": {"id": id.to_string()}})).collect::<Vec<_>>()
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
    /// Манга: номера у неё свои, поэтому список отдельный; значение — готовый ответ GraphQL.
    pub mangas: HashMap<i64, Value>,
    /// Список манги любого пользователя: готовые строки `manga_rates`. Взрослое (`isCensored` у манги) при `censored=true` не отдаётся.
    pub manga_rates: Vec<Value>,
    pub users: HashMap<String, MockUser>,
    pub requests: Vec<Req>,
    /// Ближайшие N ответов подменяются ошибкой: (осталось, статус, Retry-After).
    pub fail: Option<(usize, u16, Option<u64>)>,
    pub delay: Option<Duration>,
    /// Сколько ответов 5xx на детали конкретного тайтла (по id) ещё осталось.
    pub detail_fail: HashMap<i64, usize>,
    /// Списки «с этим смотрят» (`/api/animes/{id}/similar`) по id тайтла; нет записи — пустой список.
    pub similar: HashMap<i64, Vec<i64>>,
    /// То же для манги (`/api/mangas/{id}/similar`).
    pub manga_similar: HashMap<i64, Vec<i64>>,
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

/// Разбор аргументов `animes(...)` из текста GraphQL-запроса: `имя: значение` через запятую, строки — JSON-литералы.
fn parse_graphql_args(query: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(start) = query.find("animes(") else {
        return out;
    };
    let rest = &query[start + "animes(".len()..];
    let (mut depth_str, mut escaped, mut buf, mut end) = (false, false, String::new(), rest.len());
    for (i, c) in rest.char_indices() {
        if depth_str {
            buf.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                depth_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                depth_str = true;
                buf.push(c);
            }
            ')' => {
                end = i;
                break;
            }
            _ => buf.push(c),
        }
    }
    let _ = end;
    // разбиваем по запятым вне строк
    let (mut parts, mut cur, mut in_str, mut esc) = (Vec::new(), String::new(), false, false);
    for c in buf.chars() {
        if in_str {
            cur.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                cur.push(c);
            }
            ',' => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    for part in parts {
        if let Some((k, v)) = part.split_once(':') {
            let v = v.trim();
            let v = if v.starts_with('"') {
                serde_json::from_str::<String>(v).unwrap_or_default()
            } else {
                v.to_string()
            };
            out.insert(k.trim().to_string(), v);
        }
    }
    out
}

/// `POST /api/graphql`: тайтлы сразу с деталями. Поддержаны `ids`, `search`, `status`, `order: popularity`, `page`, `limit`, `censored`.
async fn graphql(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let query = body["query"].as_str().unwrap_or_default().to_string();
    let args = parse_graphql_args(&query);
    let mut rec = args.clone();
    rec.insert("query".into(), query.clone());
    record(&state, "/api/graphql", &rec, &headers);
    if let Some(r) = maybe_fail(&state).await {
        return r;
    }
    let st = state.lock().unwrap();
    if let Some(ids) = query.split("mangas(ids: \"").nth(1) {
        let ids = ids.split('"').next().unwrap_or_default().split(',');
        let out: Vec<&Value> = ids
            .filter_map(|i| st.mangas.get(&i.parse().ok()?))
            .collect();
        return Json(json!({"data": {"mangas": out}})).into_response();
    }
    if query.contains("mangas(order: popularity") {
        // порядок — по номеру: популярность манги тесты задают числом людей в списках
        let page: usize = args.get("page").and_then(|v| v.parse().ok()).unwrap_or(1);
        let mut all: Vec<&Value> = st.mangas.values().collect();
        all.sort_by_key(|m| m["id"].as_str().and_then(|i| i.parse::<i64>().ok()));
        let out: Vec<&Value> = all.into_iter().skip((page - 1) * 50).take(50).collect();
        return Json(json!({"data": {"mangas": out}})).into_response();
    }
    if query.contains("mangas(search: ") {
        // по имени ищем так же, как источник: подстрокой в русском или оригинальном названии
        let q = query.split('"').nth(1).unwrap_or_default().to_lowercase();
        let out: Vec<&Value> = st
            .mangas
            .values()
            .filter(|m| m["isCensored"] != true || query.contains("censored: false"))
            .filter(|m| {
                ["name", "russian"].iter().any(|k| {
                    let name = m[*k].as_str().unwrap_or_default();
                    name.to_lowercase().contains(&q)
                })
            })
            .collect();
        return Json(json!({"data": {"mangas": out}})).into_response();
    }
    let ids: Option<Vec<i64>> = args
        .get("ids")
        .map(|v| v.split(',').filter_map(|i| i.trim().parse().ok()).collect());
    let statuses = args
        .get("status")
        .map(|v| v.split(',').map(str::to_string).collect::<Vec<_>>());
    let search = args.get("search").map(|s| s.to_lowercase());
    let censored = args.get("censored").map(|v| v == "true").unwrap_or(false);
    let mut items: Vec<&Fixture> = st
        .animes
        .values()
        .filter(|a| ids.as_ref().is_none_or(|ids| ids.contains(&a.id)))
        .filter(|a| statuses.as_ref().is_none_or(|s| s.contains(&a.status)))
        .filter(|a| {
            search.as_ref().is_none_or(|s| {
                a.name.to_lowercase().contains(s)
                    || a.russian
                        .as_deref()
                        .is_some_and(|r| r.to_lowercase().contains(s))
                    || a.synonyms.iter().any(|x| x.to_lowercase().contains(s))
            })
        })
        .filter(|a| !(censored && a.adult()))
        .collect();
    if args.get("order").map(String::as_str) == Some("popularity") {
        items.sort_by_key(|a| (std::cmp::Reverse(a.members), a.id));
    } else {
        items.sort_by_key(|a| a.id);
    }
    let page: usize = args.get("page").and_then(|p| p.parse().ok()).unwrap_or(1);
    let limit: usize = args.get("limit").and_then(|p| p.parse().ok()).unwrap_or(50);
    let out: Vec<Value> = items
        .into_iter()
        .skip((page - 1) * limit)
        .take(limit)
        .map(Fixture::graphql_json)
        .collect();
    Json(json!({"data": {"animes": out}})).into_response()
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

async fn manga_rates(
    State(state): State<Shared>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let st = state.lock().unwrap();
    let censored = q.get("censored").is_some_and(|v| v == "true");
    let out: Vec<Value> = st
        .manga_rates
        .iter()
        .filter(|r| {
            let manga = r["manga"]["id"].as_i64().and_then(|id| st.mangas.get(&id));
            !(censored && manga.is_some_and(|m| m["isCensored"] == true))
        })
        .cloned()
        .collect();
    Json(out).into_response()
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
        .take(limit + 1) // как живой Shikimori: на строку больше, чем просили
        .collect();
    Json(out).into_response()
}

async fn similar(
    State(st): State<Shared>,
    axum::extract::Path((list, id)): axum::extract::Path<(String, i64)>,
    h: HeaderMap,
) -> Response {
    record(
        &st,
        &format!("/api/{list}/{id}/similar"),
        &HashMap::new(),
        &h,
    );
    if let Some(resp) = maybe_fail(&st).await {
        return resp;
    }
    let ids = {
        let st = st.lock().unwrap();
        let lists = if list == "mangas" {
            &st.manga_similar
        } else {
            &st.similar
        };
        lists.get(&id).cloned().unwrap_or_default()
    };
    let out: Vec<Value> = ids
        .iter()
        .map(|i| json!({"id": i, "name": format!("S{i}")}))
        .collect();
    Json(out).into_response()
}

impl MockShiki {
    pub async fn start() -> Self {
        let state: Shared = Arc::default();
        let app = Router::new()
            .route("/api/graphql", axum::routing::post(graphql))
            .route("/api/users/{nick}", get(user))
            .route("/api/users/{id}/anime_rates", get(rates))
            .route("/api/users/{id}/manga_rates", get(manga_rates))
            .route("/api/{list}/{id}/similar", get(similar))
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

    pub fn set_similar(&self, id: i64, ids: &[i64]) {
        self.state.lock().unwrap().similar.insert(id, ids.to_vec());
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
