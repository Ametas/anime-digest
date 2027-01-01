//! Лимитер источников, когда Redis отвечает с заминкой. Нужен TEST_REDIS_URL.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use anime_api::services::providers::{Class, ProviderLimiter, Rates};
use redis::aio::ConnectionManager;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use crate::providers::prefix;

/// Redis, который молчит дольше, чем ждёт клиент (полсекунды), столько ответов подряд, сколько задано.
async fn slow_redis() -> (Arc<AtomicU32>, ConnectionManager) {
    let url = std::env::var("TEST_REDIS_URL").expect("TEST_REDIS_URL is required");
    let parsed = reqwest::Url::parse(&url).unwrap();
    let real = format!(
        "{}:{}",
        parsed.host_str().unwrap(),
        parsed.port().unwrap_or(6379)
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let stalls = Arc::new(AtomicU32::new(0));
    let left = stalls.clone();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            let server = TcpStream::connect(&real).await.unwrap();
            let (mut from_client, mut to_client) = client.into_split();
            let (mut from_server, mut to_server) = server.into_split();
            tokio::spawn(async move { tokio::io::copy(&mut from_client, &mut to_server).await });
            let left = left.clone();
            tokio::spawn(async move {
                let mut buf = vec![0; 4096];
                while let Ok(n @ 1..) = from_server.read(&mut buf).await {
                    let stall =
                        left.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
                    if stall.is_ok() {
                        tokio::time::sleep(Duration::from_millis(600)).await;
                    }
                    if to_client.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    let client = redis::Client::open(format!("redis://127.0.0.1:{port}")).unwrap();
    (stalls, ConnectionManager::new(client).await.unwrap())
}

#[tokio::test]
async fn one_slow_answer_of_redis_does_not_cost_the_slot() {
    let (stalls, conn) = slow_redis().await;
    let rates = Rates {
        per_sec: 5,
        rpm_worker: 20,
        rpm_api: 20,
    };
    let limiter = ProviderLimiter::new("mangaupdates", conn, prefix(), rates);
    let long = Duration::from_secs(20);
    assert!(limiter.acquire(Class::Worker, long).await.is_ok());

    stalls.store(1, Ordering::SeqCst);
    assert!(limiter.acquire(Class::Worker, long).await.is_ok());

    // Redis молчит и дальше — без лимитера к источнику не идём
    stalls.store(50, Ordering::SeqCst);
    assert!(limiter.acquire(Class::Worker, long).await.is_err());
}
