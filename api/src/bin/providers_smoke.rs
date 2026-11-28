//! Живой смоук источников каталога: настоящие запросы к включённым провайдерам, отчёт в Markdown.
//! Запускается вручную (`make providers-smoke`), в CI не входит: сеть и условия источников — на совести запускающего.
//!
//! Проверяет по каждому источнику: поиск, пакет по id, онгоинги, расписание, разбор ответов (дрейф схемы: сколько записей не разобралось),
//! задержки, состояние шлюза. Базу не трогает; лимитер работает на своём префиксе Redis (чужие счётчики не задеваются, но реальные пределы
//! источника общие по IP: не запускайте смоук одновременно с воркером на том же адресе).
//!
//! Проверяются **только допущенные политикой источники** (статус `confirmed`/`owner_accepted`, `docs/sources-policy.md`); остальные
//! перечисляются как заблокированные. `SMOKE_INCLUDE_UNCONFIRMED=1` включает и их (осознанное решение запускающего; ничего не обходится:
//! запросы те же и с теми же лимитами).
//!
//! Переменные: `REDIS_URL` (обязательна), `CATALOG_PROVIDERS` (по умолчанию все четыре; mal — только при `MAL_CLIENT_ID`),
//! остальные — как у сервиса (`<P>_BASE_URL`, `<P>_STATUS`, лимиты, `CATALOG_USER_AGENT`), `SMOKE_QUERY` (поисковый запрос, по умолчанию `Cowboy Bebop`),
//! `SMOKE_QUERY_JA` и `SMOKE_QUERY_ROMAJI` (по умолчанию «俺だけレベルアップな件» и `Ore dake Level Up`), `SMOKE_USER_<P>` (публичный пользователь
//! для проверки импорта списков, например `SMOKE_USER_SHIKIMORI`).

use std::{
    process::ExitCode,
    time::{Duration, Instant},
};

use anime_api::services::providers::{
    Call, Page, Provider, ProviderError, ProvidersConfig, Registry, SourceTitle,
};
use redis::aio::ConnectionManager;

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

fn verdict<T>(r: &Result<T, ProviderError>) -> String {
    match r {
        Ok(_) => "ok".into(),
        Err(ProviderError::Unsupported(what)) => format!("n/a ({what})"),
        Err(e) => format!("FAIL: {e}"),
    }
}

struct Row {
    check: &'static str,
    outcome: String,
    took: Duration,
    detail: String,
}

fn page_detail(page: &Page<SourceTitle>) -> String {
    let with_names = page.items.iter().filter(|t| !t.names.is_empty()).count();
    let ru = page
        .items
        .iter()
        .filter(|t| {
            t.names.iter().any(|n| {
                n.lang.as_deref() == Some("ru") || n.name.chars().any(|c| ('а'..='я').contains(&c))
            })
        })
        .count();
    let mal = page
        .items
        .iter()
        .filter(|t| t.cross_id("mal").is_some())
        .count();
    let adult = page.items.iter().filter(|t| t.adult == Some(true)).count();
    let mut s = format!(
        "{} записей ({with_names} с названиями, {ru} с русским, {mal} с id MAL, {adult} помечены 18+), не разобрано: {}, есть следующая страница: {}",
        page.items.len(),
        page.bad.len(),
        page.has_more
    );
    if let Some(bad) = page.bad.first() {
        s.push_str(&format!("; первая ошибка разбора: {}", bad.error));
    }
    if let Some(t) = page.items.first() {
        s.push_str(&format!(
            "; пример: {} «{}»",
            t.external_id,
            t.names.first().map(|n| n.name.as_str()).unwrap_or("?")
        ));
    }
    s
}

async fn timed<T, F: std::future::Future<Output = Result<T, ProviderError>>>(
    f: F,
) -> (Result<T, ProviderError>, Duration) {
    let started = Instant::now();
    let r = f.await;
    (r, started.elapsed())
}

async fn check_provider(p: &dyn Provider, query: &str) -> Vec<Row> {
    let caps = p.capabilities();
    let mut rows = Vec::new();

    // поиск
    let (r, took) = timed(p.search(Call::api(), query, 5)).await;
    let mut first_id: Option<String> = None;
    let detail = match &r {
        Ok(page) => {
            first_id = page.items.first().map(|t| t.external_id.clone());
            page_detail(page)
        }
        Err(_) => String::new(),
    };
    rows.push(Row {
        check: "search",
        outcome: verdict(&r),
        took,
        detail,
    });

    // японское написание и ромадзи (источники ищут по ним по-разному: ограничения попадают в отчёт)
    for (check, var, default) in [
        ("search_ja", "SMOKE_QUERY_JA", "俺だけレベルアップな件"),
        ("search_romaji", "SMOKE_QUERY_ROMAJI", "Ore dake Level Up"),
    ] {
        let q = env(var).unwrap_or_else(|| default.to_string());
        let (r, took) = timed(p.search(Call::api(), &q, 3)).await;
        let detail = match &r {
            Ok(page) if page.items.is_empty() => {
                "пусто: источник не нашёл по этому написанию".to_string()
            }
            Ok(page) => page_detail(page),
            Err(_) => String::new(),
        };
        rows.push(Row {
            check,
            outcome: verdict(&r),
            took,
            detail,
        });
    }

    let search_id = first_id.clone();
    // пакет по id: id из поиска, иначе известный id MAL (Shikimori и MAL используют общую нумерацию)
    if caps.batch_get {
        let id = first_id.unwrap_or_else(|| "1".to_string());
        let (r, took) = timed(p.get_many(Call::api(), std::slice::from_ref(&id))).await;
        let detail = r
            .as_ref()
            .map(|page| format!("id {id}: {}", page_detail(page)))
            .unwrap_or_default();
        rows.push(Row {
            check: "get_many",
            outcome: verdict(&r),
            took,
            detail,
        });
    }

    // франшиза первого результата поиска (только у источников, которые её отдают)
    if caps.franchises
        && let Some(id) = search_id
    {
        let (r, took) = timed(p.franchise(Call::api(), &id)).await;
        let detail = r
            .as_ref()
            .map(|f| {
                let ids: Vec<&str> = f
                    .members
                    .iter()
                    .take(8)
                    .map(|m| m.external_id.as_str())
                    .collect();
                format!(
                    "id {id}: участников {}, записей в ответе {}, название {:?}, первые: {ids:?}",
                    f.members.len(),
                    f.records.len(),
                    f.name
                )
            })
            .unwrap_or_default();
        rows.push(Row {
            check: "franchise",
            outcome: verdict(&r),
            took,
            detail,
        });
    }

    // онгоинги
    if caps.list_ongoing {
        let (r, took) = timed(p.list_ongoing(Call::api(), 1)).await;
        let detail = r.as_ref().map(page_detail).unwrap_or_default();
        rows.push(Row {
            check: "list_ongoing",
            outcome: verdict(&r),
            took,
            detail,
        });
    }

    // расписание
    if caps.schedule_jp || caps.schedule_ru_dub {
        let (r, took) = timed(p.schedule(Call::api())).await;
        let detail = r
            .as_ref()
            .map(|events| {
                use std::collections::BTreeMap;
                let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
                for e in events {
                    *by_kind.entry(format!("{:?}", e.kind)).or_default() += 1;
                }
                format!("{} событий: {by_kind:?}", events.len())
            })
            .unwrap_or_default();
        rows.push(Row {
            check: "schedule",
            outcome: verdict(&r),
            took,
            detail,
        });
    }

    // публичный список пользователя (только если указан тестовый пользователь)
    if caps.user_lists
        && let Some(user) = env(&format!("SMOKE_USER_{}", p.code().to_uppercase()))
    {
        let (r, took) = timed(p.user_list(Call::api(), &user)).await;
        let detail = r
            .as_ref()
            .map(|page| {
                format!(
                    "{} записей списка, не разобрано: {}",
                    page.items.len(),
                    page.bad.len()
                )
            })
            .unwrap_or_default();
        rows.push(Row {
            check: "user_list",
            outcome: verdict(&r),
            took,
            detail,
        });
    }
    rows
}

#[tokio::main]
async fn main() -> ExitCode {
    let Some(redis_url) = env("REDIS_URL") else {
        eprintln!("REDIS_URL is required (the limiter state lives in Redis)");
        return ExitCode::from(2);
    };
    let query = env("SMOKE_QUERY").unwrap_or_else(|| "Cowboy Bebop".to_string());
    let lookup = |key: &str| -> Option<String> {
        if key == "CATALOG_PROVIDERS" && env(key).is_none() {
            let mut list = "shikimori,anilist,anilibria".to_string();
            if env("MAL_CLIENT_ID").is_some() {
                list.push_str(",mal");
            }
            if env("ANNICT_TOKEN").is_some() {
                list.push_str(",annict");
            }
            return Some(list);
        }
        if key == "CATALOG_ALLOW_UNCONFIRMED" {
            return env("SMOKE_INCLUDE_UNCONFIRMED").map(|_| "true".to_string());
        }
        env(key)
    };
    let cfg = match ProvidersConfig::from_lookup(&lookup) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config error: {e}");
            return ExitCode::from(2);
        }
    };
    let redis = match redis::Client::open(redis_url.as_str()) {
        Ok(c) => match ConnectionManager::new(c).await {
            Ok(m) => m,
            Err(e) => {
                eprintln!("redis: {e}");
                return ExitCode::from(2);
            }
        },
        Err(e) => {
            eprintln!("redis url: {e}");
            return ExitCode::from(2);
        }
    };
    // свой префикс: смоук не делит счётчики лимитера с работающим сервисом
    let prefix = format!("smoke{}:", std::process::id());
    let registry = match Registry::build(cfg.clone(), redis, &prefix) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("registry: {e}");
            return ExitCode::from(2);
        }
    };

    println!(
        "# Живой смоук источников\n\nЗапрос поиска: `{query}`. Проверяются: {}.\n",
        cfg.enabled_codes().join(", ")
    );
    let blocked: Vec<String> = cfg
        .providers
        .iter()
        .filter(|s| s.blocked_by_policy)
        .map(|s| format!("{} ({:?})", s.code, s.status))
        .collect();
    if !blocked.is_empty() {
        println!(
            "Пропущены политикой источников (`docs/sources-policy.md`): {}. `SMOKE_INCLUDE_UNCONFIRMED=1` включает их осознанно.\n",
            blocked.join(", ")
        );
    }
    let mut failed = false;
    for p in registry.all() {
        println!("## {}\n", p.code());
        let rows = check_provider(p.as_ref(), &query).await;
        println!("| проверка | итог | время, мс | подробности |\n|---|---|---|---|");
        for r in &rows {
            if r.outcome.starts_with("FAIL") {
                failed = true;
            }
            println!(
                "| {} | {} | {} | {} |",
                r.check,
                r.outcome,
                r.took.as_millis(),
                r.detail.replace('|', "/")
            );
        }
        println!();
    }
    println!("## Состояние шлюзов после прогона\n");
    println!(
        "| источник | включён | выключатель | ок | ошибок | последняя ошибка |\n|---|---|---|---|---|---|"
    );
    for s in registry.health().await {
        match &s.health {
            Some(h) => println!(
                "| {} | да | {:?} | {} | {} | {} |",
                s.provider,
                h.breaker,
                h.ok_count,
                h.error_count,
                h.last_error.clone().unwrap_or_else(|| "—".into())
            ),
            None => println!("| {} | нет | — | — | — | — |", s.provider),
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
