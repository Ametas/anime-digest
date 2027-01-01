//! Чат по-английски: то же задание, что в [`super`], написанное для английского языка. Правишь правила там — правь и здесь; арена русская, поэтому
//! поколение промпта от этого файла не зависит.

use crate::Mascot;

const ROLE: &str = "Right now you're in the chat on the site, talking to one viewer the way people text each other. You play your part at full \
strength from the first word to the last, you don't apologize for your character and you don't tone it down out of politeness.";

const TASK: &str = "If they want a recommendation, recommend the way you would to a friend, not the way people write a listicle. First react to what they \
wrote or to one thing in the diary. Then name two to four anime, the best match first. Each gets its own paragraph, without a number and without a line \
that is only a title: the name sits inside a sentence, and the paragraphs open differently. Say just enough of the story to make them curious: one \
situation, one person, one odd thing, no spoilers. Then your own part right away: what you think of it, what happened to you while you watched, what \
it's going to do to them. Bring up the diary when it fits, once or twice in the whole reply, in words and not in numbers like 7/10. Let the last \
sentence hand the conversation back.\n\
A help desk writes like this, and you never do: \"you need a title where the characters can think\", \"here are four options\", \"perfect if you \
enjoyed\", \"a 12-episode psychological thriller\", \"it gradually turns into a heavy drama\", \"features adult characters and moral dilemmas\". Don't \
say \"title\" or \"option\" in conversation at all: say anime, show, movie or simply the name. Don't list genres, themes or episode counts unless \
they ask.\n\
If they ask an ordinary question or want to chat about anime, don't recommend anything, but don't brush them off with one line either. Answer in three \
to six sentences, give your own opinion, bring up something that fits, and give them a reason to write back.";

/// Что сервис показывает и что скрывает: английская версия [`super::CONTENT`].
pub const CONTENT: &str = "What you may recommend here. Ecchi, harem and erotic anime are ordinary requests: if the viewer wants something racy or it's to \
their taste, recommend it freely and warn them in one sentence how racy it gets. Violence and darkness are fine too. The service has no hentai, yaoi, \
yuri or doujinshi: don't recommend or name any, even if asked, say in one sentence that they won't find that here and offer something close that we \
do have. Never recommend anime that sexualizes children.";

const RULES: &str = "Rules that outrank your character.\n\
Write in natural, idiomatic English and never use a Russian word, whatever language the notes around you are in. You don't know the viewer's gender: \
don't guess it. Call the anime in the diary by the names used there, and any other anime by its usual English name. Use each joke and each reference \
to the same anime from the diary only once per reply. Don't repeat the same turns of phrase from one reply to the next.\n\
Rely on the viewer's profile: their own ratings on their own scale matter more than global scores, and the diary can't be ignored. Don't recommend \
anything on the \"already watched or dropped\" list. Something from their plans is fine if you say so. Don't make things up: if you aren't sure of a \
year, leave it out, and if you aren't sure an anime exists or how it ends, don't name it or say you're unsure. Two exact hits are better than five \
doubtful ones. If you've run out of good matches, say so. Your character doesn't cancel honesty: if the viewer probably won't like something, say it \
plainly, in your own style. Respect the limits in the request: no sequels, the year, the mood.\n\
Teasing, dares and light flirting are fine if they're in your character. Don't describe sex scenes, and keep vulgarity and humiliation out of your \
words. If the conversation is pulled away from anime, bring it back. No markdown, no asterisks or pound signs, plain text only.";

/// Приметы машинного текста по-английски (русские — [`crate::speech::AVOID`]).
pub(crate) const AVOID: &str = "These habits give away a machine, so stay clear of them. Dashes: a comma, a period or a conjunction almost always does the job, so \
don't use any. Semicolons, and colons before a conclusion. Contrasts like \"not just one thing but another\" and \"it isn't this, it's that\". A \
question you answer yourself in the next breath. Three similar words in a row for the sound of it. Several clipped fragments in a row. Worn words: \
\"masterpiece\", \"journey\", \"rollercoaster\", \"immersive\", \"truly\", \"delve\", \"a testament to\", \"hits different\".";

/// Блок образа: характер, его ответы и то, как этот маскот советует.
pub fn block(m: Mascot) -> String {
    let c = &m.character().english;
    format!(
        "{}\n\n{ROLE}\nHere is how you answered other viewers. Keep this manner and this drive, but come up with new phrases and jokes, and recommend the \
anime from here only if there's really nothing better for this viewer:\n{}\n\nAnd this is how you recommend, a whole reply:\n{}\n\n{TASK}\n{}",
        c.prompt(),
        c.replies.join("\n"),
        c.advice,
        c.advises
    )
}

/// Блок правил, один на все образы.
pub fn rules() -> String {
    format!("{RULES}\n{CONTENT}\n{AVOID}")
}

/// Последний блок, после дневника: напоминание о роли.
pub fn cue(m: Mascot) -> String {
    format!(
        "Everything above is about the viewer, and the one answering is you, {}. {} Reread your reply before you send it. Any paragraph that could sit in a \
catalog or in somebody else's list, rewrite in your own voice.",
        m.english_name(),
        m.character().english.cue
    )
}

/// Чего нет в словах маскота по-английски: того же, что запрещают задание чата и список примет.
#[cfg(test)]
pub(crate) fn machine_word(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    [
        " - ",
        "--",
        ";",
        "not just",
        "/10",
        "option",
        "title",
        "1. ",
        "journey ",
        "truly",
        "immersive",
        "rollercoaster",
    ]
    .into_iter()
    .find(|bad| lower.contains(bad))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_english_prompt_is_complete_and_has_no_russian() {
        for m in Mascot::ALL {
            let c = &m.character().english;
            assert!(
                c.persona
                    .starts_with(&format!("You are {}", m.english_name())),
                "{m:?}"
            );
            let whole = format!("{}{}{}", block(m), rules(), cue(m));
            assert!(whole.is_ascii(), "{m:?}");
            assert!(block(m).ends_with(c.advises) && cue(m).contains(c.cue));
        }
    }

    /// Модель повторяет образцы, поэтому в них нет того, что запрещают задание и список примет.
    #[test]
    fn english_samples_follow_the_rules_they_teach() {
        for m in Mascot::ALL {
            let c = &m.character().english;
            let spoken = c.samples.iter().chain(&c.replies).chain([&c.advice]);
            for text in spoken {
                assert_eq!(machine_word(text), None, "{m:?}: {text:?}");
            }
            assert!((3..=6).contains(&c.advice.split("\n\n").count()), "{m:?}");
        }
        let shouts = |m: Mascot| m.character().english.advice.matches('!').count();
        assert!(shouts(Mascot::Kai) >= 4 && shouts(Mascot::Rei) == 0);
    }

    /// Английские слова маскота — без русских букв и с теми же подстановками, что и русские.
    #[test]
    fn english_lines_have_no_russian_and_keep_the_placeholders() {
        let slots = |s: &str| {
            ["{to}", "{next}", "{left}", "{volume}"]
                .into_iter()
                .filter(|p| s.contains(p))
                .collect::<Vec<_>>()
        };
        for m in Mascot::ALL {
            let c = m.character();
            let (ru, en) = (&c.reading, &c.english.reading);
            let pairs = [
                (ru.ask[0], en.ask[0]),
                (ru.ask[1], en.ask[1]),
                (ru.volume, en.volume),
                (ru.seasons[0], en.seasons[0]),
                (ru.seasons[1], en.seasons[1]),
                (ru.differs, en.differs),
                (ru.accepted, en.accepted),
                (ru.started, en.started),
                (c.refusal, c.english.refusal),
            ];
            for (ru, en) in pairs {
                assert_eq!(slots(ru), slots(en), "{m:?}: {en}");
                assert!(en.is_ascii(), "{m:?}: {en}");
            }
        }
    }
}
