//! Клиент DeepSeek (OpenAI-совместимый протокол) против сервера-заглушки: адрес, заголовок ключа, тело запроса, разбор ответа, ошибки.
//! Для проверки сохранения подписи дайджеста нужен Postgres.

use crate::common;

use anime_api::services::llm::{ChatRequest, Llm, LlmConfig, LlmError, Role, Turn};
use common::mock::{Mock, Reply};

fn llm(mock: &Mock) -> (Llm, anime_api::services::llm::ModelSpec) {
    let vars = [
        ("DEEPSEEK_API_KEY", "sk-test-deepseek"),
        ("DEEPSEEK_MODEL", "deepseek-v4.1-flash-1214-uncensored"),
        ("DEEPSEEK_BASE_URL", &format!("{}/v1", mock.url)),
        ("DEEPSEEK_PRICE_IN", "0.1"),
        ("DEEPSEEK_PRICE_OUT", "0.4"),
        ("DEEPSEEK_RETRY_MS", "1"),
    ];
    let cfg = LlmConfig::from_vars(&|k| {
        vars.iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.to_string())
    })
    .unwrap();
    let model = cfg
        .model("deepseek:deepseek-v4.1-flash-1214-uncensored")
        .unwrap()
        .clone();
    (Llm::new(cfg), model)
}

fn request() -> ChatRequest {
    ChatRequest {
        pictures: Vec::new(),
        system: vec!["Ты друг-знаток аниме.".into()],
        turns: vec![Turn {
            role: Role::User,
            text: "Посоветуй что-нибудь".into(),
        }],
        max_tokens: 300,
        effort: None,
    }
}

#[tokio::test]
async fn the_request_goes_to_chat_completions_with_the_bearer_key_and_the_answer_is_priced() {
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![Reply::json(
            r#"{"choices":[{"message":{"content":"Фрирен.","reasoning_content":"думаю"},"finish_reason":"stop"}],
                "usage":{"prompt_tokens":2000,"completion_tokens":100,"prompt_cache_hit_tokens":1500}}"#,
        )],
    );
    let (llm, model) = llm(&mock);
    let reply = llm.chat(&model, &request()).await.unwrap();
    assert_eq!(reply.text, "Фрирен.");
    assert_eq!(reply.usage.cache_read, 1500);
    assert_eq!(reply.usage.input, 500);
    // 500·0,1 + 100·0,4 + 1500·0,1 (кэш по цене входа) на миллион токенов
    let cost = reply.usage.cost(model.price).unwrap();
    assert!((cost - 0.00024).abs() < 1e-9, "{cost}");
    let seen = mock.seen();
    assert_eq!(seen.len(), 1);
    let auth = seen[0]
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("authorization"))
        .map(|(_, v)| v.as_str());
    assert_eq!(auth, Some("Bearer sk-test-deepseek"));
    let body: serde_json::Value = serde_json::from_str(&seen[0].body).unwrap();
    assert_eq!(body["model"], "deepseek-v4.1-flash-1214-uncensored");
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["messages"][1]["content"], "Посоветуй что-нибудь");
}

#[tokio::test]
async fn a_wrong_key_or_model_is_an_api_error_with_the_status_and_no_key_in_the_text() {
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![Reply {
            status: 403,
            ..Reply::json(r#"{"error":{"code":"model_not_allowed"}}"#)
        }],
    );
    let (llm, model) = llm(&mock);
    let err = llm.chat(&model, &request()).await.unwrap_err();
    assert!(matches!(err, LlmError::Api { status: 403, .. }), "{err}");
    assert!(!err.to_string().contains("sk-test-deepseek"));
}

fn ok_reply() -> Reply {
    Reply::json(
        r#"{"choices":[{"message":{"content":"ок"},"finish_reason":"stop"}],"usage":{"prompt_tokens":10,"completion_tokens":1}}"#,
    )
}

#[tokio::test]
async fn overload_answers_are_retried_until_the_service_recovers() {
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![
            Reply::status(429),
            Reply {
                status: 503,
                ..Reply::json(r#"{"error":"The server is temporarily busy.","retry_after":0}"#)
            },
            ok_reply(),
        ],
    );
    let (llm, model) = llm(&mock);
    let reply = llm.chat(&model, &request()).await.unwrap();
    assert_eq!(reply.text, "ок");
    assert_eq!(
        mock.count("POST /v1/chat/completions"),
        3,
        "две перегрузки и успех"
    );
}

#[tokio::test]
async fn a_service_that_never_recovers_gives_a_transient_error_after_the_attempts_and_a_wrong_key_is_not_retried()
 {
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![Reply::status(503)]);
    let (llm, model) = llm(&mock);
    let err = llm.chat(&model, &request()).await.unwrap_err();
    assert!(err.is_transient(), "{err}");
    assert_eq!(mock.count("POST /v1/chat/completions"), 8);

    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![Reply::status(401)]);
    let (llm, model) = self::llm(&mock);
    let err = llm.chat(&model, &request()).await.unwrap_err();
    assert!(!err.is_transient(), "{err}");
    assert_eq!(
        mock.count("POST /v1/chat/completions"),
        1,
        "неверный ключ повтором не лечится"
    );
}

#[sqlx::test]
async fn digest_prepares_before_delivery_with_slow_model(pool: sqlx::PgPool) {
    // реакции проверяет `channel_reactions.rs`
    sqlx::query("update hub.digest_settings set reactions='never'")
        .execute(&pool)
        .await
        .unwrap();
    use anime_publisher::services::channel_digest::{
        DigestRequest, DigestTest, enqueue, exchange, prepare_one, status,
    };
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions",vec![Reply::json(r#"{"choices":[{"message":{"content":"Планы на вечер? Вспомню через век."},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":9}}"#).slow(std::time::Duration::from_secs(15))]);
    let (client, _) = llm(&mock);
    enqueue(
        &pool,
        "test",
        DigestTest {
            day: None,
            author: Some("Юки".into()),
        },
    )
    .await
    .unwrap();
    let poll = || DigestRequest {
        action: "poll".into(),
        id: 0,
        channel: 0,
        message_id: 0,
        refused: false,
    };
    let work = prepare_one(&pool, &client, common::COVER, None);
    let probe = async {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        assert_eq!(
            status(&pool).await.unwrap().test_state.as_deref(),
            Some("preparing")
        );
        assert!(exchange(&pool, poll()).await.unwrap().task.is_none());
        assert!(
            !prepare_one(&pool, &client, common::COVER, None)
                .await
                .unwrap()
        );
    };
    let (done, ()) = tokio::join!(work, probe);
    assert!(done.unwrap());
    let task = exchange(&pool, poll()).await.unwrap().task.unwrap();
    let md = task.markdown.unwrap();
    // реплика — отдельным абзацем сразу после приветствия, подпись маскота — шапкой таблицы в самом низу
    assert!(
        md.contains("\n\nПланы на вечер? Вспомню через век.\n\n---"),
        "{md}"
    );
    assert!(md.ends_with("\n\n| ❄️ Юки |\n|:---|"), "{md}");
    assert_eq!(status(&pool).await.unwrap().preview.unwrap(), task.caption);
    assert!(exchange(&pool, poll()).await.unwrap().task.is_none());
    assert_eq!(mock.count("POST /v1/chat/completions"), 1);
}

#[tokio::test]
async fn deepseek_messages_uses_the_gateway_auth_and_reads_only_text() {
    use anime_api::services::llm::{Gateway, Protocol};
    let mock = Mock::start().await;
    let answer = || {
        Reply::json(
            r#"{"content":[{"type":"thinking","thinking":"hidden"},{"type":"text","text":"Готово"}],"usage":{"input_tokens":12,"output_tokens":5,"cache_read_input_tokens":9}}"#,
        )
    };
    mock.on("POST /proxy/v1/messages", vec![answer(), answer()]);
    let (client, model) = llm(&mock);
    for (i, (protocol, header, expected)) in [
        (Protocol::Messages, "x-api-key", "gateway-test"),
        (
            Protocol::MessagesBearer,
            "authorization",
            "Bearer gateway-test",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut cfg = client.config().clone();
        cfg.gateways.insert(
            model.id.clone(),
            Gateway {
                protocol,
                endpoint: format!("{}/proxy/v1", mock.url),
                key: "gateway-test".into(),
            },
        );
        let reply = client
            .with_config(cfg)
            .chat(&model, &request())
            .await
            .unwrap();
        assert_eq!(reply.text, "Готово");
        assert_eq!(reply.usage.cache_read, 9);
        let seen = &mock.seen()[i];
        for (k, v) in [(header, expected), ("anthropic-version", "2023-06-01")] {
            assert!(
                seen.headers
                    .iter()
                    .any(|(name, value)| name.eq_ignore_ascii_case(k) && value == v)
            );
        }
        let body: serde_json::Value = serde_json::from_str(&seen.body).unwrap();
        assert!(body["system"].is_string());
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["model"], model.model);
        assert!(body.get("output_config").is_none());
    }
}

/// Вызывающий с коротким сроком получает настоящую ошибку перегрузки, а не «не успела»: пауза до следующей попытки уже не поместилась бы.
#[tokio::test]
async fn an_impatient_caller_sees_the_overload_instead_of_a_timeout() {
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![Reply {
            retry_after: Some(30),
            ..Reply::status(429)
        }],
    );
    let (llm, model) = llm(&mock);
    let started = std::time::Instant::now();
    let err = llm
        .within(std::time::Duration::from_secs(5))
        .chat(&model, &request())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("429"), "{err}");
    assert!(started.elapsed() < std::time::Duration::from_secs(3));
    assert_eq!(mock.seen().len(), 1);
}
