//! Контракт: `contracts/openapi.yaml` обязан совпадать со спецификацией, которую отдаёт код.
//! Если тест упал, выполните `make gen` и закоммитьте результат.

use anime_api::openapi::ApiDoc;
use utoipa::OpenApi;

#[test]
fn committed_openapi_matches_the_code() {
    let generated = ApiDoc::openapi().to_yaml().expect("serialize openapi");
    let committed = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../contracts/openapi.yaml"
    ))
    .expect("contracts/openapi.yaml");
    assert!(
        generated == committed,
        "contracts/openapi.yaml устарел: выполните `make gen` и закоммитьте результат"
    );
}

/// Обратная совместимость контракта: всё, что было в спецификации до слоя источников (`tests/fixtures/contract_baseline.json`,
/// снимок коммита f564b98), осталось на месте: эндпоинты, поля ответов с прежними типами, а у тел запросов не появилось новых
/// обязательных полей. Новые поля и эндпоинты — только добавления. Старый клиент (боты на прежнем `apiclient`) продолжает работать.
#[test]
fn openapi_stays_backward_compatible_with_the_baseline() {
    /// Тип поля: строка, первый не-null из массива (`[string, null]`), `$ref` для ссылок и композиций, иначе `any`.
    fn kind_of(v: &serde_json::Value) -> String {
        match &v["type"] {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Array(a) => a
                .iter()
                .filter_map(|x| x.as_str())
                .find(|x| *x != "null")
                .unwrap_or("any")
                .to_string(),
            _ if v["$ref"].is_string()
                || v["allOf"].is_array()
                || v["oneOf"].is_array()
                || v["anyOf"].is_array() =>
            {
                "$ref".to_string()
            }
            _ => "any".to_string(),
        }
    }
    use serde_json::Value;
    let baseline: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/contract_baseline.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let current: Value = serde_json::to_value(ApiDoc::openapi()).unwrap();

    for op in baseline["operations"].as_array().unwrap() {
        let (method, path) = op.as_str().unwrap().split_once(' ').unwrap();
        assert!(
            current["paths"][path][method.to_lowercase()].is_object(),
            "эндпоинт {op} пропал из контракта"
        );
    }
    for (name, old) in baseline["schemas"].as_object().unwrap() {
        let new = &current["components"]["schemas"][name];
        assert!(new.is_object(), "схема {name} пропала");
        for (prop, ty) in old["properties"].as_object().unwrap() {
            let np = &new["properties"][prop];
            assert!(np.is_object(), "поле {name}.{prop} пропало");
            let new_ty = kind_of(np);
            let old_ty = ty.as_str().unwrap();
            assert!(
                old_ty == new_ty || old_ty == "any" || new_ty == "any",
                "тип поля {name}.{prop} изменился: {old_ty} → {new_ty}"
            );
        }
        if old["request"].as_bool() == Some(true) {
            let old_req: Vec<&str> = old["required"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            for r in new["required"].as_array().into_iter().flatten() {
                assert!(
                    old_req.contains(&r.as_str().unwrap()),
                    "в теле запроса {name} появилось новое обязательное поле {r}"
                );
            }
        }
    }
}
