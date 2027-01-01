//! Вход через сторонние сервисы по OAuth 2.0 (authorization code + PKCE): Google и Discord (`docs/logins.md`).
//!
//! От сервиса нужно только одно: кто этот человек. Поэтому прав просим минимум (без почты), токен доступа используем один раз
//! и нигде не храним. Новый сервис — строка в [`Provider`] и его пара ключей в `.env`.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

const TIMEOUT: Duration = Duration::from_secs(10);

/// Сервис, через который можно войти. Код совпадает с `hub.identities.provider`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Google,
    Discord,
}

impl Provider {
    pub const ALL: [Self; 2] = [Self::Google, Self::Discord];

    pub fn code(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Discord => "discord",
        }
    }

    fn scope(self) -> &'static str {
        match self {
            Self::Google => "openid profile",
            Self::Discord => "identify",
        }
    }

    fn authorize_url(self) -> &'static str {
        match self {
            Self::Google => "https://accounts.google.com/o/oauth2/v2/auth",
            Self::Discord => "https://discord.com/oauth2/authorize",
        }
    }

    fn token_url(self) -> &'static str {
        match self {
            Self::Google => "https://oauth2.googleapis.com/token",
            Self::Discord => "https://discord.com/api/oauth2/token",
        }
    }

    fn profile_url(self) -> &'static str {
        match self {
            Self::Google => "https://openidconnect.googleapis.com/v1/userinfo",
            Self::Discord => "https://discord.com/api/users/@me",
        }
    }

    /// Человек из ответа сервиса. Номер обязателен, имя — нет. У Google берём только имя без фамилии: его видят друзья.
    fn person(self, body: &Value) -> Option<Person> {
        let text = |key: &str| {
            body[key]
                .as_str()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(|v| v.chars().take(64).collect::<String>())
        };
        let (id, name, username) = match self {
            Self::Google => ("sub", text("given_name"), None),
            Self::Discord => (
                "id",
                text("global_name").or_else(|| text("username")),
                text("username"),
            ),
        };
        let external_id = body[id]
            .as_str()
            .filter(|v| !v.is_empty() && v.len() <= 255)?
            .to_string();
        Some(Person {
            external_id,
            username: username.or_else(|| name.clone()),
            name,
        })
    }
}

/// Ключи приложения, которое владелец завёл у сервиса.
#[derive(Clone)]
pub struct Credentials {
    pub client_id: String,
    pub client_secret: String,
}

/// Включённые сервисы: у которых заданы оба ключа.
#[derive(Clone, Default)]
pub struct OauthConfig {
    google: Option<Credentials>,
    discord: Option<Credentials>,
    /// Вместо настоящих адресов обмена — этот (`OAUTH_BASE_URL`, только тесты).
    base_url: Option<String>,
}

/// Секреты в отладочный вывод не попадают.
impl std::fmt::Debug for OauthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.enabled()).finish()
    }
}

impl OauthConfig {
    pub fn from_lookup(get: &impl Fn(&str) -> Option<String>) -> Self {
        let keys = |provider: Provider| {
            let name = provider.code().to_uppercase();
            let value = |suffix: &str| {
                get(&format!("OAUTH_{name}_{suffix}"))
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty())
            };
            Some(Credentials {
                client_id: value("CLIENT_ID")?,
                client_secret: value("CLIENT_SECRET")?,
            })
        };
        Self {
            google: keys(Provider::Google),
            discord: keys(Provider::Discord),
            base_url: get("OAUTH_BASE_URL").filter(|v| !v.is_empty()),
        }
    }

    pub fn credentials(&self, provider: Provider) -> Option<&Credentials> {
        match provider {
            Provider::Google => self.google.as_ref(),
            Provider::Discord => self.discord.as_ref(),
        }
    }

    pub fn enabled(&self) -> Vec<Provider> {
        Provider::ALL
            .into_iter()
            .filter(|p| self.credentials(*p).is_some())
            .collect()
    }

    fn endpoint(&self, real: &str) -> String {
        match (&self.base_url, url::Url::parse(real)) {
            (Some(base), Ok(url)) => format!("{base}{}", url.path()),
            _ => real.to_string(),
        }
    }
}

/// Кто вошёл, по словам сервиса.
#[derive(Debug, PartialEq, Eq)]
pub struct Person {
    pub external_id: String,
    /// Имя для нового аккаунта.
    pub name: Option<String>,
    /// Подпись в списке способов входа: человек узнаёт, какой аккаунт привязан.
    pub username: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ExchangeError {
    /// Сервис не принял код: устарел, уже использован или чужой.
    Refused,
    /// Сервис не ответил или ответил непонятно.
    Unavailable,
}

/// Адрес страницы подтверждения. `challenge` — SHA-256 секрета PKCE в base64url.
pub fn authorize_url(
    provider: Provider,
    keys: &Credentials,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("response_type", "code")
        .append_pair("client_id", &keys.client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", provider.scope())
        .append_pair("state", state)
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        // выбор аккаунта: на общем компьютере иначе молча войдёт предыдущий человек
        .append_pair(
            "prompt",
            match provider {
                Provider::Google => "select_account",
                Provider::Discord => "consent",
            },
        )
        .finish();
    format!("{}?{query}", provider.authorize_url())
}

/// Меняет код на токен и спрашивает сервис, кто это. Токен дальше не живёт.
pub async fn identify(
    config: &OauthConfig,
    provider: Provider,
    redirect_uri: &str,
    code: &str,
    verifier: &str,
) -> Result<Person, ExchangeError> {
    let keys = config
        .credentials(provider)
        .ok_or(ExchangeError::Unavailable)?;
    let failed = |err: reqwest::Error| {
        tracing::warn!(provider = provider.code(), error = %err.without_url(), "oauth provider failed");
        ExchangeError::Unavailable
    };
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("anime-hub")
        .build()
        .map_err(failed)?;
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("client_id", &keys.client_id)
        .append_pair("client_secret", &keys.client_secret)
        .append_pair("code", code)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("code_verifier", verifier)
        .finish();
    let reply = client
        .post(config.endpoint(provider.token_url()))
        .header("content-type", "application/x-www-form-urlencoded")
        .header("accept", "application/json")
        .body(form)
        .send()
        .await
        .map_err(failed)?;
    let status = reply.status();
    let body: Value = reply.json().await.unwrap_or_default();
    // `invalid_grant` — дело в коде; остальные отказы (`invalid_client` и прочие) — в наших настройках
    if body["error"] == "invalid_grant" {
        return Err(ExchangeError::Refused);
    }
    let Some(token) = body["access_token"]
        .as_str()
        .filter(|_| status.is_success())
    else {
        tracing::warn!(provider = provider.code(), %status, error = body["error"].as_str(), "oauth token was not issued");
        return Err(ExchangeError::Unavailable);
    };
    let profile: Value = client
        .get(config.endpoint(provider.profile_url()))
        .bearer_auth(token)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?
        .json()
        .await
        .map_err(failed)?;
    provider.person(&profile).ok_or(ExchangeError::Unavailable)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_service_is_enabled_only_with_both_keys() {
        let get = |key: &str| match key {
            "OAUTH_GOOGLE_CLIENT_ID" => Some("id".to_string()),
            "OAUTH_GOOGLE_CLIENT_SECRET" => Some("very-secret".to_string()),
            "OAUTH_DISCORD_CLIENT_ID" => Some("id".to_string()),
            "OAUTH_DISCORD_CLIENT_SECRET" => Some(" ".to_string()),
            _ => None,
        };
        let config = OauthConfig::from_lookup(&get);
        assert_eq!(config.enabled(), [Provider::Google]);
        assert!(!format!("{config:?}").contains("very-secret"));
    }

    #[test]
    fn the_person_is_read_from_each_service() {
        let google = Provider::Google
            .person(&json!({ "sub": "108", "name": "Анна Иванова", "given_name": "Анна" }))
            .unwrap();
        assert_eq!(google.external_id, "108");
        assert_eq!(google.name.as_deref(), Some("Анна"), "фамилию не берём");
        let discord = Provider::Discord
            .person(&json!({ "id": "80", "username": "anya", "global_name": null }))
            .unwrap();
        assert_eq!(discord.name.as_deref(), Some("anya"));
        // без номера (или с числом вместо строки) человека нет
        assert_eq!(
            Provider::Google.person(&json!({ "given_name": "Анна" })),
            None
        );
        assert_eq!(Provider::Discord.person(&json!({ "id": 80 })), None);
    }

    #[test]
    fn the_authorize_address_carries_pkce_and_escapes_values() {
        let keys = Credentials {
            client_id: "a&b".into(),
            client_secret: "hidden".into(),
        };
        let url = authorize_url(
            Provider::Discord,
            &keys,
            "https://site.example/login.html",
            "st",
            "ch",
        );
        let url = url::Url::parse(&url).unwrap();
        let get = |k: &str| {
            url.query_pairs()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.into_owned())
        };
        assert_eq!(get("client_id").as_deref(), Some("a&b"));
        assert_eq!(get("code_challenge_method").as_deref(), Some("S256"));
        assert_eq!(get("scope").as_deref(), Some("identify"), "почту не просим");
        assert!(!url.as_str().contains("hidden"));
    }
}
