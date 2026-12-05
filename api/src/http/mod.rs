//! Сквозные части HTTP: идентификатор запроса, лимиты, извлекатели с ошибками в формате problem+json.

pub mod extract;
pub mod rate_limit;
pub mod request_id;
pub mod security_headers;
