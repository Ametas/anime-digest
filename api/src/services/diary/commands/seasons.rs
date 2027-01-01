//! Номера сезонов в линии франшизы, которым можно верить. Догадку за номер не выдаём: `None` — показать тайтл без номера.

use super::choose::Title;
use crate::services::catalog::numbering::{Numbered, number};

/// Номера тайтлов линии (по дате выхода). `rivals` — в линии есть конкурирующая ветка, порядок выхода ничего не значит.
pub fn trusted(line: &[&Title], rivals: bool) -> Vec<Option<Numbered>> {
    let all = number(line.iter().map(|t| t.name_orig.as_str()));
    let part = |n: &Numbered| n.part.unwrap_or(1);
    let twin = |i: usize, n: &Numbered| {
        all.iter().enumerate().any(|(j, m)| {
            // ремейк: верим только номеру, названному прямо
            j != i && (m.season, part(m)) == (n.season, part(n)) && (m.explicit || !n.explicit)
        })
    };
    let last = all.iter().map(|n| n.season).max().unwrap_or(0);
    let whole = (1..=last).all(|s| all.iter().any(|n| n.season == s));
    // порядок выхода известен, и ни один сезон не пропущен
    let ordered = whole && !rivals && line.iter().all(|t| t.aired_on.is_some());
    all.iter()
        .enumerate()
        .map(|(i, n)| {
            // без признака основной истории непонятно, продолжение это или спин-офф
            let sequel = i == 0 || !line[i].side_unknown;
            let fits = !twin(i, n) && (n.explicit || ordered && sequel);
            fits.then_some(*n)
        })
        .collect()
}
