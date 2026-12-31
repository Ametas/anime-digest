//! Печатает OpenAPI-спецификацию в YAML. `make gen` пишет её в `contracts/openapi.yaml`.

use anime_publisher::openapi::contract;

fn main() {
    print!("{}", contract().to_yaml().expect("serialize openapi"));
}
