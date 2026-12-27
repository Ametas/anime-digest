//! Подключения моделей: переименование, сохранность ключа, цены и учёт расходов.
use crate::common::{
    admin_rig::{Rig, rig},
    mock::{Mock, Reply},
};
use anime_api::services::llm::{
    ChatRequest, Llm, LlmConfig, Role, Spent, Turn, Usage, registry, usage,
};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

const PATH: &str = "/v1/admin/arena/connections";
const MASTER: (&str, &str) = (
    "LLM_MASTER_KEY",
    "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=",
);
const KEY: &str = "sk-long-enough-secret-a1b2";

fn cheap() -> Value {
    json!({"id":"cheap","protocol":"openai","endpoint":"https://shop.example/v1","models":["ds"],"api_key":KEY})
}
async fn active(rig: &Rig, db: &PgPool) -> Llm {
    registry::load(db, &Llm::new(rig.app.config.llm.clone()))
        .await
        .unwrap()
}
fn spent(connection: &str, model: &str, purpose: &'static str, cost: Option<f64>) -> Spent {
    Spent {
        connection: connection.into(),
        key_tail: "a1b2".into(),
        model: model.into(),
        purpose,
        ok: true,
        usage: Usage {
            input: 1_000_000,
            output: 100_000,
            cache_read: 0,
            cache_write: 0,
        },
        cost,
    }
}

#[sqlx::test]
async fn the_key_survives_edits_and_a_rename(db: PgPool) {
    let rig = rig(db.clone(), &[MASTER]).await;
    assert_eq!(rig.put(PATH, cheap()).await.status, StatusCode::OK);
    // правка моделей и цен с пустым полем ключа
    let mut body = cheap();
    body["api_key"] = Value::Null;
    body["models"] = json!(["ds", "ds-pro"]);
    body["prices"] = json!({"ds":{"input":1.0,"output":2.0}});
    let saved = rig.put(PATH, body.clone()).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(
        active(&rig, &db).await.config().gateways["cheap:ds"].key,
        KEY
    );
    let item = |b: &Value| {
        b["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["from_env"] == false)
            .unwrap()
            .clone()
    };
    assert_eq!(item(&saved.body)["key_tail"], "a1b2");
    assert!(!saved.body.to_string().contains(KEY));

    // на модель ссылаются настройки, арена и расходы
    for (url, m) in [("digest-model", "cheap:ds"), ("site-model", "cheap:ds-pro")] {
        let r = rig
            .put(&format!("/v1/admin/arena/{url}"), json!({"model":m}))
            .await;
        assert_eq!(r.status, StatusCode::OK);
    }
    sqlx::query("update hub.editorial_rubrics set model='cheap:ds' where code='news'")
        .execute(&db)
        .await
        .unwrap();
    // похожее имя чужого подключения не трогаем
    sqlx::query("update hub.editorial_rubrics set model='cheaper:ds' where code='focus'")
        .execute(&db)
        .await
        .unwrap();
    usage::record(&db, &spent("cheap", "cheap:ds", "site", Some(0.5)))
        .await
        .unwrap();
    usage::record(&db, &spent("main", "main:ds", "site", Some(0.25)))
        .await
        .unwrap();

    body["previous"] = json!("cheap");
    body["id"] = json!("main");
    let renamed = rig.put(PATH, body.clone()).await;
    assert_eq!(renamed.status, StatusCode::OK, "{}", renamed.body);
    assert!(!renamed.body.to_string().contains("cheap:"));
    assert_eq!(renamed.body["digest_model"], "main:ds");
    let llm = active(&rig, &db).await;
    assert_eq!(llm.config().gateways["main:ds"].key, KEY);
    assert!(llm.config().model("cheap:ds").is_none());
    let settings = rig.get("/v1/admin/arena/settings").await.body;
    assert_eq!(settings["site_model"], "main:ds-pro");
    let rubrics: Vec<String> = sqlx::query_scalar(
        "select model from hub.editorial_rubrics where model is not null order by 1",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(rubrics, ["cheaper:ds", "main:ds"]);
    let spend = rig.get("/v1/admin/arena/usage?days=7").await.body;
    assert_eq!(spend["models"].as_array().unwrap().len(), 1);
    assert_eq!(spend["models"][0]["spend"]["cost"], 0.75);
    // повтор того же запроса: прежнего имени уже нет
    body["id"] = json!("other");
    assert_eq!(rig.put(PATH, body).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn a_rename_does_not_take_a_busy_name_and_hides_the_env_connection(db: PgPool) {
    let rig = rig(
        db.clone(),
        &[
            MASTER,
            ("DEEPSEEK_API_KEY", KEY),
            ("DEEPSEEK_MODEL", "ds"),
            ("DEEPSEEK_PRICE_IN", "1"),
            ("DEEPSEEK_PRICE_OUT", "2"),
        ],
    )
    .await;
    assert_eq!(rig.put(PATH, cheap()).await.status, StatusCode::OK);
    let mut body = json!({"id":"cheap","previous":"deepseek","protocol":"openai","endpoint":"https://api.deepseek.com","models":["ds"]});
    assert_eq!(
        rig.put(PATH, body.clone()).await.status,
        StatusCode::CONFLICT
    );
    body["id"] = json!("main");
    let r = rig.put(PATH, body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let llm = active(&rig, &db).await;
    assert_eq!(llm.config().gateways["main:ds"].key, KEY);
    assert!(
        llm.config().model("deepseek:ds").is_none(),
        "ключ из окружения не возвращается под старым именем"
    );
    // дайджест без явного выбора брал deepseek: выбор закреплён за новым именем
    assert_eq!(r.body["digest_model"], "main:ds");
    // встроенные имена нужны истории Claude
    let native = json!({"id":"mine","previous":"anthropic","protocol":"openai","endpoint":"https://api.anthropic.com","models":["x"],"api_key":KEY});
    assert_eq!(rig.put(PATH, native).await.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn spending_is_summed_by_key_model_and_purpose(db: PgPool) {
    let rig = rig(db.clone(), &[MASTER]).await;
    let mut body = cheap();
    for bad in [
        json!({"other":{"input":1.0,"output":1.0}}),
        json!({"ds":{"input":-1.0,"output":1.0}}),
    ] {
        body["prices"] = bad;
        assert_eq!(
            rig.put(PATH, body.clone()).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    body["prices"] = json!({});
    assert_eq!(rig.put(PATH, body.clone()).await.status, StatusCode::OK);
    usage::record(&db, &spent("cheap", "cheap:ds", "site", None))
        .await
        .unwrap();
    usage::record(&db, &spent("cheap", "cheap:ds", "channel", None))
        .await
        .unwrap();
    let failed = Spent {
        ok: false,
        usage: Usage::default(),
        ..spent("cheap", "cheap:ds", "channel", None)
    };
    usage::record(&db, &failed).await.unwrap();
    usage::record(&db, &spent("claude", "claude", "arena", Some(3.0)))
        .await
        .unwrap();
    sqlx::query("insert into arena.llm_usage(day,connection,model,purpose,priced,requests,cost) values(current_date-40,'old','old:x','tags',true,5,9)")
        .execute(&db)
        .await
        .unwrap();

    let url = "/v1/admin/arena/usage?days=30";
    let r = rig.get(url).await.body;
    assert_eq!(r["by_day"].as_array().unwrap().len(), 30);
    // цены нет: расход неизвестен, а не равен нулю
    assert_eq!(
        (
            &r["total"]["cost"],
            &r["total"]["unpriced"],
            &r["total"]["failures"]
        ),
        (&json!(3.0), &json!(2), &json!(1))
    );
    // цену указали позже: прошлые запросы оцениваются по ней
    body["api_key"] = Value::Null;
    body["prices"] = json!({"ds":{"input":0.5,"output":5.0}});
    assert_eq!(rig.put(PATH, body).await.status, StatusCode::OK);
    let r = rig.get(url).await.body;
    assert_eq!(
        (
            &r["total"]["cost"],
            &r["total"]["unpriced"],
            &r["total"]["requests"]
        ),
        (&json!(5.0), &json!(0), &json!(4))
    );
    assert_eq!(r["models"][0]["model"], "claude");
    assert_eq!(
        (
            &r["models"][1]["key_tail"],
            &r["models"][1]["spend"]["cost"]
        ),
        (&json!("a1b2"), &json!(2.0))
    );
    let purposes: Vec<_> = r["purposes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["purpose"].as_str().unwrap())
        .collect();
    assert_eq!(purposes, ["arena", "channel", "site"]);
    assert_eq!(
        rig.get("/v1/admin/arena/usage?days=90").await.body["total"]["requests"],
        9
    );
    assert_eq!(
        rig.get("/v1/admin/arena/usage?days=0").await.status,
        StatusCode::BAD_REQUEST
    );
}

#[sqlx::test]
async fn every_request_of_the_client_reaches_the_counter(db: PgPool) {
    let mock = Mock::start().await;
    mock.on("POST /v1/chat/completions", vec![
        Reply::json(&json!({"choices":[{"message":{"content":"да"},"finish_reason":"stop"}],"usage":{"prompt_tokens":100,"completion_tokens":10}}).to_string()),
        Reply::status(400),
    ]);
    let url = format!("{}/v1", mock.url);
    let vars = [
        ("DEEPSEEK_API_KEY", KEY),
        ("DEEPSEEK_MODEL", "ds"),
        ("DEEPSEEK_BASE_URL", &url),
        ("DEEPSEEK_PRICE_IN", "1000"),
        ("DEEPSEEK_PRICE_OUT", "1000"),
    ];
    let cfg = LlmConfig::from_vars(&|k| {
        vars.iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v.to_string())
    })
    .unwrap();
    let llm = Llm::new(cfg)
        .with_meter(usage::meter(db.clone()))
        .tagged("site");
    let model = llm.config().models[0].clone();
    let ask = ChatRequest {
        pictures: Vec::new(),
        system: vec![],
        turns: vec![Turn {
            role: Role::User,
            text: "?".into(),
        }],
        max_tokens: 100,
        effort: None,
    };
    assert!(llm.chat(&model, &ask).await.is_ok());
    assert!(llm.chat(&model, &ask).await.is_err());
    let read = || async {
        sqlx::query_as::<_, (String, String, String, i64, i64, i64, f64)>(
            "select connection,key_tail,purpose,sum(requests)::bigint,sum(failures)::bigint,sum(input+output)::bigint,sum(cost)::float8 from arena.llm_usage group by 1,2,3",
        )
        .fetch_optional(&db)
        .await
        .unwrap()
    };
    // запись идёт в фоне
    for _ in 0..100 {
        if read().await.is_some_and(|r| r.3 == 2) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(
        read().await.unwrap(),
        (
            "deepseek".into(),
            "a1b2".into(),
            "site".into(),
            2,
            1,
            110,
            0.11
        )
    );
}
