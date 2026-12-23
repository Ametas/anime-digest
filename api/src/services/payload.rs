//! Подписанный payload счёта Telegram. Лимит Telegram — 128 байт, поэтому формат компактный:
//!
//! `v1.<s|o>.<user_id>.<plan>.<amount>.<exp>.<mac>`
//!
//! `s` — подписка, `o` — разовая покупка; `amount` — цена в Stars **на момент выставления**; `exp` — срок годности
//! счёта (unix); `mac` — HMAC-SHA256 от всего, что левее, усечённый до 128 бит, base64url без паддинга.
//! Секрет только из env. Сумму и тариф берёт сервер, клиент их не задаёт.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

pub const MAX_PAYLOAD_BYTES: usize = 128;
const MAC_BYTES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Subscription,
    OneTime,
}

impl Kind {
    fn code(self) -> char {
        match self {
            Kind::Subscription => 's',
            Kind::OneTime => 'o',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoicePayload {
    pub kind: Kind,
    pub user_id: i64,
    pub plan: String,
    pub amount: i64,
    /// unix-секунды
    pub exp: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PayloadError {
    Malformed,
    BadSignature,
}

/// HMAC-SHA256 от `body`: одна реализация подписи на приложение. Разные назначения различаются началом `body`.
pub(crate) fn mac(secret: &[u8], body: &str) -> HmacSha256 {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(body.as_bytes());
    mac
}

impl InvoicePayload {
    pub fn encode(&self, secret: &[u8]) -> String {
        let body = format!(
            "v1.{}.{}.{}.{}.{}",
            self.kind.code(),
            self.user_id,
            self.plan,
            self.amount,
            self.exp
        );
        let tag = mac(secret, &body).finalize().into_bytes();
        format!("{body}.{}", URL_SAFE_NO_PAD.encode(&tag[..MAC_BYTES]))
    }

    /// Проверяет подпись (за постоянное время) и разбирает payload. Срок годности здесь НЕ проверяется:
    /// payload автопродляемой подписки повторно приходит при продлениях спустя месяцы.
    pub fn decode(secret: &[u8], payload: &str) -> Result<Self, PayloadError> {
        let (body, tag) = payload.rsplit_once('.').ok_or(PayloadError::Malformed)?;
        let tag = URL_SAFE_NO_PAD
            .decode(tag)
            .map_err(|_| PayloadError::Malformed)?;
        if tag.len() != MAC_BYTES {
            return Err(PayloadError::Malformed);
        }
        mac(secret, body)
            .verify_truncated_left(&tag)
            .map_err(|_| PayloadError::BadSignature)?;

        let parts: Vec<&str> = body.split('.').collect();
        let [version, kind, user, plan, amount, exp] = parts.as_slice() else {
            return Err(PayloadError::Malformed);
        };
        if *version != "v1" {
            return Err(PayloadError::Malformed);
        }
        let kind = match *kind {
            "s" => Kind::Subscription,
            "o" => Kind::OneTime,
            _ => return Err(PayloadError::Malformed),
        };
        Ok(Self {
            kind,
            user_id: user.parse().map_err(|_| PayloadError::Malformed)?,
            plan: plan.to_string(),
            amount: amount.parse().map_err(|_| PayloadError::Malformed)?,
            exp: exp.parse().map_err(|_| PayloadError::Malformed)?,
        })
    }

    pub fn is_expired(&self, now_unix: i64) -> bool {
        self.exp <= now_unix
    }
}

/// Код тарифа должен помещаться в payload и не содержать разделитель.
pub fn plan_code_fits(code: &str) -> bool {
    (1..=24).contains(&code.len())
        && code
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"0123456789abcdef0123456789abcdef";

    fn sample() -> InvoicePayload {
        InvoicePayload {
            kind: Kind::Subscription,
            user_id: 123_456_789,
            plan: "pro".into(),
            amount: 299,
            exp: 1_800_000_000,
        }
    }

    #[test]
    fn roundtrip_and_size() {
        let encoded = sample().encode(SECRET);
        assert!(
            encoded.len() <= MAX_PAYLOAD_BYTES,
            "{} bytes",
            encoded.len()
        );
        assert_eq!(InvoicePayload::decode(SECRET, &encoded), Ok(sample()));
    }

    #[test]
    fn worst_case_fits_into_telegram_limit() {
        let worst = InvoicePayload {
            kind: Kind::OneTime,
            user_id: i64::MAX,
            plan: "a".repeat(24),
            amount: 10_000,
            exp: 9_999_999_999,
        };
        assert!(worst.encode(SECRET).len() <= MAX_PAYLOAD_BYTES);
    }

    #[test]
    fn tampering_is_detected() {
        let encoded = sample().encode(SECRET);
        // другой пользователь / сумма / тариф при той же подписи
        for (from, to) in [
            ("123456789", "123456788"),
            (".299.", ".1."),
            (".pro.", ".max."),
        ] {
            assert_eq!(
                InvoicePayload::decode(SECRET, &encoded.replacen(from, to, 1)),
                Err(PayloadError::BadSignature),
                "{from}"
            );
        }
        // чужой секрет
        assert_eq!(
            InvoicePayload::decode(b"another-secret-another-secret-123", &encoded),
            Err(PayloadError::BadSignature)
        );
    }

    #[test]
    fn garbage_is_malformed_not_a_panic() {
        for bad in [
            "",
            "x",
            "v1.s.1.pro.1.1",
            "a.b",
            "v1.s.1.pro.1.1.!!!",
            "v1.s.1.pro.1.1.QQ",
        ] {
            assert!(InvoicePayload::decode(SECRET, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn expiry_is_checked_separately() {
        let p = sample();
        assert!(!p.is_expired(p.exp - 1));
        assert!(p.is_expired(p.exp));
    }

    #[test]
    fn plan_codes() {
        assert!(plan_code_fits("pro") && plan_code_fits("pro_2"));
        assert!(
            !plan_code_fits("")
                && !plan_code_fits("Pro")
                && !plan_code_fits("a.b")
                && !plan_code_fits(&"a".repeat(25))
        );
    }
}
