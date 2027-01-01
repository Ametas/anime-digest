//! Вход пользователя с сайта: cookie, защита от CSRF и мелкие помощники запроса.
//!
//! Подпись виджета проверяет [`super::telegram_login`], сессии хранит [`super::session`], а как они
//! превращаются в [`super::AuthContext`] — в [`super::authenticate`] и `context.rs`. Здесь только то, что
//! касается браузера: имена cookie, их атрибуты и проверка, что изменяющий запрос пришёл со страницы сайта.

use axum::http::{HeaderMap, Method, header};

use crate::error::ApiError;

/// Сессия сайта. Префикс `__Host-` требует `Secure`, `Path=/` и запрещает `Domain`: cookie нельзя подсунуть с поддомена.
pub const SESSION_COOKIE: &str = "__Host-session";
/// Сессия админки: `SameSite=Strict`. Хост общий с сайтом, поэтому cookie уходят вместе, а какую читать, решает путь запроса
/// (`/v1/admin/*` — админскую, остальное — сайтовую).
pub const ADMIN_COOKIE: &str = "__Host-admin";
/// Одноразовая метка начатого входа: привязывает возврат из Telegram к тому же браузеру (защита от login CSRF).
pub const LOGIN_STATE_COOKIE: &str = "__Host-login";
/// То же для входа через сторонний сервис (`auth::oauth`): своя cookie, чтобы два начатых входа не мешали друг другу.
pub const OAUTH_STATE_COOKIE: &str = "__Host-oauth";
/// Случайный номер гостя для учёта посещений (`services::visits`): с аккаунтом не связывается и после входа стирается.
pub const GUEST_COOKIE: &str = "__Host-guest";
/// Отказ от учёта посещений в этом браузере.
pub const VISITS_COOKIE: &str = "__Host-visits";
pub const VISITS_OFF: &str = "off";
/// Заголовок, которого не может поставить чужая страница без CORS-предзапроса (а CORS у нас выключен).
pub const CSRF_HEADER: &str = "x-requested-with";
pub const CSRF_VALUE: &str = "anime-hub";

/// Значение cookie по имени из заголовка `Cookie`.
pub fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

/// Человек попросил не считать его посещения.
pub fn visits_refused(headers: &HeaderMap) -> bool {
    cookie_value(headers, VISITS_COOKIE) == Some(VISITS_OFF)
}

/// Заголовок `Set-Cookie`: `HttpOnly; Secure; SameSite=Lax; Path=/`.
///
/// `Lax`, а не `Strict`: после возврата из Telegram переход на сайт — это межсайтовая навигация верхнего уровня,
/// и с `Strict` первая же страница открылась бы без сессии. Изменяющие запросы защищает [`check_csrf`].
pub fn set_cookie(name: &str, value: &str, max_age_secs: i64) -> String {
    format!("{name}={value}; Max-Age={max_age_secs}; Path=/; Secure; HttpOnly; SameSite=Lax")
}

pub fn clear_cookie(name: &str) -> String {
    set_cookie(name, "", 0)
}

/// `Set-Cookie` админки: `HttpOnly; Secure; SameSite=Strict; Path=/`. Строгий `SameSite`: админская сессия не уходит ни с одного чужого перехода.
pub fn set_cookie_strict(name: &str, value: &str, max_age_secs: i64) -> String {
    format!("{name}={value}; Max-Age={max_age_secs}; Path=/; Secure; HttpOnly; SameSite=Strict")
}

pub fn clear_cookie_strict(name: &str) -> String {
    set_cookie_strict(name, "", 0)
}

/// Хост из `Origin` (`https://site.example` → `site.example`); `null` и чужие схемы не принимаем.
fn origin_host(origin: &str) -> Option<&str> {
    origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .filter(|h| !h.is_empty() && !h.contains('/'))
}

/// Происхождение страницы и RP ID для WebAuthn: берутся из заголовков самого запроса (`Origin` совпадает с `Host`, это проверяет и [`check_csrf`]).
/// Схема — только `https`, `http` допустим для loopback (разработка). RP ID — хост без порта. IP-адрес RP ID быть не может.
pub fn relying_party(headers: &HeaderMap) -> Option<(String, String)> {
    let origin = headers.get(header::ORIGIN)?.to_str().ok()?;
    let host = headers.get(header::HOST)?.to_str().ok()?;
    let origin_host = origin_host(origin)?;
    if !origin_host.eq_ignore_ascii_case(host) {
        return None;
    }
    let id = host
        .split(':')
        .next()
        .filter(|h| !h.is_empty())?
        .to_ascii_lowercase();
    let secure = origin.starts_with("https://");
    let loopback = id == "localhost";
    if !(secure || loopback) || id.parse::<std::net::IpAddr>().is_ok() || id.starts_with('[') {
        return None;
    }
    Some((origin.to_ascii_lowercase(), id))
}

/// Изменяющий запрос по сессии должен нести `X-Requested-With: anime-hub`, а `Origin` (если есть) — совпадать с `Host`.
/// Безопасные методы (GET, HEAD, OPTIONS) не меняют состояние и пропускаются.
pub fn check_csrf(method: &Method, headers: &HeaderMap) -> Result<(), ApiError> {
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(());
    }
    let marked = headers
        .get(CSRF_HEADER)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == CSRF_VALUE);
    if !marked {
        return Err(ApiError::Forbidden(format!(
            "header {CSRF_HEADER}: {CSRF_VALUE} is required"
        )));
    }
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
        let same = origin_host(origin)
            .zip(host)
            .is_some_and(|(o, h)| o.eq_ignore_ascii_case(h));
        if !same {
            return Err(ApiError::Forbidden("cross-origin request".into()));
        }
    }
    Ok(())
}

/// Адрес клиента для лимитов входа. API доступен только через прокси (порт наружу не публикуется),
/// а Caddy кладёт настоящий адрес клиента первым в `X-Forwarded-For`.
pub fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|ip| !ip.is_empty() && ip.len() <= 45)
        .unwrap_or("unknown")
        .to_string()
}

/// Запрос пришёл на loopback-адрес (`localhost`, `127.0.0.1`, `[::1]`): только так разрешён вход-заглушка для разработки.
pub fn is_loopback_host(headers: &HeaderMap) -> bool {
    let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => host.split(':').next().unwrap_or(""),
    };
    matches!(name, "localhost" | "127.0.0.1" | "::1")
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.append(
                header::HeaderName::from_bytes(k.as_bytes()).unwrap(),
                HeaderValue::from_str(v).unwrap(),
            );
        }
        h
    }

    #[test]
    fn reads_a_cookie_among_others_and_across_headers() {
        let h = headers(&[
            ("cookie", "a=1; __Host-session=tok; b=2"),
            ("cookie", "c=3"),
        ]);
        assert_eq!(cookie_value(&h, SESSION_COOKIE), Some("tok"));
        assert_eq!(cookie_value(&h, "c"), Some("3"));
        assert_eq!(cookie_value(&h, "missing"), None);
        // имя совпадает целиком, а не по суффиксу
        let h = headers(&[("cookie", "x__Host-session=bad")]);
        assert_eq!(cookie_value(&h, SESSION_COOKIE), None);
    }

    #[test]
    fn session_cookie_has_every_protective_attribute() {
        let c = set_cookie(SESSION_COOKIE, "tok", 100);
        for part in [
            "__Host-session=tok",
            "Path=/",
            "Secure",
            "HttpOnly",
            "SameSite=Lax",
        ] {
            assert!(c.contains(part), "{c} без {part}");
        }
        assert!(!c.contains("Domain"), "с Domain __Host- не работает");
        assert!(clear_cookie(SESSION_COOKIE).contains("Max-Age=0"));
    }

    #[test]
    fn unsafe_methods_need_the_marker_header_and_a_matching_origin() {
        let good = headers(&[
            ("x-requested-with", "anime-hub"),
            ("origin", "https://site.example"),
            ("host", "site.example"),
        ]);
        assert!(check_csrf(&Method::POST, &good).is_ok());
        // GET не меняет состояние
        assert!(check_csrf(&Method::GET, &headers(&[])).is_ok());
        // нет метки
        assert!(check_csrf(&Method::POST, &headers(&[("host", "site.example")])).is_err());
        // метка есть, но чужой Origin
        for origin in [
            "https://evil.example",
            "null",
            "https://site.example.evil.example",
        ] {
            let h = headers(&[
                ("x-requested-with", "anime-hub"),
                ("origin", origin),
                ("host", "site.example"),
            ]);
            assert!(check_csrf(&Method::DELETE, &h).is_err(), "{origin}");
        }
        // не-браузерный клиент без Origin, но с меткой
        assert!(check_csrf(&Method::PUT, &headers(&[("x-requested-with", "anime-hub")])).is_ok());
        // чужое значение метки
        assert!(
            check_csrf(
                &Method::POST,
                &headers(&[("x-requested-with", "XMLHttpRequest")])
            )
            .is_err()
        );
    }

    #[test]
    fn relying_party_comes_from_a_same_origin_https_request() {
        let ok = headers(&[("origin", "https://Site.Example"), ("host", "site.example")]);
        assert_eq!(
            relying_party(&ok),
            Some(("https://site.example".into(), "site.example".into()))
        );
        // порт уходит из RP ID, но остаётся в origin
        let port = headers(&[
            ("origin", "https://site.example:8443"),
            ("host", "site.example:8443"),
        ]);
        assert_eq!(
            relying_party(&port),
            Some(("https://site.example:8443".into(), "site.example".into()))
        );
        // localhost по http — для разработки
        let dev = headers(&[
            ("origin", "http://localhost:5173"),
            ("host", "localhost:5173"),
        ]);
        assert_eq!(relying_party(&dev).unwrap().1, "localhost");
        // чужой Origin, http на настоящем домене, IP-адрес, нет заголовков
        for h in [
            headers(&[("origin", "https://evil.example"), ("host", "site.example")]),
            headers(&[("origin", "http://site.example"), ("host", "site.example")]),
            headers(&[("origin", "https://203.0.113.7"), ("host", "203.0.113.7")]),
            headers(&[("host", "site.example")]),
            headers(&[]),
        ] {
            assert!(relying_party(&h).is_none());
        }
    }

    #[test]
    fn client_ip_comes_first_from_forwarded_for() {
        let h = headers(&[("x-forwarded-for", "203.0.113.7, 10.0.0.2")]);
        assert_eq!(client_ip(&h), "203.0.113.7");
        assert_eq!(client_ip(&headers(&[])), "unknown");
    }

    #[test]
    fn loopback_hosts_are_recognised_and_lookalikes_are_not() {
        for ok in [
            "localhost:8080",
            "127.0.0.1",
            "127.0.0.1:5173",
            "[::1]:8080",
        ] {
            assert!(is_loopback_host(&headers(&[("host", ok)])), "{ok}");
        }
        for bad in [
            "localhost.evil.example",
            "site.example",
            "127.0.0.1.evil.example",
            "evil.example:127",
        ] {
            assert!(!is_loopback_host(&headers(&[("host", bad)])), "{bad}");
        }
        assert!(!is_loopback_host(&headers(&[])));
    }
}
