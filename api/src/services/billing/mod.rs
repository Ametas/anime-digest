//! Тарифы, счета, платежи Telegram Stars и подписки.
//!
//! Инварианты:
//! * платёж и подписка пишутся **одной транзакцией** вместе с событиями в outbox;
//! * запись платежа идемпотентна по `(provider, provider_charge_id)`: повтор возвращает прежний результат;
//! * изменения подписок одного пользователя сериализуются advisory-блокировкой, поэтому параллельные оплаты
//!   не перекрываются и оплаченное время не теряется;
//! * сумму, тариф и срок определяет сервер; доверять нечему, кроме подписи payload (см. `payload`).

use chrono::{DateTime, Duration, TimeZone, Utc};

use serde::{Deserialize, Serialize};

use sqlx::{FromRow, PgConnection, PgPool};

use utoipa::ToSchema;

use super::{
    events::{self, topic},
    payload::{self, InvoicePayload, Kind, PayloadError},
    referrals,
};

use crate::{
    auth::AuthContext,
    config::{BillingMode, Config, SUBSCRIPTION_PERIOD_SECS},
    error::ApiError,
};

pub const PROVIDER: &str = "telegram_stars";

pub const CURRENCY: &str = "XTR";

mod plans;
#[allow(unused_imports)]
pub use plans::*;
mod subscriptions;
#[allow(unused_imports)]
pub use subscriptions::*;
mod invoices;
#[allow(unused_imports)]
pub use invoices::*;
mod payments;
#[allow(unused_imports)]
pub use payments::*;
mod refunds;
#[allow(unused_imports)]
pub use refunds::*;
