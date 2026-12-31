//! Отдельно слушаем расписание и готовим выпуски. Медленная модель не блокирует одобрения.
//! Между делами цикл спит: `refresh` сам говорит, до какого момента, а `NOTIFY` будит раньше.
use super::llm::Llm;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, postgres::PgListener};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::AsyncWriteExt,
    sync::Notify,
    time::{sleep, timeout},
};

/// После стольких неудачных отправок подряд выпуск закрывается. Одно правило для рубрик и утреннего дайджеста.
pub(super) const RETRIES: i32 = 5;

/// Страховка: дольше не спим, даже если до следующего дела далеко. Нужна после потерянного сигнала.
pub(super) const FALLBACK: chrono::Duration = chrono::Duration::minutes(30);

/// Срок следующей попытки: 1, 2, 4 и 8 минут. В выражении `attempts` — число неудач до этой.
macro_rules! retry_pause {
    () => {
        "now()+interval '1 minute'*power(2,attempts)"
    };
}
pub(super) use retry_pause;

/// Чем собирается выпуск, кроме базы и моделей.
pub(super) struct Kit {
    /// Утилита обложек.
    pub bin: &'static str,
    /// Публичный адрес сайта для ссылок (`https://host`), если известен.
    pub site: Option<String>,
    /// Источники каталога: кадры для слайдов; у дайджеста их нет.
    pub sources: Option<super::providers::Registry>,
    /// Источники фактов; у дайджеста их нет.
    pub research: Option<super::editorial::Research>,
}

impl Kit {
    pub fn new(site: Option<String>) -> Self {
        Self {
            bin: "digest-cover",
            site,
            sources: None,
            research: None,
        }
    }
}

pub(super) async fn run<C: Copy>(
    db: PgPool,
    llm: Llm,
    kit: Kit,
    channel: C,
    queue: &str,
    refresh: impl AsyncFn(&PgPool, C, DateTime<Utc>) -> anyhow::Result<DateTime<Utc>>,
    prepare_one: impl AsyncFn(&PgPool, &Llm, &Kit) -> anyhow::Result<bool>,
) {
    let signal = Notify::new();
    let producer = async {
        loop {
            if let Err(err) = listen(&db, &signal, channel, queue, &refresh).await {
                tracing::error!(queue,error=%err,"channel listener interrupted");
                sleep(Duration::from_secs(5)).await;
            }
        }
    };
    // Долгая генерация не должна задерживать одобрения и обновления закрепа.
    let consumer = async {
        loop {
            signal.notified().await;
            loop {
                match prepare_one(&db, &llm, &kit).await {
                    Ok(false) => break,
                    Ok(true) => {}
                    Err(err) => {
                        tracing::error!(queue,error=%err,"channel preparation interrupted");
                        sleep(Duration::from_secs(5)).await;
                    }
                }
            }
        }
    };
    tokio::join!(producer, consumer);
}

async fn listen<C: Copy>(
    db: &PgPool,
    signal: &Notify,
    channel: C,
    queue: &str,
    refresh: &impl AsyncFn(&PgPool, C, DateTime<Utc>) -> anyhow::Result<DateTime<Utc>>,
) -> anyhow::Result<()> {
    let mut listener = PgListener::connect_with(db).await?;
    listener.listen(queue).await?;
    loop {
        let next = refresh(db, channel, Utc::now()).await?;
        signal.notify_one();
        // срок мог наступить, пока шла проверка: тогда сразу следующий круг, но не вхолостую без паузы
        let pause = (next - Utc::now())
            .to_std()
            .unwrap_or_default()
            .max(Duration::from_secs(1));
        // При потере соединения повторно проверяем очередь после подписки.
        if timeout(pause, listener.try_recv())
            .await
            .is_ok_and(|r| !matches!(r, Ok(Some(_))))
        {
            anyhow::bail!("digest listener disconnected");
        }
    }
}

pub(super) async fn cover(bin: &str, args: &[&str], data: &[u8]) -> anyhow::Result<Vec<u8>> {
    timeout(Duration::from_secs(10), async {
        let mut child = tokio::process::Command::new(bin)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .args(args)
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(data).await?;
        }
        let result = child.wait_with_output().await?;
        anyhow::ensure!(
            result.status.success() && result.stdout.starts_with(&[0xff, 0xd8]),
            "invalid editorial JPEG"
        );
        Ok(result.stdout)
    })
    .await?
}
