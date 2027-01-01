use super::*;
use axum::body::{Body, to_bytes};
use tower::ServiceExt;

fn pcm(n: usize) -> Request {
    Request::post("/transcribe?lang=ru")
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(Body::from(vec![0; n]))
        .unwrap()
}

#[tokio::test]
async fn validates_before_running() {
    let app = router(Arc::new(|_, _| panic!("unexpected inference")));
    let mut lang = pcm(2);
    *lang.uri_mut() = "/transcribe?lang=fr".parse().unwrap();
    let mut mime = pcm(2);
    mime.headers_mut().clear();
    for req in [pcm(0), pcm(3), lang, mime] {
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), 400);
    }
    assert_eq!(app.oneshot(pcm(MAX_BYTES + 1)).await.unwrap().status(), 413);
}

#[tokio::test]
async fn accepts_exact_limit_and_silence() {
    let app = router(Arc::new(|lang, bytes| {
        assert_eq!(lang, "ru");
        assert_eq!(bytes.len(), MAX_BYTES);
        String::new()
    }));
    let res = app.oneshot(pcm(MAX_BYTES)).await.unwrap();
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(
        to_bytes(res.into_body(), 100).await.unwrap(),
        r#"{"text":""}"#
    );
}

#[tokio::test]
async fn full_queue_rejects_audio_but_not_readiness() {
    // Два незаконченных тела занимают оба места, третье сразу получает отказ.
    let app = router(Arc::new(|_, _| panic!("unexpected inference")));
    let mut pending = Vec::new();
    for _ in 0..2 {
        let mut req = pcm(2);
        *req.body_mut() =
            Body::from_stream(futures_util::stream::pending::<Result<Bytes, std::io::Error>>());
        let mut fut = Box::pin(app.clone().oneshot(req));
        assert!(futures_util::poll!(&mut fut).is_pending());
        pending.push(fut);
    }
    assert_eq!(app.clone().oneshot(pcm(2)).await.unwrap().status(), 429);
    assert_eq!(
        app.oneshot(Request::get("/ready").body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status(),
        200
    );
}
