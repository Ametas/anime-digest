//! Запасные реплики рубрик (сами реплики — в характере маскота): у каждого по две, чередуются по выпускам и правкам, но не повторяются подряд. Идут в пост, когда модель не выбрана или недоступна.
use super::EditorialRubric::{self, *};
use anime_mascots::Mascot;

/// `last` — текст прошлого поста этого автора в рубрике: ту же реплику второй раз подряд не ставим.
pub(super) fn fallback(
    rubric: EditorialRubric,
    author: Mascot,
    turn: i64,
    last: Option<&str>,
) -> &'static str {
    let lines = &author.character().lines;
    let pair = match rubric {
        // текст пишет владелец или модель целиком, реплики нет
        Details | MangaNote | Microscope | News | Note | Recap | Thoughts => return "",
        Binge => lines.binge,
        Weekend | MangaWeekend => lines.weekend,
        Hidden | MangaHidden => lines.hidden,
        MangaChapters => lines.chapters,
        MangaAfter => lines.read_on,
        Focus => lines.focus,
    };
    let pick = turn.rem_euclid(2) as usize;
    let repeated = last.is_some_and(|l| l.contains(pair[pick]));
    pair[if repeated { 1 - pick } else { pick }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_short_and_the_pair_alternates() {
        for &rubric in EditorialRubric::ALL
            .iter()
            .filter(|r| !r.written() && !matches!(r, Note | MangaNote))
        {
            for m in Mascot::ALL {
                let (a, b) = (fallback(rubric, m, 1, None), fallback(rubric, m, 2, None));
                assert_ne!(a, b);
                assert_eq!(a, fallback(rubric, m, 3, None));
                // номера выпусков через один дали бы одну и ту же реплику дважды подряд
                let last = format!("Заголовок\n{a}\n\nТайтл");
                assert_eq!(b, fallback(rubric, m, 3, Some(&last)));
                assert_eq!(b, fallback(rubric, m, 2, Some(&last)));
                assert!(a.chars().count() <= 120 && b.chars().count() <= 120);
            }
        }
    }
}
