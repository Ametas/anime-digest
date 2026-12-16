//! Теги каталога (R10): словарь, разметка моделью, проверка владельцем и метрики качества. Пока пилот: прогон на выборке и оценка вручную;
//! боевая разметка всего каталога включится после того, как метрики покажут, что теги дают пользу.

pub mod batch;
mod live;
pub mod manual;
pub mod metrics;
pub mod prompt;
pub mod review;
pub mod runs;
pub mod vocab;
pub mod vocab_v3;
