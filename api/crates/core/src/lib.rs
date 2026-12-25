//! Общий фундамент API: единый формат ошибок, SQL-фрагменты общих правил (видимость каталога и др.), типы дневника.
//! Без состояния приложения: на нём строятся крейты подсистем и само приложение.

pub mod diary;
pub mod error;
pub mod stats;
pub mod text;
pub mod vocab;
pub mod vocab_v3;
#[macro_use]
mod sql;
