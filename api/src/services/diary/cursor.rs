//! Курсор страницы: непрозрачная строка для клиента. Одно определение формата для всех постраничных выдач (список дневника, группы,
//! дневник и лента друга): ключ сортировки `k` (время в RFC 3339 с микросекундами или текстовый ключ) и `id` для устойчивого порядка.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;

#[derive(Debug, Serialize, Deserialize)]
pub struct Cursor {
    pub k: String,
    pub id: i64,
}

impl Cursor {
    /// Курсор по времени (`updated_at`, `created_at`): ключ — RFC 3339 с микросекундами.
    pub fn at(at: DateTime<Utc>, id: i64) -> Self {
        Self {
            k: at.to_rfc3339_opts(SecondsFormat::Micros, true),
            id,
        }
    }

    pub fn encode(&self) -> String {
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(self).unwrap_or_default())
    }

    pub fn decode(s: &str) -> Result<Self, ApiError> {
        URL_SAFE_NO_PAD
            .decode(s)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .ok_or_else(|| ApiError::invalid("invalid cursor"))
    }

    /// Ключ как время (курсоры, созданные `Cursor::at`); испорченный ключ — как испорченный курсор.
    pub fn time(&self) -> Result<DateTime<Utc>, ApiError> {
        DateTime::parse_from_rfc3339(&self.k)
            .map(|t| t.with_timezone(&Utc))
            .map_err(|_| ApiError::invalid("invalid cursor"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_round_trips_and_garbage_is_rejected() {
        let at = DateTime::parse_from_rfc3339("2026-01-02T03:04:05.123456Z")
            .unwrap()
            .with_timezone(&Utc);
        let c = Cursor::decode(&Cursor::at(at, 42).encode()).unwrap();
        assert_eq!((c.time().unwrap(), c.id), (at, 42));
        for bad in ["", "%%%", "e30", "bm90LWpzb24"] {
            assert!(Cursor::decode(bad).is_err(), "{bad}");
        }
        assert!(
            Cursor {
                k: "not a time".into(),
                id: 1
            }
            .time()
            .is_err()
        );
    }
}
