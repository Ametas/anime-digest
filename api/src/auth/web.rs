//! Заглушка под вход пользователя с сайта (Telegram Login Widget или Mini App `initData`).
//!
//! Сейчас не реализовано: сайт вне объёма. Когда дойдёт дело, здесь проверяется подпись
//! (HMAC-SHA256 от токена бота) и из данных извлекается `telegram_id`, после чего дальше
//! по коду пользователь выглядит так же, как при вызове из бота — см. [`super::TelegramUser`].

use axum::http::HeaderMap;

/// Вернёт `telegram_id` пользователя сайта. TODO: реализовать проверку подписи.
pub fn authenticate_web_user(_headers: &HeaderMap) -> Option<i64> {
    None
}
