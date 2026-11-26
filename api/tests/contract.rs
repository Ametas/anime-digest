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
