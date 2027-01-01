//! Визиты таблицей CSV: чтобы свести их с отчётами Google по дням, страницам входа и источникам (`docs/analytics.md`).
//! Строка на визит. Кто именно приходил (имя, Telegram id, номер гостя), в файл не попадает: он уходит из админки.

use chrono::NaiveDateTime;
use sqlx::{FromRow, PgPool};

use super::report::{Audience, VisitReportQuery, period, skipped, start};
use crate::{
    error::ApiError,
    services::{
        catalog::{public::page, slug::slug},
        providers::MediaType,
    },
};

const HEADER: [&str; 18] = [
    "Дата Google (тихоокеанская)",
    "Дата (Москва)",
    "Время (Москва)",
    "Кто",
    "Повторный",
    "Источник",
    "Сайт",
    "Метка",
    "Страна",
    "Устройство",
    "Браузер",
    "Система",
    "Страница входа",
    "Адрес входа",
    "Страница выхода",
    "Просмотры",
    "Действия",
    "Секунды",
];

#[derive(FromRow)]
struct Row {
    pacific: NaiveDateTime,
    moscow: NaiveDateTime,
    guest: bool,
    repeated: bool,
    source: String,
    referrer: String,
    tag: String,
    country: Option<String>,
    device: String,
    browser: String,
    os: String,
    entry_page: String,
    exit_page: String,
    views: i32,
    actions: i32,
    seconds: i32,
    /// Тайтл первой открытой страницы, если это страница тайтла и он виден.
    title_id: Option<i64>,
    media_type: Option<String>,
    name_orig: Option<String>,
}

/// Поле CSV. Сайт и метку присылает браузер, поэтому начало формулы табличного редактора обезвреживаем.
fn field(value: &str) -> String {
    let guard = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        "'"
    } else {
        ""
    };
    if value.contains([',', ';', '"', '\n', '\r']) {
        format!("\"{guard}{}\"", value.replace('"', "\"\""))
    } else {
        format!("{guard}{value}")
    }
}

fn line<'a>(out: &mut String, values: impl IntoIterator<Item = &'a str>) {
    let fields: Vec<String> = values.into_iter().map(field).collect();
    out.push_str(&fields.join(","));
    out.push_str("\r\n");
}

/// Те же отборы, что у сводки. Начинается с BOM: без него Excel читает русские буквы неверно.
pub async fn csv(db: &PgPool, q: &VisitReportQuery) -> Result<String, ApiError> {
    let from = start(db, period(q.days)?).await?;
    let skip = skipped(db, q.staff).await?;
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select v.started_at at time zone 'America/Los_Angeles' as pacific, v.started_at at time zone 'Europe/Moscow' as moscow,
             v.user_id is null as guest, v.repeated, v.source, v.referrer, v.tag, v.country, v.device, v.browser, v.os,
             v.entry_page, v.exit_page, v.views, v.actions, v.seconds, t.id as title_id, t.media_type, t.name_orig
         from hub.site_visits v
         left join lateral (select h.title_id from hub.site_hits h where h.visit_id=v.id and h.kind='view' order by h.id limit 1) e on true
         left join catalog.titles t on t.id=e.title_id and ",
        visible_any!("t"),
        " where v.started_at>=$1 and ($2='all' or ($2='user')=(v.user_id is not null)) and (v.user_id is null or v.user_id<>all($3))
         order by v.started_at, v.id"
    ))
    .bind(from)
    .bind(Audience::code(q.who))
    .bind(&skip)
    .fetch_all(db)
    .await?;
    let mut out = String::from('\u{feff}');
    line(&mut out, HEADER);
    for r in rows {
        let address = match (r.title_id, &r.media_type, &r.name_orig) {
            (Some(id), Some(media), Some(name)) => {
                page::path(MediaType::from_column(media), id, &slug(name))
            }
            _ => r.entry_page.clone(),
        };
        line(
            &mut out,
            [
                r.pacific.format("%Y-%m-%d").to_string().as_str(),
                r.moscow.format("%Y-%m-%d").to_string().as_str(),
                r.moscow.format("%H:%M").to_string().as_str(),
                if r.guest {
                    "гость"
                } else {
                    "вошедший"
                },
                if r.repeated { "да" } else { "нет" },
                &r.source,
                &r.referrer,
                &r.tag,
                r.country.as_deref().unwrap_or_default(),
                &r.device,
                &r.browser,
                &r.os,
                &r.entry_page,
                &address,
                &r.exit_page,
                &r.views.to_string(),
                &r.actions.to_string(),
                &r.seconds.to_string(),
            ],
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::field;

    #[test]
    fn a_field_is_quoted_and_never_starts_a_formula() {
        assert_eq!(field("google.com"), "google.com");
        assert_eq!(field("a,\"b\""), "\"a,\"\"b\"\"\"");
        assert_eq!(field("-1+1"), "'-1+1");
        assert_eq!(field("=1;2"), "\"'=1;2\"");
    }
}
