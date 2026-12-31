//! Каналы редакции. Очередь, модерация и маскоты общие, а у каждой рубрики свой канал: аниме или манга (`docs/manga/channel.md`).
use super::EditorialRubric;
use crate::services::channel::EditorialChannel;

/// Как слова общих заданий звучат в канале манги.
const MANGA_WORDS: [(&str, &str); 6] = [
    ("об аниме", "о манге"),
    ("«Аниме под микроскопом»", "«Манга под микроскопом»"),
    ("вокруг аниме", "вокруг манги"),
    ("зрительской", "читательской"),
    ("о зрителях", "о читателях"),
    ("не смотрел", "не читал"),
];

/// Слова и задания канала: нужны только сервису публикаций.
pub(crate) trait ChannelRules: Sized + Copy {
    /// Задание модели словами этого канала. Задания написаны для канала об аниме.
    fn task(self, text: &str) -> String;
    /// Задание, которое словами не поправить: у манги свои термины и свои факты (`manga_tasks.rs`).
    fn pick<T>(self, anime: T, manga: T) -> T;
    fn thoughts(self) -> EditorialRubric;
    fn recap(self) -> EditorialRubric;
    fn news(self) -> EditorialRubric;
    /// Рубрика «Свой пост» этого канала.
    fn note(self) -> EditorialRubric;
}

impl ChannelRules for EditorialChannel {
    /// Задание модели словами этого канала. Задания написаны для канала об аниме.
    fn task(self, text: &str) -> String {
        match self {
            Self::Anime => text.to_owned(),
            Self::Manga => MANGA_WORDS
                .iter()
                .fold(text.to_owned(), |t, (from, to)| t.replace(from, to)),
        }
    }

    /// Задание, которое словами не поправить: у манги свои термины и свои факты (`manga_tasks.rs`).
    fn pick<T>(self, anime: T, manga: T) -> T {
        match self {
            Self::Anime => anime,
            Self::Manga => manga,
        }
    }

    fn thoughts(self) -> EditorialRubric {
        self.pick(EditorialRubric::Thoughts, EditorialRubric::MangaThoughts)
    }

    fn recap(self) -> EditorialRubric {
        self.pick(EditorialRubric::Recap, EditorialRubric::MangaRecap)
    }

    fn news(self) -> EditorialRubric {
        self.pick(EditorialRubric::News, EditorialRubric::MangaNews)
    }

    /// Рубрика «Свой пост» этого канала.
    fn note(self) -> EditorialRubric {
        match self {
            Self::Anime => EditorialRubric::Note,
            Self::Manga => EditorialRubric::MangaNote,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::channel::Channels;

    #[test]
    fn a_channel_has_its_own_rubrics_and_words() {
        let manga = EditorialChannel::Manga.rubrics();
        assert!(manga.contains(&"manga_chapters") && !manga.contains(&"binge"));
        assert!(
            EditorialChannel::Anime
                .rubrics()
                .iter()
                .all(|c| !manga.contains(c))
        );
    }

    #[test]
    fn shared_tasks_never_speak_of_watching_in_the_manga_channel() {
        use super::super::{blurbs, chapters, facts, picks, pitch, stories, thoughts};
        let shared = [
            blurbs::TASK,
            chapters::TASK,
            facts::BRIEF,
            picks::HIDDEN,
            picks::WEEKEND,
            pitch::TASK,
            stories::DETAILS,
            stories::FORM,
            stories::MICROSCOPE,
            thoughts::REACT,
            thoughts::THINK,
            crate::services::channel_voice::RETELL,
        ];
        for task in shared {
            assert_eq!(EditorialChannel::Anime.task(task), task);
            let manga = EditorialChannel::Manga.task(task).to_lowercase();
            for word in ["аниме", "зрител", "смотре"] {
                assert!(!manga.contains(word), "{word}: {manga}");
            }
        }
    }

    #[test]
    fn the_bot_may_speak_only_for_configured_channels() {
        let both = Channels {
            anime: Some(-1),
            manga: Some(-2),
        };
        assert!(both.owns(-1) && both.owns(-2) && !both.owns(0) && !both.owns(-3));
        assert!(Channels::default().owns(0) && !Channels::default().owns(-2));
    }
}
