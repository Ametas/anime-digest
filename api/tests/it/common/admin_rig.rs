//! Общий стенд для тестов админских функций с моделями (арена, теги): настоящая админская сессия, заглушка поставщиков моделей (Anthropic и
//! Gemini на одном сервере по разным путям), заглушка Telegram и владелец-администратор с дневником.

use axum::http::Method;
use serde_json::{Value, json};
use sqlx::PgPool;

use super::admin_session::{app_with_telegram_and, marker};
use super::mock::{Mock, Reply};
use super::shiki::Fixture;
use super::{Resp, TestApp};

pub const ADMIN_TG: i64 = 4242;
pub const GEMINI: &str = "gemini:g-test";
pub const SONNET: &str = "claude-sonnet-5-5";

/// Ответ Anthropic с текстом и расходом токенов.
pub fn anthropic(text: &str, usage: Value) -> Reply {
    Reply::json(&json!({"content": [{"type": "text", "text": text}], "stop_reason": "end_turn", "usage": usage}).to_string())
}

/// Ответ Gemini с текстом.
pub fn gemini(text: &str) -> Reply {
    Reply::json(
        &json!({"candidates": [{"content": {"parts": [{"text": text}]}, "finishReason": "STOP"}],
                "usageMetadata": {"promptTokenCount": 200, "candidatesTokenCount": 50}})
        .to_string(),
    )
}

pub struct Rig {
    pub app: TestApp,
    pub llm: Mock,
    pub cookie: String,
    /// Сессия сайта того же человека: ей сайт ходит в `/v1/me/*`.
    pub site: String,
    pub owner: i64,
}

/// Администратор вошёл на сайт и поднялся до админской сессии. Модели: Sonnet (по ключу Anthropic) и Gemini; поставщики — сервер-заглушка.
pub async fn rig(pool: PgPool, extra: &[(&str, &str)]) -> Rig {
    let llm = Mock::start().await;
    let mut vars = vec![
        ("ANTHROPIC_API_KEY", "sk-test-anthropic"),
        ("ANTHROPIC_BASE_URL", llm.url.as_str()),
        ("ARENA_ANTHROPIC_MODELS", SONNET),
        ("GEMINI_API_KEY", "g-test-key"),
        ("GEMINI_MODEL", "g-test"),
        ("GEMINI_BASE_URL", llm.url.as_str()),
    ];
    vars.extend_from_slice(extra);
    let (app, tg) = app_with_telegram_and(pool, "creator", &vars).await;
    // заглушка Telegram должна жить, пока идёт тест: тесты короткие, поэтому просто не освобождаем её
    std::mem::forget(tg);
    let site = app.site_sign_in(ADMIN_TG).await;
    let cookie = app.elevate(&site).await;
    let owner: i64 = sqlx::query_scalar(
        "select user_id from hub.identities where provider = 'telegram' and external_id = $1",
    )
    .bind(ADMIN_TG.to_string())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    Rig {
        app,
        llm,
        cookie,
        site,
        owner,
    }
}

impl Rig {
    /// Тайтл каталога и запись в дневнике владельца (просмотрено, оценка).
    pub async fn seed_diary(
        &self,
        shiki_id: i64,
        name_orig: &str,
        name_ru: &str,
        rating: i16,
    ) -> i64 {
        let title = self
            .app
            .seed(&Fixture::new(shiki_id, name_orig, name_ru, "released"))
            .await;
        sqlx::query("insert into diary.entries (user_id, title_id, status, rating) values ($1, $2, 'completed', $3)")
            .bind(self.owner)
            .bind(title)
            .bind(rating)
            .execute(&self.app.pool)
            .await
            .unwrap();
        title
    }

    /// Тайтл каталога с описанием, видимый и популярный: годится в случайную выборку и в боевую разметку.
    pub async fn catalog_title(&self, shiki: i64, members: i32) -> i64 {
        let id = self
            .app
            .seed(&Fixture::new(
                shiki,
                &format!("Cat {shiki}"),
                &format!("Каталог {shiki}"),
                "released",
            ))
            .await;
        sqlx::query("update catalog.titles set description = $2, kind = 'tv', members = $3 where id = $1")
            .bind(id)
            .bind("Длинное описание тайтла, которого хватает для разметки: герои, сюжет, мир и всё остальное, что надо знать.")
            .bind(members)
            .execute(&self.app.pool)
            .await
            .unwrap();
        id
    }

    /// Очередь ответов заглушки: отдельно Anthropic и Gemini.
    pub fn script(&self, anthropic_replies: Vec<Reply>, gemini_replies: Vec<Reply>) {
        self.llm.on("POST /v1/messages", anthropic_replies);
        self.llm.on("generateContent", gemini_replies);
    }

    pub async fn post(&self, path: &str, body: Value) -> Resp {
        self.app.send(path, &self.cookie, Some(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Resp {
        self.app
            .session_call(Method::PUT, path, Some(&self.cookie), &marker(), Some(body))
            .await
    }

    pub async fn get(&self, path: &str) -> Resp {
        self.app
            .session_call(Method::GET, path, Some(&self.cookie), &[], None)
            .await
    }

    /// Тела запросов, дошедших до заглушки поставщика по пути, содержащему `pattern`.
    pub fn requests(&self, pattern: &str) -> Vec<Value> {
        self.llm
            .seen()
            .iter()
            .filter(|s| format!("{} {}", s.method, s.path).contains(pattern))
            .map(|s| serde_json::from_str(&s.body).unwrap())
            .collect()
    }
}
