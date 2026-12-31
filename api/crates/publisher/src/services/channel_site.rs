//! Ссылки из постов канала на страницы тайтлов: одно правило для рубрик и утреннего дайджеста.
use super::{
    catalog::{
        public::page::{self, esc},
        slug::slug,
    },
    providers::MediaType,
};

/// Наш сайт, миниапп хаба (если включён) и метка рубрики: по ней аналитика узнаёт, какой пост привёл человека (Telegram этого не сообщает).
#[derive(Clone, Copy)]
pub(super) struct Site<'a> {
    pub base: &'a str,
    pub app: Option<&'a str>,
    pub rubric: &'a str,
}

impl<'a> Site<'a> {
    /// `None` — адрес сайта не задан: пост выходит без ссылок.
    pub fn new(base: Option<&'a str>, app: Option<&'a str>, rubric: &'a str) -> Option<Self> {
        base.map(|base| Self { base, app, rubric })
    }

    /// Страница тайтла. Канал читают в Telegram, поэтому при включённом миниаппе ссылка открывает его: там человек сразу вошёл.
    /// Что открыть, разбирает сайт (`features/telegram/start.ts`).
    pub fn title(&self, media: MediaType, id: i64, orig: &str) -> String {
        match self.app {
            Some(app) => format!("{app}={}-{id}_channel-{}", media.as_str(), self.tag()),
            None => format!(
                "{}{}?from=channel-{}",
                self.base,
                page::path(media, id, &slug(orig)),
                self.tag()
            ),
        }
    }

    /// Метка для аналитики: в параметре запуска `_` разделяет части.
    fn tag(&self) -> String {
        self.rubric.replace('_', "-")
    }
}

/// Название ссылкой на страницу тайтла, а без сайта просто названием. `name` — готовый HTML.
pub(super) fn link(
    site: Option<Site<'_>>,
    media: MediaType,
    id: i64,
    orig: &str,
    name: &str,
) -> String {
    match site {
        Some(site) => format!(
            "<a href=\"{}\">{name}</a>",
            esc(&site.title(media, id, orig))
        ),
        None => name.to_owned(),
    }
}
