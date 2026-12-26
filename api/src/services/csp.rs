//! Отчёты браузеров о нарушениях политики CSP сайта (S1, `docs/web-design.md`, §6.5а).
//!
//! Браузер сам сообщает, что не дал исполнить: встроенный скрипт, `eval`, скрипт или фрейм с чужого адреса. Это детектор, который
//! не живёт в странице и который нельзя отключить из неё. Отчёты приходят без cookie (Reporting API их не шлёт), поэтому привязать
//! их к человеку нельзя: это сигнал «где дыра», а не «кого отключить».
//!
//! Шум отбрасываем: расширения и юзерскрипты (Tampermonkey и т. п.) законно вмешиваются в страницу, их адреса — схемы расширений.
//! Остальное сводим по сигнатуре (директива, что заблокировано, раздел сайта, источник): сырой поток не храним, только счётчик.
//! Новая сигнатура — событие в чат модерации, не чаще [`NOTICES_PER_HOUR`] в час: перебор сигнатур не превратится в спам.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use url::Url;
use utoipa::ToSchema;

use crate::{error::ApiError, services::events};

/// Наибольший размер тела отчёта: настоящий отчёт — до пары килобайт.
pub const MAX_BODY_BYTES: usize = 16 * 1024;
/// Сколько отчётов разбираем из одного запроса Reporting API (браузер копит их пачкой).
const MAX_REPORTS_PER_REQUEST: usize = 20;
/// Потолок числа сигнатур: при переборе новые перестают сохраняться, счётчики известных растут дальше.
const MAX_SIGNATURES: i64 = 2000;
/// Сколько новых сигнатур в час уходит в чат модерации.
const NOTICES_PER_HOUR: i64 = 20;

/// Схемы адресов расширений браузера: их вмешательство в страницу — не атака на сайт.
const EXTENSION_SCHEMES: &[&str] = &[
    "chrome-extension",
    "moz-extension",
    "safari-extension",
    "safari-web-extension",
    "ms-browser-extension",
    "edge-extension",
    "opera-extension",
    "extension",
];

/// Нарушение в нормальном виде: без пути, запроса и идентификаторов — только то, что нужно, чтобы найти дыру.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub directive: String,
    pub blocked: String,
    pub section: String,
    pub source: String,
    pub sample: String,
}

impl Violation {
    fn signature(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.directive, self.blocked, self.section, self.source
        )
    }
}

/// Строка сводки для админки.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct CspReport {
    pub id: i64,
    /// Нарушенная директива (`script-src-elem`, `frame-src`…).
    pub directive: String,
    /// Что заблокировано: `inline`, `eval`, `data`, `blob` или origin чужого адреса.
    pub blocked: String,
    /// Раздел сайта: первый сегмент пути страницы.
    pub section: String,
    /// Origin файла, из которого сработало, если браузер его сообщил.
    pub source: String,
    /// Начало кода, который не исполнился (до 80 знаков).
    pub sample: String,
    pub count: i64,
    pub first_seen: chrono::DateTime<chrono::Utc>,
    pub last_seen: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CspReportList {
    pub items: Vec<CspReport>,
}

/// Схема адреса, если это адрес (а не ключевое слово вроде `inline`).
fn scheme_of(raw: &str) -> Option<&str> {
    let (scheme, _) = raw.split_once(':')?;
    (!scheme.is_empty()
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'+' || b == b'.'))
    .then_some(scheme)
}

fn is_extension(raw: &str) -> bool {
    scheme_of(raw).is_some_and(|s| EXTENSION_SCHEMES.iter().any(|e| s.eq_ignore_ascii_case(e)))
}

/// Только origin адреса: путь и запрос могут нести личные данные и раздувают число сигнатур.
fn origin_of(raw: &str) -> String {
    match Url::parse(raw) {
        Ok(u) if u.has_host() => u.origin().ascii_serialization(),
        Ok(u) => u.scheme().to_string(),
        Err(_) => clean(raw, 32).to_ascii_lowercase(),
    }
}

/// Строка без управляющих символов, не длиннее `max` знаков.
fn clean(raw: &str, max: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

fn directive_of(raw: &str) -> String {
    let first = raw
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !first.is_empty()
        && first.len() <= 64
        && first.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
    {
        first
    } else {
        "unknown".into()
    }
}

/// Раздел сайта: первый сегмент пути страницы (`/anime/5-x` → `/anime`), без идентификаторов.
fn section_of(document: &str) -> String {
    let path = Url::parse(document)
        .map(|u| u.path().to_string())
        .unwrap_or_default();
    let first = path
        .trim_start_matches('/')
        .split('/')
        .next()
        .unwrap_or_default();
    if first.is_empty() {
        return "/".into();
    }
    let safe: String = first
        .chars()
        .take(40)
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    format!("/{safe}")
}

/// Одно нарушение из полей отчёта; `None` — шум (расширение, юзерскрипт с адресом расширения) или пустой отчёт.
fn violation(
    directive: &str,
    blocked: &str,
    document: &str,
    source: &str,
    sample: &str,
) -> Option<Violation> {
    if is_extension(blocked) || is_extension(source) || is_extension(sample) {
        return None;
    }
    // настольный Telegram сам добавляет в миниапп стиль полосы прокрутки: политика его блокирует, а чинить у нас нечего
    if blocked.trim() == "inline" && sample.trim_start().starts_with("::-webkit-scrollbar") {
        return None;
    }
    let blocked = match blocked.trim() {
        "" => "unknown".to_string(),
        b @ ("inline"
        | "eval"
        | "wasm-eval"
        | "self"
        | "trusted-types-policy"
        | "trusted-types-sink") => b.to_string(),
        b => origin_of(b),
    };
    let source = if source.trim().is_empty() {
        String::new()
    } else {
        origin_of(source)
    };
    Some(Violation {
        directive: directive_of(directive),
        blocked: clean(&blocked, 200),
        section: section_of(document),
        source: clean(&source, 200),
        sample: clean(sample, 80),
    })
}

fn text<'a>(v: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .find_map(|k| v.get(*k).and_then(Value::as_str))
        .unwrap_or_default()
}

/// Разбирает тело запроса: старый формат `report-uri` (`{"csp-report": {...}}`) и Reporting API (`[{"type": "csp-violation", "body": {...}}]`).
/// Неизвестное и испорченное молча отбрасывается: отчёт присылает кто угодно.
pub fn parse(body: &[u8]) -> Vec<Violation> {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let legacy = |r: &Value| {
        violation(
            text(r, &["effective-directive", "violated-directive"]),
            text(r, &["blocked-uri"]),
            text(r, &["document-uri"]),
            text(r, &["source-file"]),
            text(r, &["script-sample"]),
        )
    };
    let modern = |r: &Value| {
        violation(
            text(r, &["effectiveDirective"]),
            text(r, &["blockedURL"]),
            text(r, &["documentURL"]),
            text(r, &["sourceFile"]),
            text(r, &["sample"]),
        )
    };
    match &value {
        Value::Object(_) => value
            .get("csp-report")
            .and_then(legacy)
            .into_iter()
            .collect(),
        Value::Array(items) => items
            .iter()
            .take(MAX_REPORTS_PER_REQUEST)
            .filter(|r| r.get("type").and_then(Value::as_str) == Some("csp-violation"))
            .filter_map(|r| r.get("body").and_then(modern))
            .collect(),
        _ => Vec::new(),
    }
}

/// Данные события `moderation.csp_violation` для бота модерации.
#[derive(Debug, Serialize, Deserialize)]
struct Notice<'a> {
    directive: &'a str,
    blocked: &'a str,
    section: &'a str,
    source: &'a str,
    sample: &'a str,
}

/// Учитывает нарушение: счётчик известной сигнатуры растёт, новая сохраняется (пока не упёрлись в потолок) и уходит в чат модерации.
pub async fn record(db: &PgPool, v: &Violation) -> Result<(), ApiError> {
    let signature = v.signature();
    let mut tx = db.begin().await?;
    let updated = sqlx::query(
        "update hub.csp_reports set count = count + 1, last_seen = now() where signature = $1",
    )
    .bind(&signature)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if updated > 0 {
        return Ok(tx.commit().await?);
    }
    let total: i64 = sqlx::query_scalar("select count(*) from hub.csp_reports")
        .fetch_one(&mut *tx)
        .await?;
    if total >= MAX_SIGNATURES {
        return Ok(());
    }
    let inserted = sqlx::query(
        "insert into hub.csp_reports (signature, directive, blocked, section, source, sample) values ($1, $2, $3, $4, $5, $6)
         on conflict (signature) do update set count = hub.csp_reports.count + 1, last_seen = now()",
    )
    .bind(&signature)
    .bind(&v.directive)
    .bind(&v.blocked)
    .bind(&v.section)
    .bind(&v.source)
    .bind(&v.sample)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let recent: i64 = sqlx::query_scalar(
        "select count(*) from hub.csp_reports where first_seen > now() - interval '1 hour'",
    )
    .fetch_one(&mut *tx)
    .await?;
    if inserted > 0 && recent <= NOTICES_PER_HOUR {
        let notice = Notice {
            directive: &v.directive,
            blocked: &v.blocked,
            section: &v.section,
            source: &v.source,
            sample: &v.sample,
        };
        events::emit(
            &mut tx,
            events::topic::MODERATION_CSP_VIOLATION,
            None,
            json!(notice),
        )
        .await?;
    }
    Ok(tx.commit().await?)
}

/// Сводка для админки: свежие сигнатуры сверху.
pub async fn list(db: &PgPool) -> Result<CspReportList, ApiError> {
    let items = sqlx::query_as::<_, CspReport>(
        "select id, directive, blocked, section, source, sample, count, first_seen, last_seen
         from hub.csp_reports order by last_seen desc limit 200",
    )
    .fetch_all(db)
    .await?;
    Ok(CspReportList { items })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_report_keeps_only_the_origin_and_the_section() {
        let body = br#"{"csp-report":{"document-uri":"https://hub.example/anime/5-steins-gate?x=1","violated-directive":"script-src-elem","effective-directive":"script-src-elem","blocked-uri":"https://evil.example/a.js?token=1","source-file":"https://hub.example/assets/index.js","script-sample":""}}"#;
        let v = parse(body);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].directive, "script-src-elem");
        assert_eq!(v[0].blocked, "https://evil.example");
        assert_eq!(v[0].section, "/anime");
        assert_eq!(v[0].source, "https://hub.example");
    }

    #[test]
    fn reporting_api_batch_drops_extensions_and_other_types() {
        let body = br#"[
            {"type":"csp-violation","body":{"documentURL":"https://hub.example/diary","effectiveDirective":"script-src-elem","blockedURL":"inline","sample":"alert(1)"}},
            {"type":"csp-violation","body":{"documentURL":"https://hub.example/","effectiveDirective":"script-src-elem","blockedURL":"chrome-extension://abc/inject.js"}},
            {"type":"csp-violation","body":{"documentURL":"https://hub.example/","effectiveDirective":"style-src-elem","blockedURL":"inline","sourceFile":"moz-extension://x/content.js"}},
            {"type":"deprecation","body":{"id":"x"}}
        ]"#;
        let v = parse(body);
        assert_eq!(
            v,
            vec![Violation {
                directive: "script-src-elem".into(),
                blocked: "inline".into(),
                section: "/diary".into(),
                source: String::new(),
                sample: "alert(1)".into()
            }]
        );
    }

    #[test]
    fn the_scrollbar_style_of_telegram_is_not_a_violation() {
        let report = |sample: &str| {
            format!(
                r#"{{"csp-report":{{"document-uri":"https://hub.example/","effective-directive":"style-src-elem","blocked-uri":"inline","script-sample":"{sample}"}}}}"#
            )
        };
        assert!(parse(report(" ::-webkit-scrollbar {  border-radius: 5").as_bytes()).is_empty());
        assert_eq!(parse(report("body { display: none }").as_bytes()).len(), 1);
    }

    #[test]
    fn garbage_and_overlong_values_do_not_break_parsing() {
        assert!(parse(b"not json").is_empty());
        assert!(parse(b"{}").is_empty());
        let long = "a".repeat(500);
        let body = format!(
            r#"{{"csp-report":{{"document-uri":"https://hub.example/{long}","effective-directive":"{long}","blocked-uri":"eval","script-sample":"{long}"}}}}"#
        );
        let v = parse(body.as_bytes());
        assert_eq!(v[0].directive, "unknown");
        assert_eq!(v[0].blocked, "eval");
        assert!(v[0].section.len() <= 41);
        assert_eq!(v[0].sample.chars().count(), 80);
    }
}
