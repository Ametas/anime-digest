//! Общий сервер-заглушка источника для тестов: ответы по порядку на запросы, чья строка «МЕТОД путь» содержит образец, счётчики запросов.
#![allow(dead_code)]

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::State,
    http::{HeaderValue, Request, StatusCode},
    response::Response,
};

// ---------- сервер-заглушка источника ----------

#[derive(Clone)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    pub content_type: &'static str,
    pub retry_after: Option<u32>,
    pub delay: Duration,
}

impl Reply {
    pub fn json(body: &str) -> Self {
        Self {
            status: 200,
            body: body.into(),
            content_type: "application/json",
            retry_after: None,
            delay: Duration::ZERO,
        }
    }
    pub fn jpeg(body: Vec<u8>) -> Self {
        Self {
            body,
            content_type: "image/jpeg",
            ..Self::status(200)
        }
    }
    pub fn status(status: u16) -> Self {
        Self {
            status,
            body: "{}".into(),
            content_type: "application/json",
            retry_after: None,
            delay: Duration::ZERO,
        }
    }
    pub fn html() -> Self {
        Self {
            status: 200,
            body: "<html>ddos-guard check</html>".into(),
            content_type: "text/html",
            retry_after: None,
            delay: Duration::ZERO,
        }
    }
    pub fn too_many(retry_after: u32) -> Self {
        Self {
            status: 429,
            retry_after: Some(retry_after),
            ..Self::status(429)
        }
    }
    pub fn slow(mut self, d: Duration) -> Self {
        self.delay = d;
        self
    }
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    pub path: String,
    pub query: String,
    pub body: String,
    pub headers: Vec<(String, String)>,
}

pub struct Route {
    pub pattern: String,
    pub replies: VecDeque<Reply>,
    pub last: Reply,
}

#[derive(Default)]
pub struct Inner {
    pub routes: Mutex<Vec<Route>>,
    pub seen: Mutex<Vec<Seen>>,
}

pub struct Mock {
    pub inner: Arc<Inner>,
    pub url: String,
}

impl Mock {
    pub async fn start() -> Self {
        let inner = Arc::new(Inner::default());
        let app = Router::new().fallback(handler).with_state(inner.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { inner, url }
    }

    /// Ответы по порядку для запросов, чья строка «МЕТОД путь» содержит `pattern`; последний ответ повторяется.
    pub fn on(&self, pattern: &str, replies: Vec<Reply>) -> &Self {
        let last = replies.last().cloned().expect("at least one reply");
        self.inner.routes.lock().unwrap().push(Route {
            pattern: pattern.into(),
            replies: replies.into(),
            last,
        });
        self
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.inner.seen.lock().unwrap().clone()
    }

    pub fn count(&self, pattern: &str) -> usize {
        self.seen()
            .iter()
            .filter(|s| format!("{} {}", s.method, s.path).contains(pattern))
            .count()
    }
}

pub async fn handler(State(inner): State<Arc<Inner>>, req: Request<Body>) -> Response {
    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, 1 << 20).await.unwrap_or_default();
    let key = format!("{} {}", parts.method, parts.uri.path());
    inner.seen.lock().unwrap().push(Seen {
        method: parts.method.to_string(),
        path: parts.uri.path().to_string(),
        query: parts.uri.query().unwrap_or("").to_string(),
        body: String::from_utf8_lossy(&bytes).to_string(),
        headers: parts
            .headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
            .collect(),
    });
    let reply = {
        let mut routes = inner.routes.lock().unwrap();
        routes
            .iter_mut()
            .find(|r| key.contains(&r.pattern))
            .map(|r| r.replies.pop_front().unwrap_or_else(|| r.last.clone()))
    };
    let Some(reply) = reply else {
        return Response::builder()
            .status(404)
            .body(Body::from("{}"))
            .unwrap();
    };
    if !reply.delay.is_zero() {
        tokio::time::sleep(reply.delay).await;
    }
    let mut builder = Response::builder()
        .status(StatusCode::from_u16(reply.status).unwrap())
        .header("content-type", reply.content_type);
    if let Some(ra) = reply.retry_after {
        builder = builder.header(
            "retry-after",
            HeaderValue::from_str(&ra.to_string()).unwrap(),
        );
    }
    builder.body(Body::from(reply.body)).unwrap()
}
