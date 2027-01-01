//! Характеры маскотов. Всё, что задаёт голос маскота, лежит в одном файле на маскота: кто он, как говорит, как советует, что его цепляет, как он
//! относится к коллегам и его готовые реплики. Канал, чат на сайте, арена и реакции берут характер отсюда и добавляют только своё задание:
//! поменяли файл, и маскот изменился везде. Манера речи, общая для всех, — в `speech`.
//!
//! Модель подражает примерам сильнее, чем слушает описание, поэтому примеры и готовые реплики написаны так, как говорят люди: про быт, без
//! тире, противопоставлений и афоризмов (проверяет тест). Хочется другой манеры — меняем примеры, а не добавляем запреты.

mod aya;
mod kai;
mod rei;
mod yuki;

use crate::{
    Mascot,
    speech::{Tells, tells},
};

/// Выдуманная завязка, которую каждый маскот пересказывает по-своему: на ней слышна разница.
pub const BLURB_SOURCE: &str =
    "Школьница Мика находит в шкафу дракона, который боится темноты и просит не выключать свет";

/// С какой длины от громкого маскота ждём восклицаний и сколько их нужно.
const LOUD: (usize, usize) = (300, 2);

pub struct Character {
    /// Кто это: вкусы, привычки и манера. Без набора образов из ремесла: иначе они попадают в каждый текст.
    pub persona: &'static str,
    /// Как он говорит о чём-то своём. Ситуации чужие, чтобы их не переписывали дословно.
    pub samples: [&'static str; 4],
    /// Как он отвечает зрителю в чате: здесь характер слышен в разговоре о тайтлах. Факты в примерах настоящие, модель может на них опереться.
    pub replies: [&'static str; 3],
    /// Ответ на просьбу посоветовать, целиком: модель повторяет строй такого ответа точнее, чем выполняет его описание.
    pub advice: &'static str,
    /// Как подбирает тайтлы в чате.
    pub advises: &'static str,
    /// Готовый отказ в чате, когда вопрос не по теме, а проверка не написала его сама.
    pub refusal: &'static str,
    /// Как подаёт подборку или расписание дня одной репликой.
    pub presents: &'static str,
    /// Как рассказывает о фактах: новости, истории создания, разборы.
    pub tells: &'static str,
    /// Пост с фактами, целиком, в разметке рубрик. Тема у всех одна; факты настоящие.
    pub story: &'static str,
    /// Описание завязки [`BLURB_SOURCE`] своими словами.
    pub blurb: &'static str,
    /// Пост с мнением, целиком, в разметке рубрик. Тема у всех одна, чтобы разница была только в характере. Без такого образца модель пишет ровное эссе.
    pub column: &'static str,
    /// Говорит громко: длинный текст без восклицаний для него не годится.
    pub loud: bool,
    /// Роль одной фразой: напоминание в самом конце длинного запроса, и в чате, и в постах.
    pub cue: &'static str,
    /// На что откликается: по этому редактор выбирает, кому есть что сказать о посте.
    pub interests: &'static str,
    /// Жанры и теги каталога, о которых говорит охотнее коллег (`opinion::pick`); `old` — тайтл старше 2005 года.
    pub tastes: &'static [&'static str],
    /// Как смотрит на коллег: обращение к самому маскоту, на «ты». Подколки должны складываться в знакомые читателю отношения.
    pub colleagues: [(Mascot, &'static str); 3],
    /// Приветствия утреннего дайджеста.
    pub greetings: [&'static str; 3],
    /// Реплика дайджеста, когда модели нет.
    pub fallback: &'static str,
    pub lines: Lines,
    pub reading: Reading,
    pub english: English,
}

/// Тот же маскот по-английски, для человека с английским языком сайта: характер, образцы и готовые слова написаны заново, а не переведены
/// (`docs/i18n-design.md`). Поля значат то же, что у [`Character`]; канал русский, поэтому его образцов здесь нет.
pub struct English {
    pub persona: &'static str,
    pub samples: [&'static str; 4],
    pub replies: [&'static str; 3],
    pub advice: &'static str,
    pub advises: &'static str,
    pub cue: &'static str,
    pub refusal: &'static str,
    pub reading: Reading,
}

/// Приглашение почитать мангу после последней серии. Числа подставляет тот, кто показывает реплику: `{to}` — глава, где остановилось аниме,
/// `{next}` — с какой читать, `{left}` — сколько вышло после неё («67 глав»), `{volume}` — том. Манга это, манхва или ранобэ, реплика не называет.
pub struct Reading {
    /// Две на выбор; во второй можно говорить о том, что впереди много глав.
    pub ask: [&'static str; 2],
    /// Известен только том.
    pub volume: &'static str,
    /// Главы манхвы считают внутри сезонов, номеров не называем: приглашение и ответ на согласие.
    pub seasons: [&'static str; 2],
    /// Аниме расходится с первоисточником: зовём читать с начала.
    pub differs: &'static str,
    /// Согласились продолжить.
    pub accepted: &'static str,
    /// Согласились читать с начала (или не с главы, а с тома).
    pub started: &'static str,
}

/// Реплики рубрик на случай, когда модели нет: по две, чередуются.
pub struct Lines {
    pub binge: [&'static str; 2],
    pub weekend: [&'static str; 2],
    pub hidden: [&'static str; 2],
    pub focus: [&'static str; 2],
    /// Канал манги: вышедшие главы и продолжение после сезона.
    pub chapters: [&'static str; 2],
    pub read_on: [&'static str; 2],
}

impl Character {
    /// Образ вместе с примерами речи: начало системной части любого запроса от лица маскота.
    pub fn prompt(&self) -> String {
        format!(
            "{}\nТак ты говоришь о другом. Держи интонацию, а сами фразы и ситуации не повторяй:\n{}",
            self.persona,
            self.samples.join("\n")
        )
    }
}

impl English {
    /// То же, что [`Character::prompt`], для английского чата.
    pub fn prompt(&self) -> String {
        format!(
            "{}\nThis is how you talk about other things. Keep the tone, but don't reuse the phrases or the situations:\n{}",
            self.persona,
            self.samples.join("\n")
        )
    }
}

impl Mascot {
    pub fn character(self) -> &'static Character {
        match self {
            Mascot::Aya => &aya::AYA,
            Mascot::Rei => &rei::REI,
            Mascot::Yuki => &yuki::YUKI,
            Mascot::Kai => &kai::KAI,
        }
    }

    /// Приметы машинного текста и то, что выбивается из характера автора.
    pub fn tells(self, text: &str) -> Tells {
        let mut found = tells(text);
        let quiet = text.matches('!').count() < LOUD.1 && text.chars().count() >= LOUD.0;
        if self.character().loud && quiet {
            found.weight += 3;
            found.notes.push(
                "слишком спокойно для тебя: ты говоришь громко, с восклицаниями и жестами, перебиваешь себя и споришь с читателем".into(),
            );
        }
        found
    }

    /// Отношение к коллеге; к самому себе — пусто.
    pub fn about(self, other: Mascot) -> &'static str {
        let known = self.character().colleagues.iter();
        known
            .into_iter()
            .find(|(m, _)| *m == other)
            .map_or("", |(_, text)| text)
    }

    /// Назван ли маскот в тексте, в любом падеже. Только целые слова: «Аяка» и «Каин» не считаются.
    pub fn mentioned(self, text: &str) -> bool {
        let forms: &[&str] = match self {
            Mascot::Aya => &["Ая", "Аи", "Ае", "Аю", "Аей"],
            Mascot::Rei => &["Рэй"],
            Mascot::Yuki => &["Юки"],
            Mascot::Kai => &["Кай", "Кая", "Каю", "Каем", "Кае"],
        };
        text.split(|c: char| !c.is_alphabetic())
            .any(|w| forms.contains(&w))
    }

    /// «Писал» или «писала»: род маскота для служебных фраз.
    pub fn wrote(self) -> &'static str {
        match self {
            Mascot::Kai => "писал",
            _ => "писала",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Mascot::*;

    #[test]
    fn every_character_is_complete_and_named() {
        for m in Mascot::ALL {
            let c = m.character();
            assert!(
                c.persona.starts_with(&format!("Ты — {}", m.name())),
                "{m:?}"
            );
            let gender = if m == Kai {
                "в мужском роде"
            } else {
                "в женском роде"
            };
            assert!(c.persona.contains(gender), "{m:?}");
            assert!(c.samples.iter().all(|s| c.prompt().contains(s)));
        }
    }

    #[test]
    fn every_pair_has_its_own_attitude_that_names_the_colleague() {
        let mut seen = std::collections::HashSet::new();
        for me in Mascot::ALL {
            for other in Mascot::ALL {
                let text = me.about(other);
                assert_eq!(text.is_empty(), me == other);
                assert!(
                    text.is_empty() || (other.mentioned(text) && seen.insert(text)),
                    "{me:?} {other:?}"
                );
            }
        }
    }

    #[test]
    fn names_are_found_as_whole_words_in_any_case() {
        assert!(Aya.mentioned("Спросите у Аи, она знает"));
        assert!(Kai.mentioned("Каю бы понравилось"));
        assert!(Yuki.mentioned("«Юки» права"));
        assert!(!Aya.mentioned("Аяка вернулась") && !Kai.mentioned("Каин и какая-то каю"));
    }

    #[test]
    fn ready_lines_are_free_of_what_we_forbid_the_model() {
        for m in Mascot::ALL {
            let c = m.character();
            let l = &c.lines;
            let r = &c.reading;
            let ready = [
                &l.binge, &l.weekend, &l.hidden, &l.focus, &r.ask, &r.seasons,
            ];
            for line in c
                .samples
                .iter()
                .chain(&c.replies)
                .chain([&c.advice, &c.refusal, &c.column, &c.story, &c.blurb])
                .chain(&c.greetings)
                .chain([&c.fallback, &r.volume, &r.differs, &r.accepted, &r.started])
                .chain(ready.into_iter().flatten())
            {
                assert_eq!(tells(line), Tells::default(), "{line}");
            }
        }
    }

    #[test]
    fn sample_columns_differ_by_temper_and_are_split_into_parts() {
        for m in Mascot::ALL {
            let c = m.character().column;
            assert!((350..=700).contains(&c.chars().count()), "{m:?}");
            assert!(
                c.starts_with("Коротко: ") && c.contains("\n\nИтог: "),
                "{m:?}"
            );
            assert_eq!(c.matches("\n\n== ").count(), 1, "{m:?}");
            assert!((2..=3).contains(&c.matches("\n- ").count()), "{m:?}");
            assert_eq!(m.tells(c), Tells::default(), "{m:?}");
        }
        assert!(Kai.character().column.matches('!').count() >= 5);
        assert!(!Rei.character().column.contains('!'));
    }

    #[test]
    fn sample_stories_keep_the_form_of_the_rubrics() {
        for m in Mascot::ALL {
            let c = m.character();
            assert!((450..=900).contains(&c.story.chars().count()), "{m:?}");
            assert_eq!(m.tells(c.story), Tells::default(), "{m:?}");
            assert_eq!(c.story.matches("\n\n== ").count(), 2, "{m:?}");
            assert!(
                c.story.contains("\nКоротко: ") && c.story.contains("\n\nИтог: "),
                "{m:?}"
            );
            assert!((90..=220).contains(&c.blurb.chars().count()), "{m:?}");
        }
    }

    #[test]
    fn a_calm_long_text_is_out_of_character_only_for_a_loud_mascot() {
        let calm =
            "Теперь даю второй шанс, если вижу героя, за которого хочется держаться. ".repeat(5);
        assert!(Kai.tells(&calm).notes[0].contains("слишком спокойно"));
        assert_eq!(Rei.tells(&calm), Tells::default());
        assert_eq!(
            Kai.tells("Я уже выделил время на просмотр."),
            Tells::default()
        );
    }

    /// Словарь сайта: путь от `web/`.
    fn site_json(path: &str) -> serde_json::Value {
        let path = format!("{}/../../../web/{path}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Реплики маскотов на сайте лежат в переводах, но говорит их тот же маскот: проверяем их теми же правилами.
    #[test]
    fn mascot_lines_on_the_site_follow_the_same_speech() {
        let common = site_json("packages/i18n/locales/ru/common.json");
        let site = site_json("apps/site/locales/ru/site.json");
        for m in Mascot::ALL {
            let id = m.key();
            let hello = &common["mascots"][id]["hello"];
            let answer = &site["landing"]["features"]["mascot"]["personas"][id]["answer"];
            let awards = common["awards"]["lines"][id].as_object().unwrap();
            let thinking = common["mascots"][id]["thinking"].as_array().unwrap();
            for line in awards.values().chain(thinking).chain([hello, answer]) {
                let line = line.as_str().unwrap();
                assert_eq!(tells(line), Tells::default(), "{id}: {line}");
            }
        }
    }

    /// Реакции окна команд: два повода у каждого маскота на обоих языках, правила речи у языков свои.
    #[test]
    fn diary_command_reactions_follow_the_speech_of_both_languages() {
        for lang in ["ru", "en"] {
            let common = site_json(&format!("packages/i18n/locales/{lang}/common.json"));
            let mut seen = std::collections::HashSet::new();
            for m in Mascot::ALL {
                let lines = common["mascots"][m.key()]["diaryCommands"]
                    .as_object()
                    .unwrap();
                assert_eq!(lines.len(), 2, "{lang} {m:?}");
                for reason in ["silence", "high_finish"] {
                    let line = lines[reason].as_str().unwrap();
                    assert!((20..=100).contains(&line.chars().count()), "{line}");
                    assert!(seen.insert(line.to_owned()), "{line}");
                    assert_eq!(line.contains('!'), m.character().loud, "{line}");
                    if lang == "ru" {
                        assert_eq!(tells(line), Tells::default(), "{line}");
                    } else {
                        assert!(line.is_ascii(), "{line}");
                        assert_eq!(crate::chat::english::machine_word(line), None, "{line}");
                    }
                }
            }
        }
    }
}
