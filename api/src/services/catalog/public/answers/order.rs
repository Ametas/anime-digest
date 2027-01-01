//! Ответы на странице порядка просмотра: с чего начать, что можно пропустить, сколько это займёт и будет ли ещё.

use chrono::{DateTime, Utc};

use super::{
    super::{super::language::Lang, franchise::Parts, shelf::ShelfTitle, site::local_day},
    Answer, Next, en, ru,
};

pub(super) enum Start<'a> {
    /// Первая часть основной истории и остальные по порядку.
    Story {
        first: &'a ShelfTitle,
        rest: Vec<&'a ShelfTitle>,
        approximate: bool,
    },
    /// Историй несколько, общего порядка нет; самая известная часть.
    Many(&'a ShelfTitle),
}

/// Что известно о порядке франшизы, до слов.
pub(super) struct Order<'a> {
    pub start: Start<'a>,
    /// Без чего сюжет понятен. Историй несколько — что к чему относится, каталог не знает, и поля нет.
    pub extras: Option<Vec<&'a ShelfTitle>>,
    /// Минут на вышедшее основное и на всё вышедшее вместе; длительность какой-то части не известна — `None`.
    pub main_minutes: Option<i64>,
    pub all_minutes: Option<i64>,
    /// Часть, которая выходит сейчас или анонсирована.
    pub coming: Option<Next<'a>>,
}

fn order(all: &Parts, lang: Lang, now: DateTime<Utc>) -> Option<Order<'_>> {
    let main: Vec<&ShelfTitle> = all.items.iter().filter(|i| !i.side).collect();
    let start = match (all.many_stories, main.split_first()) {
        (Some(known), _) => Start::Many(&all.items[known]),
        (None, Some((first, rest))) => Start::Story {
            first,
            rest: rest.to_vec(),
            approximate: all.approximate,
        },
        (None, None) => return None,
    };
    let minutes = |extras: bool| {
        all.items
            .iter()
            .zip(&all.minutes)
            .filter(|(i, _)| i.title.release_status != "anons" && (extras || !i.side))
            .map(|(_, m)| Some(*m).filter(|m| *m > 0))
            .sum::<Option<i64>>()
            .filter(|m| *m > 0)
    };
    let today = local_day(lang, now);
    Some(Order {
        start,
        extras: all
            .many_stories
            .is_none()
            .then(|| all.items.iter().filter(|i| i.side).collect()),
        main_minutes: minutes(false),
        all_minutes: minutes(true),
        coming: main
            .iter()
            .find(|i| matches!(i.title.release_status.as_str(), "anons" | "ongoing"))
            .map(|i| Next::of(i, today)),
    })
}

/// Ответы о франшизе `name`.
pub(in super::super) fn of_franchise(
    name: &str,
    all: &Parts,
    lang: Lang,
    now: DateTime<Utc>,
) -> Vec<Answer> {
    let Some(order) = order(all, lang, now) else {
        return Vec::new();
    };
    match lang {
        Lang::Ru => ru::order(name, &order),
        Lang::En => en::order(name, &order),
    }
    .into_iter()
    .map(|(question, answer)| Answer { question, answer })
    .collect()
}
