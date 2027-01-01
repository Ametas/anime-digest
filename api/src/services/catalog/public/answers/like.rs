//! Ответы на странице «похожие на …»: с чего начать и что у них общего.

use std::collections::HashMap;

use super::{
    super::{super::language::Lang, shelf::ShelfTitle},
    Answer, en, ru,
};
use crate::services::providers::MediaType;

/// Сколько тайтлов советуем первыми и сколько общих жанров называем.
const FIRST: usize = 3;

/// Самые частые общие жанры; один тайтл — ещё не общее.
fn shared(items: &[ShelfTitle]) -> Vec<&str> {
    let mut found: HashMap<&str, usize> = HashMap::new();
    for genre in items.iter().flat_map(|i| &i.genres) {
        *found.entry(genre).or_default() += 1;
    }
    let mut list: Vec<(&str, usize)> = found.into_iter().filter(|(_, n)| *n > 1).collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    list.into_iter().take(FIRST).map(|(g, _)| g).collect()
}

/// `items` — в порядке списка похожих, жанры в них только общие с самим тайтлом.
pub(in super::super) fn of_like(
    media: MediaType,
    name: &str,
    items: &[ShelfTitle],
    lang: Lang,
) -> Vec<Answer> {
    let first: Vec<&ShelfTitle> = items.iter().take(FIRST).collect();
    let say = match lang {
        Lang::Ru => ru::like,
        Lang::En => en::like,
    };
    say(media, name, &first, &shared(items))
        .into_iter()
        .map(|(question, answer)| Answer { question, answer })
        .collect()
}
