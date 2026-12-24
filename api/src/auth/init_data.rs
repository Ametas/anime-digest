//! Проверка `initData` миниаппа (https://core.telegram.org/bots/webapps#validating-data-received-via-the-mini-app).
//!
//! Отличия от виджета входа ([`super::telegram_login`]): данные приходят строкой запроса, ключ выводится из токена бота через HMAC с константой
//! `WebAppData`, а пользователь лежит JSON-ом в поле `user`. Всё остальное (строка проверки, срок, допуск часов) общее.

use std::collections::BTreeMap;

use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use sha2::Sha256;

use super::telegram_login::{LoginError, TelegramLogin, check_age, check_hash};

/// Настоящая строка занимает меньше килобайта; имя и аватар укладываются с запасом.
pub const MAX_LEN: usize = 4096;
const MAX_FIELDS: usize = 20;

#[derive(Deserialize)]
struct User {
    id: i64,
    first_name: Option<String>,
    username: Option<String>,
}

pub fn verify(bot_token: &str, init_data: &str, now: i64) -> Result<TelegramLogin, LoginError> {
    if init_data.len() > MAX_LEN {
        return Err(LoginError::Malformed);
    }
    let mut fields = BTreeMap::new();
    for (key, value) in url::form_urlencoded::parse(init_data.as_bytes()) {
        // повтор ключа Telegram не присылает: два значения одного поля сделали бы проверку неоднозначной
        if fields
            .insert(key.into_owned(), value.into_owned())
            .is_some()
            || fields.len() > MAX_FIELDS
        {
            return Err(LoginError::Malformed);
        }
    }
    let mut secret =
        Hmac::<Sha256>::new_from_slice(b"WebAppData").expect("HMAC accepts any key length");
    secret.update(bot_token.as_bytes());
    let hash = check_hash(&secret.finalize().into_bytes(), &fields)?;
    let auth_date = check_age(&fields, now)?;
    let user: User = fields
        .get("user")
        .and_then(|raw| serde_json::from_str(raw).ok())
        .filter(|u: &User| u.id > 0)
        .ok_or(LoginError::Malformed)?;
    Ok(TelegramLogin {
        telegram_id: user.id,
        first_name: user.first_name,
        username: user.username,
        auth_date,
        hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "123456:TEST-bot-token";
    const NOW: i64 = 1_780_000_100;
    const DATA: &str = "query_id=AAE&user=%7B%22id%22%3A42%2C%22first_name%22%3A%22%D0%90%D0%BD%D1%8F%22%2C%22username%22%3A%22anya%22%7D&auth_date=1780000000&signature=abc&hash=";
    /// Посчитано отдельно (Python: hmac + hashlib по описанию Telegram), а не этим кодом.
    const HASH: &str = "0393af741c06f79c1d9ee7ba6cf332e27d6cd9bf730385fe77fab41c4418b053";

    #[test]
    fn accepts_a_signature_computed_by_an_independent_implementation() {
        let login = verify(TOKEN, &format!("{DATA}{HASH}"), NOW).unwrap();
        assert_eq!((login.telegram_id, login.hash.as_str()), (42, HASH));
        assert_eq!(login.first_name.as_deref(), Some("Аня"));
        assert_eq!(login.username.as_deref(), Some("anya"));
    }

    #[test]
    fn rejects_another_bot_a_changed_user_and_repeated_fields() {
        let good = format!("{DATA}{HASH}");
        assert_eq!(
            verify("999:other", &good, NOW),
            Err(LoginError::BadSignature)
        );
        let other = good.replace("%3A42", "%3A43");
        assert_eq!(verify(TOKEN, &other, NOW), Err(LoginError::BadSignature));
        let extra = format!("{good}&start_param=x");
        assert_eq!(verify(TOKEN, &extra, NOW), Err(LoginError::BadSignature));
        let twice = format!("{good}&auth_date=1780000000");
        assert_eq!(verify(TOKEN, &twice, NOW), Err(LoginError::Malformed));
    }

    #[test]
    fn rejects_stale_and_malformed_data() {
        let good = format!("{DATA}{HASH}");
        assert_eq!(verify(TOKEN, &good, NOW + 3600), Err(LoginError::Expired));
        for bad in ["", "hash=", "user=1", &"a".repeat(MAX_LEN + 1)] {
            assert_eq!(
                verify(TOKEN, bad, NOW),
                Err(LoginError::Malformed),
                "{bad:.20}"
            );
        }
    }
}
