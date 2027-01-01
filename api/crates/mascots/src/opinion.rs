//! «Мнение маскота» на странице тайтла: кто из маскотов говорит, задание модели и проверка ответа. Характер — в `character`, общие приметы
//! машинного текста — в `speech`. Запросы к модели и хранение — в приложении (`services::opinions`).

use crate::{
    Mascot,
    chat::english,
    speech::{self, Tells},
};

/// Сколько знаков ждём от текста. В задании просим уже: модель часто ошибается на несколько слов.
pub const CHARS: std::ops::RangeInclusive<usize> = 200..=480;
/// До какого года тайтл считается старым (`old` в `Character::tastes`).
const OLD_BEFORE: i32 = 2005;

const TASK: &str = "Ты пишешь блок «Мнение маскота» на странице тайтла. Описание сюжета читатель видит прямо над блоком, поэтому не пересказывай его, \
а скажи, что об этом думаешь ты: кому зайдёт, кому лучше пройти мимо и почему.
Один абзац, от 250 до 400 знаков. На телефоне видны только первые три строки, примерно 80 знаков, остальное открывается по нажатию: начни с самого \
интересного, а не с вступления.
Факты бери только из карточки ниже. Чего в ней нет, того не утверждай: ни сцен, ни имён, ни поворотов, ни чисел. Развязку не раскрывай. О том, что \
случилось с тобой за просмотром, говорить можно, но без выдуманных сцен из тайтла.
Уровни от 0 до 3 передавай словами, цифрами не называй. Не называй похожие тайтлы и не советуй, с чего начать: это сайт покажет сам. Не представляйся, \
не угадывай пол читателя, других маскотов не упоминай.
Без ссылок, разметки, эмодзи и хэштегов. Ответ: только сам текст.";

const TASK_EN: &str = "You are writing the \"mascot's take\" block on a title's page. The synopsis is right above it, so don't retell it. Say what you \
think: who will enjoy it, who should pass, and why.
One paragraph, 250 to 400 characters. On a phone only the first three lines show, about 80 characters, and the rest opens on tap: start with the most \
interesting thing, not with an introduction.
Take facts only from the card below. If it isn't there, don't claim it: no scenes, names, twists or numbers of your own. Don't give away the ending. You \
may say what happened to you while watching, without inventing scenes from the title.
Levels go from 0 to 3: put them into words, never quote the figures. Don't name similar titles and don't advise where to start, the site shows that \
itself. Don't introduce yourself, don't guess the reader's gender, don't mention the other mascots.
No links, markup, emoji or hashtags. Reply with the text alone, in natural English.";

/// Слова, по которым узнают английский машинный текст: те же, что в `english::AVOID`.
const WORN_EN: [&str; 10] = [
    "masterpiece",
    "journey",
    "rollercoaster",
    "immersive",
    "truly",
    "delve",
    "testament to",
    "hits different",
    "not just",
    "not only",
];

const CASTING: &str = "Редакция решает, кто из четырёх маскотов напишет мнение о тайтле. Выбери того, чьему характеру есть что сказать именно об этом \
тайтле: кого он зацепит, рассмешит, разозлит или тронет. Смотри на тон и суть истории, а не только на жанр: медленный боевик о потерях ближе Юки, чем Каю, а \
романтика с хитрым сюжетом может достаться Рэй. Если подходят двое, бери того, чей взгляд менее очевиден, но честен.
Ответ одной строкой: ключ маскота, двоеточие и причина до 120 знаков. Например: «yuki: тихая история о времени, она такое замечает».";

/// Запрос «кто из маскотов подходит тайтлу»: характеры всех четверых и задание. Карточка тайтла идёт репликой пользователя.
pub fn casting() -> String {
    let who: Vec<String> = Mascot::ALL
        .into_iter()
        .map(|m| {
            let c = m.character();
            format!(
                "{} ({}). {}\nОткликается на: {}",
                m.key(),
                m.name(),
                c.persona,
                c.interests
            )
        })
        .collect();
    format!(
        "Характеры маскотов, каждый описан обращением к нему самому.\n\n{}\n\n{CASTING}",
        who.join("\n\n")
    )
}

/// Ответ на [`casting`]: маскот и причина. Ключа в начале нет — `None`, тогда решает [`pick`].
pub fn cast(answer: &str) -> Option<(Mascot, String)> {
    let answer = clean(answer);
    let answer = answer.trim_start_matches(|c: char| !c.is_alphanumeric());
    let end = answer
        .find(|c: char| !c.is_alphanumeric())
        .unwrap_or(answer.len());
    let (key, reason) = answer.split_at(end);
    let m = Mascot::ALL
        .into_iter()
        .find(|m| key.eq_ignore_ascii_case(m.key()) || key == m.name())?;
    let reason = reason
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .trim_end_matches(['»', '"', '*', '`'])
        .chars()
        .take(200)
        .collect();
    Some((m, reason))
}

/// Системная часть запроса. Одинакова для всех тайтлов маскота: поставщик берёт её из кэша.
pub fn system(m: Mascot, english: bool) -> String {
    if english {
        let c = &m.character().english;
        return format!(
            "{}\n\n{TASK_EN}\n{}\n\nIt is you writing, {}. {} If any of your colleagues could have written the same text, write it again in your own voice.",
            c.prompt(),
            english::AVOID,
            m.english_name(),
            c.cue
        );
    }
    let c = m.character();
    format!(
        "{}\n\n{TASK}\n{}\n\nПишешь это ты, {}. {} Если то же самое мог бы написать любой из коллег, перепиши своим голосом.",
        c.prompt(),
        speech::AVOID,
        m.name(),
        c.cue
    )
}

/// Просьба переписать текст с замечаниями проверки.
pub fn again(notes: &[String], english: bool) -> String {
    let notes = notes.join("\n- ");
    if english {
        format!(
            "The editor sent it back. Remarks (some are in Russian):\n- {notes}\nFix them and keep your own voice. Reply with the whole new text alone, in English."
        )
    } else {
        format!(
            "Редактор вернул текст. Замечания:\n- {notes}\nИсправь их и сохрани свой голос. Ответ: только новый текст целиком."
        )
    }
}

/// Заголовок блока: «Мнение Аи».
pub fn heading(m: Mascot, english: bool) -> &'static str {
    match (m, english) {
        (Mascot::Aya, false) => "Мнение Аи",
        (Mascot::Rei, false) => "Мнение Рэй",
        (Mascot::Yuki, false) => "Мнение Юки",
        (Mascot::Kai, false) => "Мнение Кая",
        (Mascot::Aya, true) => "Aya’s take",
        (Mascot::Rei, true) => "Rei’s take",
        (Mascot::Yuki, true) => "Yuki’s take",
        (Mascot::Kai, true) => "Kai’s take",
    }
}

/// Запасной выбор, когда модель не ответила ([`casting`]): тому, чьих жанров и тегов (`marks`) в нём больше. При почти равном счёте выбирает номер тайтла, поэтому голоса
/// чередуются, а русский и английский тексты одного тайтла пишет один маскот.
pub fn pick(marks: &[String], year: Option<i32>, title_id: i64) -> Mascot {
    let old = year.is_some_and(|y| y < OLD_BEFORE);
    let score = |m: Mascot| {
        let tastes = m.character().tastes;
        marks
            .iter()
            .filter(|k| tastes.contains(&k.as_str()))
            .count()
            + usize::from(old && tastes.contains(&"old"))
    };
    let best = Mascot::ALL.into_iter().map(score).max().unwrap_or(0);
    let close: Vec<Mascot> = Mascot::ALL
        .into_iter()
        .filter(|m| best == 0 || (score(*m) > 0 && score(*m) + 1 >= best))
        .collect();
    let turn = usize::try_from(title_id.unsigned_abs()).unwrap_or(0) % close.len().max(1);
    close.get(turn).copied().unwrap_or_default()
}

/// Ответ одним абзацем, без лишних пробелов.
pub fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Замечания к тексту, пусто — годится. `source` — карточка, по которой он написан: чисел не из неё быть не должно.
pub fn notes(m: Mascot, english: bool, text: &str, source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let size = text.chars().count();
    if !CHARS.contains(&size) {
        found.push(format!("длина {size} знаков, нужно от 250 до 400"));
    }
    if text.contains(['@', '|', '<', '>', '#', '*', '_', '`', '[', ']', '{', '}'])
        || text.contains("://")
    {
        found.push("ссылка или разметка".into());
    }
    if text.chars().any(is_emoji) {
        found.push("эмодзи".into());
    }
    if !text.ends_with(['.', '!', '?', '…', '»', '"', '”', ')']) {
        found.push("текст оборван на середине".into());
    }
    if !speech::numbers_within(text, source) {
        found.push("число, которого нет в карточке тайтла".into());
    }
    if Mascot::ALL.into_iter().any(|other| {
        let named = |s: &str| other.mentioned(s) || english_mention(other, s);
        named(text) && !named(source)
    }) {
        found.push("назван маскот: не представляйся и не упоминай коллег".into());
    }
    let Tells { notes, .. } = m.tells(text);
    found.extend(notes);
    if english {
        let lower = text.to_lowercase();
        found.extend(
            WORN_EN
                .iter()
                .filter(|w| lower.contains(*w))
                .map(|w| format!("заезженный оборот: «{w}»")),
        );
        if text.chars().any(|c| ('а'..='я').contains(&c)) {
            found.push("русские слова в английском тексте".into());
        }
    }
    found
}

fn english_mention(m: Mascot, text: &str) -> bool {
    text.split(|c: char| !c.is_alphabetic())
        .any(|w| w == m.english_name())
}

fn is_emoji(c: char) -> bool {
    matches!(u32::from(c), 0x2600..=0x27BF | 0x1F000..=0x1FAFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "Дракон под одеялом боится темноты сильнее первоклассника, и я сдалась на этом месте. Бери, если вечером хочется, чтобы никто никого \
не спасал и все успели поесть. Ждёшь погонь и заговоров? Иди мимо, заскучаешь к третьей чашке чая. А мне понравилось, что взрослые тут тоже иногда не знают, что делать.";

    fn marks(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|k| (*k).to_string()).collect()
    }

    #[test]
    fn the_voice_follows_the_genres_and_takes_turns_when_it_is_close() {
        let romance = marks(&["romance", "romance_main", "shoujo"]);
        assert_eq!(pick(&romance, Some(2020), 7), Mascot::Aya);
        assert_eq!(
            pick(&marks(&["sports", "team_sports", "shounen"]), None, 7),
            Mascot::Kai
        );
        assert_eq!(
            pick(&marks(&["slice_of_life", "historical"]), Some(1998), 7),
            Mascot::Yuki
        );
        // ничего знакомого: говорят все по очереди
        let all: Vec<Mascot> = (0..4).map(|id| pick(&[], None, id)).collect();
        assert_eq!(all, Mascot::ALL);
    }

    #[test]
    fn the_model_names_the_voice_and_the_reason() {
        let yuki = Some((Mascot::Yuki, "тихая история".to_string()));
        for answer in [
            "yuki: тихая история",
            "«yuki: тихая история»",
            "**Yuki** — тихая история",
            "Юки:\nтихая история",
        ] {
            assert_eq!(cast(answer), yuki, "{answer}");
        }
        assert_eq!(cast("Думаю, подойдёт yuki"), None);
        assert_eq!(cast(""), None);
        for m in Mascot::ALL {
            assert!(casting().contains(m.character().persona));
        }
    }

    #[test]
    fn a_living_text_passes_and_every_slip_is_named() {
        assert_eq!(notes(Mascot::Aya, false, GOOD, "{}"), Vec::<String>::new());
        for (text, note) in [
            ("Коротко.".to_string(), "длина"),
            (format!("{GOOD} Серий там 24."), "число"),
            (format!("{GOOD} Рэй бы спорила."), "назван маскот"),
            (format!("{GOOD} Aya agrees."), "назван маскот"),
            (format!("{GOOD} https://x.y."), "ссылка"),
            (format!("{GOOD} 🔥"), "эмодзи"),
            (format!("{GOOD} И потом"), "оборван"),
            (format!("{GOOD} Тишина — это повод — и всё."), "тире"),
        ] {
            let found = notes(Mascot::Aya, false, &text, "{}").join("; ");
            assert!(found.contains(note), "{text}: {found}");
        }
        assert!(
            notes(
                Mascot::Aya,
                false,
                &format!("{GOOD} Серий 24."),
                "серий: 24"
            )
            .is_empty()
        );
        let worn = notes(Mascot::Rei, true, "A masterpiece.", "{}").join("; ");
        assert!(worn.contains("masterpiece"), "{worn}");
    }

    #[test]
    fn the_prompt_is_the_same_character_in_both_languages() {
        for m in Mascot::ALL {
            assert!(system(m, false).starts_with(&m.character().prompt()));
            assert!(system(m, true).starts_with(&m.character().english.prompt()));
            assert!(system(m, true).contains(english::AVOID));
        }
    }
}
