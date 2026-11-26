//! Печатает OpenAPI-спецификацию в YAML. `make gen` пишет её в `contracts/openapi.yaml`.

use anime_api::openapi::ApiDoc;
use utoipa::OpenApi;

fn main() {
    print!(
        "{}",
        ApiDoc::openapi().to_yaml().expect("serialize openapi")
    );
}
