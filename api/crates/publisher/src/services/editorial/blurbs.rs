//! Короткие описания тайтлов для карточек. Маскот пересказывает описание каталога своими словами и в своём характере: одна-две законченные
//! фразы, один запрос модели на весь выпуск. Факты — только из каталога.
//! Без модели или при плохом ответе берём первые целые предложения каталога: обрывать мысль на полуслове нельзя.
use super::ChannelRules;
use super::{preparation::Job, titles::Title, *};
use crate::services::{
    catalog::excerpt,
    channel_memory::no_strangers,
    channel_role, channel_style,
    channel_voice::{ask, numbers_within},
};
use anime_mascots::speech::{LIVE, Tells, tells};

/// Знаков описания каталога в снимке и в запросе к модели.
pub(super) const SOURCE: usize = 1200;
/// Сколько знаков каталога показываем без модели, если предложения короткие.
const ABOUT: usize = 180;
/// Длиннее даже одно предложение в карточку не ставим.
const LONGEST: usize = 400;
const BLURB: std::ops::RangeInclusive<usize> = 40..=280;

pub(super) const TASK: &str = "Ты ведёшь телеграм-канал об аниме и рассказываешь подписчикам о тайтлах из списка. Для каждого напиши описание для карточки: \
одно-два законченных предложения, всего от девяноста до двухсот двадцати знаков, по-русски. Это должны быть твои слова: твой характер, твои \
словечки, твоё отношение к завязке, а не аннотация с обложки. Но из описания должно быть понятно, кто герой и что с ним случилось. О сюжете говори \
только то, что есть в данном описании: ничего не добавляй, имена и числа не меняй, развязку не раскрывай. Описания не должны быть похожи друг на \
друга: не начинай их одинаково и не повторяй одну шутку. Не повторяй название и жанры, не представляйся. Каждую мысль заканчивай, многоточие в \
конце не ставь. Без ссылок, хэштегов, эмодзи и разметки. Ответ — только строки вида «1. описание», по одной на тайтл, с номером из списка.";

/// Описание и маскот, чьими словами оно написано: другой автор пишет своё.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Blurb {
    pub author: String,
    pub text: String,
}

/// Описание для карточки: словами маскота, иначе целые предложения каталога.
pub(super) fn about(t: &Title) -> Option<String> {
    if let Some(blurb) = &t.blurb {
        return Some(blurb.text.clone());
    }
    let source = t.about.as_deref()?;
    let short = excerpt::sentences(source, ABOUT);
    let whole = if short.ends_with('…') {
        // первое предложение не уместилось: показываем его целиком
        excerpt::first_sentence(source, LONGEST).unwrap_or(short)
    } else {
        short
    };
    (!whole.is_empty()).then_some(whole)
}

/// Пишет описания от лица автора выпуска тем тайтлам, у которых их ещё нет. При замечании редактора пишет все заново: оно может быть и о них.
pub(super) async fn write(db: &PgPool, llm: &Llm, job: &Job, mut titles: Vec<Title>) -> Vec<Title> {
    let wanted: Vec<usize> = (0..titles.len())
        .filter(|i| {
            let t = &titles[*i];
            let own = t.blurb.as_ref().is_some_and(|b| b.author == job.author);
            t.about.is_some() && (!own || !job.note.is_empty())
        })
        .collect();
    // без модели чужой голос в карточках не оставляем
    for i in &wanted {
        titles[*i].blurb = None;
    }
    let (false, Ok(author)) = (wanted.is_empty(), job.mascot()) else {
        return titles;
    };
    let Some((llm, model)) = job.model(db, llm).await else {
        return titles;
    };
    let mut text = request(&titles, &wanted, &job.note);
    text.push_str(&channel_role::cue(author));
    let system = vec![
        author.character().prompt(),
        job.prompt.clone(),
        format!(
            "{} {} {LIVE}",
            job.rubric.channel().task(TASK),
            channel_role::blurb(author)
        ),
    ];
    let Ok(answer) = ask(&llm, &model, system, text).await else {
        return titles;
    };
    // правим все описания одним запросом, а берём из правки только те, что стали лучше
    let mut found = Tells::default();
    for n in 1..=wanted.len() {
        if let Some(blurb) = pick(&answer, n) {
            found.extend(n, tells(&blurb));
        }
    }
    let edited = match found.weight {
        0 => None,
        _ => channel_style::rewrite(&llm, &model, author, &answer, &found).await,
    };
    let mut missed = 0;
    for (n, i) in wanted.iter().enumerate() {
        let accepted =
            |answer: &str| pick(answer, n + 1).filter(|b| faithful(b, &titles[*i], author));
        let draft = accepted(&answer);
        let better = edited.as_deref().and_then(accepted).filter(|t| {
            draft
                .as_ref()
                .is_none_or(|d| tells(t).weight < tells(d).weight)
        });
        match better.or(draft) {
            Some(text) => {
                titles[*i].blurb = Some(Blurb {
                    author: job.author.clone(),
                    text,
                })
            }
            None => missed += 1,
        }
    }
    if missed > 0 {
        tracing::warn!(missed, model = %model.id, "editorial blurbs: using catalogue text");
    }
    titles
}

fn request(titles: &[Title], wanted: &[usize], note: &str) -> String {
    let mut text = String::from("Тайтлы:");
    for (n, i) in wanted.iter().enumerate() {
        let t = &titles[*i];
        let about = t.about.as_deref().unwrap_or_default();
        text.push_str(&format!("\n\n{}. «{}»\n{about}", n + 1, t.name));
    }
    if !note.is_empty() {
        text.push_str(&format!(
            "\n\nЗамечание редактора к выпуску (учти то, что касается описаний): {note}"
        ));
    }
    text
}

/// Описание под номером `n` из ответа вида «1. текст».
fn pick(answer: &str, n: usize) -> Option<String> {
    answer.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(&n.to_string())?;
        let rest = rest.strip_prefix(['.', ')'])?;
        Some(rest.split_whitespace().collect::<Vec<_>>().join(" "))
    })
}

/// Законченная фраза нужной длины, без разметки и ссылок, числа — только из описания каталога, других маскотов в ней нет.
fn faithful(blurb: &str, t: &Title, author: Mascot) -> bool {
    let source = format!("{} {}", t.name, t.about.as_deref().unwrap_or_default());
    BLURB.contains(&blurb.chars().count())
        && blurb.ends_with(['.', '!', '?', '»'])
        && !blurb.ends_with("...")
        && !blurb.contains(['@', '|', '<', '>', '#', '*', '['])
        && !blurb.contains("://")
        && numbers_within(blurb, &source)
        && no_strangers(blurb, author, None, &source)
}

#[cfg(test)]
mod tests {
    use super::{super::titles::tests::title, *};

    const LONG: &str = "Переродившись в популярной эротической игре Magical Explorer, её большой фанат, обнаружил, что очутился не в теле \
главного героя Иори Хидзири, а в облике его друга по имени Косукэ Такиото, у которого есть 3 тайны. Дальше начинаются приключения.";

    #[test]
    fn catalogue_text_is_never_cut_inside_a_sentence() {
        let mut t = title("Т");
        t.about = Some(LONG.into());
        let text = about(&t).unwrap();
        assert!(text.ends_with("3 тайны.") && !text.contains('…'), "{text}");
        t.blurb = Some(Blurb {
            author: "Ая".into(),
            text: "Готово.".into(),
        });
        assert_eq!(about(&t).as_deref(), Some("Готово."));
        (t.about, t.blurb) = (None, None);
        assert_eq!(about(&t), None);
    }

    #[test]
    fn answers_are_matched_by_number_and_checked() {
        let answer = "Вот описания:\n1. Фанат игры очнулся в ней, но не героем, а его приятелем Косукэ.\n\n2)  Второе   описание.\n10. Десятое.";
        assert_eq!(pick(answer, 2).as_deref(), Some("Второе описание."));
        assert_eq!(pick(answer, 3), None);
        assert_eq!(pick(answer, 10).as_deref(), Some("Десятое."));
        let mut t = title("Т");
        t.about = Some(LONG.into());
        assert!(faithful(&pick(answer, 1).unwrap(), &t, Mascot::Aya));
        let ok = "Фанат игры очнулся в ней приятелем главного героя, и у него 3 тайны.";
        assert!(faithful(ok, &t, Mascot::Aya));
        for bad in [
            "Коротко.".to_owned(),
            ok.replace('3', "7"),
            ok.replace("тайны.", "тайны…"),
            ok.replace("тайны.", "тайны..."),
            ok.replace("игры", "**игры**"),
            format!("Рэй бы не поверила. {ok}"),
            ok.trim_end_matches('.').to_owned(),
            format!("{} конец.", "слово ".repeat(60)),
        ] {
            assert!(!faithful(&bad, &t, Mascot::Aya), "{bad}");
        }
    }

    #[test]
    fn the_request_numbers_only_the_wanted_titles() {
        let titles = [title("Первый"), title("Второй")];
        let text = request(&titles, &[1], "Короче");
        assert!(text.contains("1. «Второй»\nУчёный") && !text.contains("Первый"));
        assert!(text.ends_with("касается описаний): Короче"));
    }
}
