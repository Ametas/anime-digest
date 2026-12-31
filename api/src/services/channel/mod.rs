//! Общее о канале для API и сервиса публикаций (`crates/publisher`): рубрики, адреса каналов, реакция, расписание дня.
mod channels;
mod reaction;
mod rubric;
mod schedule;
mod signature;

pub use channels::{Channels, EditorialChannel, channel, channels};
pub use reaction::Reaction;
pub use rubric::EditorialRubric;
pub use schedule::{Episode, schedule, schedule_changed, wake};
pub use signature::signature;

/// Продолжение или побочный тайтл франшизы (тайтл — `t`).
#[macro_export]
macro_rules! sequel {
    () => {
        "exists(select from catalog.franchise_titles own
           left join catalog.franchise_titles other on other.franchise_id=own.franchise_id and other.title_id<>own.title_id
           left join catalog.titles o on o.id=other.title_id
           where own.title_id=t.id and (own.side_story is true
             or (o.media_type='anime' and other.side_story is not true and (o.aired_on,o.id)<(t.aired_on,t.id))))"
    };
}
