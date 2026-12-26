//! Проверка данных виджета Telegram Login (https://core.telegram.org/widgets/login#checking-authorization).
//!
//! Алгоритм Telegram: ключ — SHA-256 от токена бота; из полей (кроме `hash`) собирается строка
//! `ключ=значение`, поля отсортированы по ключу и склеены `\n`; `hash` — hex от HMAC-SHA256 этой строки.
//! У миниаппа (`initData`) другой ключ и другой вид данных, он в [`super::init_data`]; строка проверки и срок подписи общие.
//!
//! Модуль чистый: время передаётся снаружи, сети и Redis нет. Защита от повторного предъявления
//! (одноразовость `hash`) живёт рядом с сессиями, в [`super::session`].

use std::collections::BTreeMap;

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

/// Насколько старой может быть подпись (сек). Дольше — вход отклоняется.
pub const MAX_AGE_SECS: i64 = 300;
/// Допуск на расхождение часов: подпись «из будущего» дальше этого отклоняется.
const MAX_SKEW_SECS: i64 = 60;
/// Границы входа: настоящий виджет шлёт около восьми коротких полей.
const MAX_FIELDS: usize = 20;
const MAX_VALUE_LEN: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginError {
    /// Нет обязательных полей, они неверного вида или слишком большие.
    Malformed,
    BadSignature,
    /// Подпись старше [`MAX_AGE_SECS`] или из будущего.
    Expired,
}

impl LoginError {
    /// Короткий код для редиректа на страницу входа (без подробностей наружу).
    pub fn code(self) -> &'static str {
        match self {
            LoginError::Malformed => "malformed",
            LoginError::BadSignature => "signature",
            LoginError::Expired => "expired",
        }
    }
}

/// Проверенные данные пользователя.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramLogin {
    pub telegram_id: i64,
    pub first_name: Option<String>,
    pub username: Option<String>,
    pub auth_date: i64,
    /// Подпись как пришла (нижний регистр): ключ для одноразовости.
    pub hash: String,
}

/// Подпись — ровно 32 байта в hex (64 символа).
fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Сверяет `hash` с подписью остальных полей ключом `secret` и возвращает его в нижнем регистре.
pub(super) fn check_hash(
    secret: &[u8],
    fields: &BTreeMap<String, String>,
) -> Result<String, LoginError> {
    let hash = fields
        .get("hash")
        .ok_or(LoginError::Malformed)?
        .to_ascii_lowercase();
    let expected = hex_decode(&hash).ok_or(LoginError::Malformed)?;
    let check_string = fields
        .iter()
        .filter(|(k, _)| k.as_str() != "hash")
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(check_string.as_bytes());
    // verify_slice сравнивает за постоянное время.
    mac.verify_slice(&expected)
        .map_err(|_| LoginError::BadSignature)?;
    Ok(hash)
}

/// `auth_date` не старше [`MAX_AGE_SECS`] и не из будущего.
pub(super) fn check_age(fields: &BTreeMap<String, String>, now: i64) -> Result<i64, LoginError> {
    let auth_date = fields
        .get("auth_date")
        .and_then(|v| v.parse::<i64>().ok())
        .ok_or(LoginError::Malformed)?;
    if !(-MAX_SKEW_SECS..=MAX_AGE_SECS).contains(&(now - auth_date)) {
        return Err(LoginError::Expired);
    }
    Ok(auth_date)
}

/// Проверяет подпись и свежесть. `fields` — все поля виджета вместе с `hash`, без наших собственных параметров.
pub fn verify(
    bot_token: &str,
    fields: &BTreeMap<String, String>,
    now: i64,
) -> Result<TelegramLogin, LoginError> {
    if fields.len() > MAX_FIELDS || fields.values().any(|v| v.len() > MAX_VALUE_LEN) {
        return Err(LoginError::Malformed);
    }
    let hash = check_hash(&Sha256::digest(bot_token.as_bytes()), fields)?;
    let telegram_id = fields
        .get("id")
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|id| *id > 0)
        .ok_or(LoginError::Malformed)?;
    let auth_date = check_age(fields, now)?;
    Ok(TelegramLogin {
        telegram_id,
        first_name: fields.get("first_name").cloned(),
        username: fields.get("username").cloned(),
        auth_date,
        hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "123456:TEST-bot-token";
    const NOW: i64 = 1_780_000_100;

    /// Значение посчитано отдельно (Python: hmac + hashlib по описанию Telegram), а не этим кодом.
    const KNOWN_HASH: &str = "f8fa2e264925368177fef19157845b3b857615262aa8982c7ffa731050f34447";

    fn fields() -> BTreeMap<String, String> {
        [
            ("auth_date", "1780000000"),
            ("first_name", "Аня"),
            ("id", "42"),
            ("username", "anya"),
            ("hash", KNOWN_HASH),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
    }

    #[test]
    fn accepts_a_signature_computed_by_an_independent_implementation() {
        let login = verify(TOKEN, &fields(), NOW).unwrap();
        assert_eq!(login.telegram_id, 42);
        assert_eq!(login.username.as_deref(), Some("anya"));
        assert_eq!(login.first_name.as_deref(), Some("Аня"));
        assert_eq!(login.hash, KNOWN_HASH);
    }

    #[test]
    fn rejects_a_forged_signature_and_any_tampered_field() {
        // другой токен бота
        assert_eq!(
            verify("999:other", &fields(), NOW),
            Err(LoginError::BadSignature)
        );
        // подменили id: чужой аккаунт с чужой подписью
        let mut f = fields();
        f.insert("id".into(), "43".into());
        assert_eq!(verify(TOKEN, &f, NOW), Err(LoginError::BadSignature));
        // добавили лишнее поле: оно входит в строку проверки
        let mut f = fields();
        f.insert("is_admin".into(), "1".into());
        assert_eq!(verify(TOKEN, &f, NOW), Err(LoginError::BadSignature));
        // убрали поле
        let mut f = fields();
        f.remove("username");
        assert_eq!(verify(TOKEN, &f, NOW), Err(LoginError::BadSignature));
    }

    #[test]
    fn rejects_stale_and_future_signatures_even_when_they_are_genuine() {
        // подпись настоящая, но прошло больше пяти минут
        assert_eq!(
            verify(TOKEN, &fields(), 1_780_000_000 + MAX_AGE_SECS + 1),
            Err(LoginError::Expired)
        );
        // ровно на границе ещё можно
        assert!(verify(TOKEN, &fields(), 1_780_000_000 + MAX_AGE_SECS).is_ok());
        // часы клиента убежали вперёд дальше допуска
        assert_eq!(
            verify(TOKEN, &fields(), 1_780_000_000 - MAX_SKEW_SECS - 1),
            Err(LoginError::Expired)
        );
        assert!(verify(TOKEN, &fields(), 1_780_000_000 - MAX_SKEW_SECS).is_ok());
    }

    #[test]
    fn rejects_malformed_input_without_panicking() {
        let mut f = fields();
        f.remove("hash");
        assert_eq!(verify(TOKEN, &f, NOW), Err(LoginError::Malformed));
        let mut f = fields();
        f.insert("hash".into(), "not-hex".into());
        assert_eq!(verify(TOKEN, &f, NOW), Err(LoginError::Malformed));
        // нечётная длина и не-ASCII не должны валить разбор
        for bad in ["abc", "ёё", ""] {
            let mut f = fields();
            f.insert("hash".into(), bad.into());
            assert_eq!(verify(TOKEN, &f, NOW), Err(LoginError::Malformed), "{bad}");
        }
        // слишком много полей и слишком длинное значение
        let mut f = fields();
        for i in 0..MAX_FIELDS {
            f.insert(format!("x{i}"), "1".into());
        }
        assert_eq!(verify(TOKEN, &f, NOW), Err(LoginError::Malformed));
        let mut f = fields();
        f.insert("first_name".into(), "я".repeat(MAX_VALUE_LEN));
        assert_eq!(verify(TOKEN, &f, NOW), Err(LoginError::Malformed));
    }

    #[test]
    fn hash_case_does_not_matter_but_the_stored_key_is_normalised() {
        let mut f = fields();
        f.insert("hash".into(), KNOWN_HASH.to_uppercase());
        assert_eq!(verify(TOKEN, &f, NOW).unwrap().hash, KNOWN_HASH);
    }
}
