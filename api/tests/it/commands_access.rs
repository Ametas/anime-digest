//! Команды дневника: кому они доступны, квоты, размер, коды ответов и то, что слова человека нигде не остаются
//! (`docs/voice-commands.md`, «Закрытая проверка и запуск», «Разбор и граница приватности»).

use std::{
    io::Write,
    sync::{Arc, Mutex},
};

use axum::http::Method;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{
    TOK_ADMIN, TOK_DIARY, TestApp,
    admin_session::app_with_telegram,
    commands::{SPEAKER, Stand, Talk},
};

const ACCESS: &str = "/v1/me/diary/commands";
const PREVIEW: &str = "/v1/me/diary/commands/preview";

async fn switch(app: &TestApp, key: &str, on: bool) {
    let path = format!("/v1/admin/features/{key}");
    let body = Some(json!({"enabled": on}));
    let r = app
        .call(Method::PUT, &path, Some(TOK_ADMIN), None, body)
        .await;
    assert_eq!(r.status, 200, "{key}");
}

/// Доступ как его видит человек: `None` — 404 на обеих ручках, иначе `voice`.
async fn access(app: &TestApp) -> Option<bool> {
    let got = app.get(ACCESS, TOK_DIARY, SPEAKER).await;
    let body = json!({"lang": "ru", "text": "отмена"});
    let preview = app.post(PREVIEW, TOK_DIARY, SPEAKER, body).await;
    for r in [&got, &preview] {
        assert_eq!(r.headers["cache-control"], "no-store");
    }
    assert_eq!(got.status, preview.status, "обе ручки отвечают одинаково");
    (got.status == 200).then(|| got.body["voice"].as_bool().unwrap())
}

/// Ключи: проверка, всем, голос → что видят администратор и остальные.
#[sqlx::test]
async fn three_switches_decide_who_sees_the_commands(pool: PgPool) {
    for (preview, all, voice, admin_sees, others_see) in [
        (false, false, false, None, None),
        (false, false, true, None, None),
        (true, false, false, Some(true), None),
        (true, false, true, Some(true), None),
        (false, true, false, Some(false), Some(false)),
        (true, true, false, Some(true), Some(false)),
        (false, true, true, Some(true), Some(true)),
        (true, true, true, Some(true), Some(true)),
    ] {
        for (role, want) in [("administrator", admin_sees), ("member", others_see)] {
            let (app, tg) = app_with_telegram(pool.clone(), role).await;
            switch(&app, "diary_commands_preview", preview).await;
            switch(&app, "diary_commands", all).await;
            switch(&app, "diary_commands_voice", voice).await;
            let case = format!("{role}: проверка {preview}, всем {all}, голос {voice}");
            assert_eq!(access(&app).await, want, "{case}");
            // Telegram спрашиваем только при включённой проверке и пока общие ключи не ответили
            assert_eq!(!tg.seen().is_empty(), preview && !(all && voice), "{case}");
        }
    }
}

#[sqlx::test]
async fn a_closed_check_looks_like_a_switched_off_feature(pool: PgPool) {
    let (app, tg) = app_with_telegram(pool.clone(), "member").await;
    let off = app.get(ACCESS, TOK_DIARY, SPEAKER).await;
    switch(&app, "diary_commands_preview", true).await;
    let closed = app.get(ACCESS, TOK_DIARY, SPEAKER).await;
    assert_eq!((closed.status, closed.code()), (off.status, off.code()));
    assert_eq!(closed.body["detail"], off.body["detail"]);
    assert_eq!(tg.seen().len(), 1);
    // сбой Telegram — не администратор
    let (app, tg) = app_with_telegram(pool, "administrator").await;
    drop(tg);
    switch(&app, "diary_commands_preview", true).await;
    app.providers.config().diary_commands_preview.set(true);
    let without_login = app.call(Method::GET, ACCESS, None, None, None).await;
    assert_eq!(without_login.status, 401);
    assert_eq!(without_login.headers["cache-control"], "no-store");
}

#[sqlx::test]
async fn access_describes_the_limits(pool: PgPool) {
    let app = TestApp::new(pool).await;
    switch(&app, "diary_commands", true).await;
    let mut body = app.get(ACCESS, TOK_DIARY, SPEAKER).await.body;
    let mascot = body["mascot"].take();
    assert!(["aya", "rei", "yuki", "kai"].contains(&mascot.as_str().unwrap()));
    assert_eq!(
        body,
        json!({"languages": ["ru", "en"], "mascot": null, "voice": false, "max_chars": 500, "max_rows": 5, "max_options": 5,
               "requests_per_minute": 30})
    );
}

#[sqlx::test]
async fn bad_requests_are_refused_without_quoting_them(pool: PgPool) {
    let stand = Stand::documented(pool, true).await;
    let talk = Talk::new(&stand).await;
    let row = |id: &str, title: i64| json!({"id": id, "title_id": title, "intent": {"progress": 3}, "before": null, "updated_at": null, "included": true});
    let rows = |rows: Vec<Value>, edit: Value| json!({"lang": "ru", "edit": edit, "draft": {"rows": rows}});
    let refresh = json!({"refresh": true});
    let season = json!({"id": "r1", "code": "choose_season", "query": "Фрирен", "intent": {"delta": 2}, "value": null,
                        "options": [{"title_id": 101}, {"title_id": 102}]});
    let asked = |edit: Value| json!({"lang": "ru", "edit": edit, "draft": {"questions": [season]}});
    for (body, why) in [
        (json!({"lang": "uk", "text": "секрет"}), "украинский"),
        (
            json!({"lang": "секрет", "text": "секрет"}),
            "неизвестный язык",
        ),
        (json!({"lang": "ru"}), "ни текста, ни правки"),
        (json!({"lang": "ru", "text": "  "}), "пустой текст"),
        (
            json!({"lang": "ru", "text": "я".repeat(501)}),
            "длинный текст",
        ),
        (
            json!({"lang": "ru", "text": "секрет", "секрет": 1}),
            "лишнее поле",
        ),
        (
            json!({"lang": "ru", "edit": refresh}),
            "правка без черновика",
        ),
        (
            json!({"lang": "ru", "text": "да", "edit": refresh, "draft": {}}),
            "и текст, и правка",
        ),
        (
            rows(vec![row("r1", 101), row("r1", 102)], refresh.clone()),
            "номера повторяются",
        ),
        (
            rows(vec![row("секрет", 101)], refresh.clone()),
            "чужой номер",
        ),
        (
            rows(
                (1..7).map(|n| row(&format!("r{n}"), n)).collect(),
                refresh.clone(),
            ),
            "шесть строк",
        ),
        (
            rows(
                vec![row("r1", 101)],
                json!({"id": "r2", "set": {"progress": 1}}),
            ),
            "нет такой строки",
        ),
        (
            rows(vec![row("r1", 101)], json!({"id": "r1", "set": {}})),
            "пустая правка",
        ),
        (
            rows(
                vec![row("r1", 101)],
                json!({"id": "r1", "set": {"progress": 1, "delta": 1}}),
            ),
            "два числа",
        ),
        (
            rows(vec![row("r1", 101)], json!({"id": "r1", "choice": "skip"})),
            "не спрашивали",
        ),
        (
            rows(
                vec![row("r1", 101)],
                json!({"id": "r1", "set": {"progress": 1}, "choice": "skip"}),
            ),
            "две формы",
        ),
        (
            asked(json!({"id": "r1", "select": {"title_id": 303}})),
            "варианта не было",
        ),
        (
            asked(json!({"id": "r1", "select": {"source": "shikimori", "external_id": "1"}})),
            "источник не предлагали",
        ),
        (
            asked(json!({"id": "r1", "choice": "complete"})),
            "действие вместо тайтла",
        ),
    ] {
        let r = talk.send(body).await;
        assert_eq!(
            (r.status.as_u16(), r.code()),
            (400, "invalid_payload"),
            "{why}: {}",
            r.body
        );
        assert!(!r.body.to_string().contains("секрет"), "{why}: {}", r.body);
        assert_eq!(r.headers["cache-control"], "no-store");
    }
    let ok = json!({"lang": "ru", "text": "я".repeat(500)});
    assert_eq!(talk.send(ok).await.status, 200, "граница длины");
    let big = json!({"lang": "ru", "text": "я", "draft": {"focus": "r".repeat(32 * 1024)}});
    assert_eq!(talk.send(big).await.status, 413);
}

#[sqlx::test]
async fn thirty_requests_a_minute_for_one_person(pool: PgPool) {
    let app = TestApp::new(pool).await;
    switch(&app, "diary_commands", true).await;
    // окно лимитера фиксированное: не начинаем серию на границе двух минут
    let left = 60 - chrono::Utc::now().timestamp().rem_euclid(60);
    if left <= 5 {
        tokio::time::sleep(std::time::Duration::from_secs(left as u64)).await;
    }
    let body = || json!({"lang": "ru", "text": "отмена"});
    for _ in 0..30 {
        assert_eq!(
            app.post(PREVIEW, TOK_DIARY, SPEAKER, body()).await.status,
            200
        );
    }
    let r = app.post(PREVIEW, TOK_DIARY, SPEAKER, body()).await;
    assert_eq!((r.status.as_u16(), r.code()), (429, "rate_limited"));
    assert!(r.headers.contains_key("retry-after"));
    assert_eq!(
        app.post(PREVIEW, TOK_DIARY, SPEAKER + 1, body())
            .await
            .status,
        200
    );
    assert_eq!(
        app.get(ACCESS, TOK_DIARY, SPEAKER).await.status,
        200,
        "доступ квоту не тратит"
    );
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Все таблицы с числом строк и тем, встречается ли в них слово.
async fn tables(db: &PgPool, word: &str) -> Vec<(String, i64, bool)> {
    let names: Vec<String> = sqlx::query_scalar(
        "select format('%I.%I', schemaname, relname) from pg_stat_user_tables order by 1",
    )
    .fetch_all(db)
    .await
    .unwrap();
    let mut out = Vec::new();
    for name in names {
        let sql = format!(
            "select count(*), coalesce(bool_or(x::text ilike '%' || $1 || '%'), false) from {name} x"
        );
        let (rows, found) = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(word)
            .fetch_one(db)
            .await
            .unwrap();
        out.push((name, rows, found));
    }
    out
}

#[sqlx::test]
async fn a_command_leaves_no_trace(pool: PgPool) {
    const WORD: &str = "Абракадаброид";
    let stand = Stand::documented(pool, true).await;
    let mut talk = Talk::new(&stand).await;
    talk.app.get(ACCESS, TOK_DIARY, SPEAKER).await;
    let before = tables(&stand.db, WORD).await;
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let guard = tracing::subscriber::set_default(subscriber);
    talk.say(&format!("{WORD} в планы, ещё две серии Фрирен"))
        .await;
    talk.say(&format!("нет, {WORD}")).await;
    talk.edit(json!({"id": "r1", "query": WORD, "year": 1998}))
        .await;
    talk.edit(json!({"id": "r2", "select": {"title_id": 101}}))
        .await;
    let broken = talk.send(json!({"lang": WORD, "text": WORD})).await;
    drop(guard);
    assert!(!broken.body.to_string().contains(WORD));
    let after = tables(&stand.db, WORD).await;
    assert_eq!(after, before, "ни записей, ни событий, ни текста");
    assert!(after.iter().all(|(_, _, found)| !found));
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("/v1/me/diary/commands/preview"), "журнал пуст");
    assert!(
        !log.to_lowercase().contains(&WORD.to_lowercase()),
        "слово в журнале"
    );

    let mut redis = talk.app.redis.clone();
    let pattern = format!("{}*", talk.app.config.rate.prefix);
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(pattern)
        .query_async(&mut redis)
        .await
        .unwrap();
    for key in keys {
        assert!(key.contains("rl:"), "в Redis только счётчики квот: {key}");
    }
}
