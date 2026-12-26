//! Карточка тайтла в посте — таблица Telegram: название со ссылкой, жанры, строка коротких фактов по ячейкам. Описание идёт абзацем под ней:
//! в ячейке Telegram на телефоне переносит текст раньше края (`docs/editorial.md`, «Ширина таблиц»). По ячейкам стоит только короткое,
//! иначе таблица шире экрана.
//! Объединения ячеек в Markdown нет, поэтому таблица идёт тегами: Rich Markdown их принимает, но разметку внутри не разбирает.
use super::{
    blurbs,
    titles::{Title, duration, plural},
};
use crate::services::catalog::{
    excerpt,
    public::page::{self, esc},
    slug::slug,
};
use crate::services::{channel_voice::escape, providers::MediaType};

/// Наш сайт, миниапп хаба (если включён) и метка рубрики: по ней аналитика узнаёт, какой пост привёл человека (Telegram этого не сообщает).
#[derive(Clone, Copy)]
pub(super) struct Site<'a> {
    pub base: &'a str,
    pub app: Option<&'a str>,
    pub rubric: &'a str,
}

impl Site<'_> {
    /// Страница тайтла. Канал читают в Telegram, поэтому при включённом миниаппе ссылка открывает его: там человек сразу вошёл.
    /// Что открыть, разбирает сайт (`features/telegram/start.ts`).
    pub(super) fn title(&self, media: MediaType, id: i64, orig: &str) -> String {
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

/// Разделитель между карточками.
pub(super) const DIVIDER: &str = "\n\n---\n\n";

impl Title {
    /// Название: ссылка на страницу тайтла, если сайт известен.
    pub fn link(&self, site: Option<Site<'_>>) -> String {
        let name = esc(&excerpt::cut(&self.name, 140));
        let media = if self.manga {
            MediaType::Manga
        } else {
            MediaType::Anime
        };
        match site {
            Some(site) => format!(
                "<a href=\"{}\">{name}</a>",
                esc(&site.title(media, self.id, &self.orig))
            ),
            None => name,
        }
    }

    /// Простой текст для истории и таблица для Telegram.
    pub fn card(&self, site: Option<Site<'_>>, with_year: bool) -> (String, String) {
        let name = excerpt::cut(&self.name, 140);
        let event = self.event.label();
        let kind = self.kind_line(with_year);
        let facts = self.cells();
        let about = blurbs::about(self);
        let link = self.link(site);
        // при двух столбцах длинная строка переносится уже на половине ширины, поэтому первый факт занимает два и столбцов становится три
        let spread = usize::from(facts.len() == 2);
        let cols = (facts.len() + spread).max(1);
        // ячейка во всю ширину; у таблицы из одного столбца объединять нечего
        let wide = |align: &str, html: &str| {
            let span = if cols > 1 {
                format!(" colspan=\"{cols}\"")
            } else {
                String::new()
            };
            format!("<tr><td{span} align=\"{align}\">{html}</td></tr>")
        };
        let mut rich = format!(
            "<table bordered>{}",
            wide("center", &format!("<b>{link}</b>"))
        );
        for line in [&event, &self.mark, &kind].into_iter().flatten() {
            rich.push_str(&wide("center", &esc(line)));
        }
        if !facts.is_empty() {
            let cells: String = facts
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let span = if i < spread { " colspan=\"2\"" } else { "" };
                    format!("<td{span} align=\"center\">{}</td>", esc(f))
                })
                .collect();
            rich.push_str(&format!("<tr>{cells}</tr>"));
        }
        rich.push_str("</table>");
        if let Some(about) = &about {
            rich.push_str(&format!("\n\n{}", escape(about)));
        }
        let plain = [
            Some(name),
            event,
            self.mark.clone(),
            kind,
            Some(facts.join(" · ")),
            about,
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
        (plain, rich)
    }

    /// Жанры и год: строка любой длины переносится сама и ширину таблицы не раздувает.
    fn kind_line(&self, with_year: bool) -> Option<String> {
        let year = self.year.filter(|_| with_year).map(|y| y.to_string());
        // чтобы читатель знал, что листать придётся сверху вниз
        let form = match self.kind.as_deref() {
            Some("manhwa") => Some("Манхва".to_owned()),
            Some("manhua") => Some("Маньхуа".to_owned()),
            _ => None,
        };
        let parts: Vec<String> = [form, Some(self.genres.join(", ")), year]
            .into_iter()
            .flatten()
            .filter(|p| !p.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    /// Объём, время просмотра и оценка — только то, что известно.
    fn cells(&self) -> Vec<String> {
        let score = self.score.filter(|s| *s > 0.0).map(|s| format!("★ {s:.1}"));
        if self.manga {
            let count = |n: Option<i32>, one, few, many| {
                n.filter(|n| *n > 0)
                    .map(|n| format!("{n} {}", plural(n.into(), one, few, many)))
            };
            let chapters = count(self.chapters, "глава", "главы", "глав");
            let volumes = count(self.volumes, "том", "тома", "томов");
            return [chapters, volumes, score].into_iter().flatten().collect();
        }
        let size = match (self.kind.as_deref(), self.episodes) {
            (Some("movie"), _) => Some("фильм".to_owned()),
            (_, Some(n)) if n > 1 => Some(format!("{n} эп.")),
            _ => None,
        };
        // длительность серии в каталоге средняя, поэтому время примерное
        let time = self.minutes().map(|m| format!("≈ {}", duration(m)));
        [size, time, score].into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::titles::{Event, tests::title},
        *,
    };
    use chrono::NaiveDate;

    #[test]
    fn the_card_is_a_table_with_a_centered_link_and_the_description_goes_below() {
        let (plain, rich) = title("Врата <Штейна> & \"Ко\"").card(
            Some(Site {
                base: "https://site.example",
                app: None,
                rubric: "news",
            }),
            false,
        );
        assert_eq!(
            rich,
            "<table bordered>\
<tr><td colspan=\"3\" align=\"center\"><b><a href=\"https://site.example/anime/1-steins-gate?from=channel-news\">Врата &lt;Штейна&gt; &amp; &quot;Ко&quot;</a></b></td></tr>\
<tr><td colspan=\"3\" align=\"center\">Драма, Фантастика</td></tr>\
<tr><td align=\"center\">12 эп.</td><td align=\"center\">≈ 4 ч 36 мин</td><td align=\"center\">★ 8.4</td></tr></table>\n\nУчёный шлёт письма в прошлое."
        );
        assert_eq!(
            plain,
            "Врата <Штейна> & \"Ко\"\nДрама, Фантастика\n12 эп. · ≈ 4 ч 36 мин · ★ 8.4\nУчёный шлёт письма в прошлое."
        );
    }

    #[test]
    fn with_the_mini_app_the_link_opens_it() {
        let site = Site {
            base: "https://site.example",
            app: Some("https://t.me/hub_bot?startapp"),
            rubric: "news",
        };
        assert_eq!(
            site.title(MediaType::Anime, 5, "Steins Gate"),
            "https://t.me/hub_bot?startapp=anime-5_channel-news"
        );
        let manga = Site {
            rubric: "manga_weekend",
            ..site
        };
        assert_eq!(
            manga.title(MediaType::Manga, 7, "Berserk"),
            "https://t.me/hub_bot?startapp=manga-7_channel-manga-weekend"
        );
    }

    #[test]
    fn unknown_facts_leave_no_empty_cells() {
        let mut t = title("Т");
        (t.duration, t.score, t.genres, t.episodes, t.about) = (None, None, vec![], Some(2), None);
        assert_eq!(
            t.card(None, false).1,
            "<table bordered><tr><td align=\"center\"><b>Т</b></td></tr><tr><td align=\"center\">2 эп.</td></tr></table>"
        );
        t.episodes = None;
        assert_eq!(
            t.card(None, false).1,
            "<table bordered><tr><td align=\"center\"><b>Т</b></td></tr></table>"
        );
        // два факта: столбцов всё равно три, иначе жанры переносились бы на половине ширины
        (t.genres, t.duration, t.score) = (vec!["Драма".into()], Some(24), Some(8.4));
        assert!(t.card(None, false).1.ends_with(
            "<tr><td colspan=\"3\" align=\"center\">Драма</td></tr><tr><td colspan=\"2\" align=\"center\">≈ 24 мин</td><td align=\"center\">★ 8.4</td></tr></table>"
        ), "{}", t.card(None, false).1);
        (t.genres, t.score) = (vec![], None);
        t.kind = Some("movie".into());
        (t.duration, t.episodes) = (Some(120), Some(1));
        assert_eq!(t.cells(), ["фильм", "≈ 2 ч"]);
        assert_eq!(t.kind_line(true).as_deref(), Some("2011"));
        assert_eq!(t.kind_line(false), None);
        // снимок, сохранённый до новых полей, по-прежнему читается
        let old: Title =
            serde_json::from_str(r#"{"id":1,"name":"Т","episodes":3,"duration":24,"poster":null}"#)
                .unwrap();
        assert_eq!(old.cells(), ["3 эп.", "≈ 1 ч 12 мин"]);
    }

    #[test]
    fn manga_is_measured_in_chapters_and_volumes() {
        let mut t = title("Т");
        (t.manga, t.chapters, t.volumes) = (true, Some(41), Some(5));
        (t.kind, t.mark) = (
            Some("manhwa".into()),
            Some("Аниме дошло до главы 80".into()),
        );
        assert_eq!(t.cells(), ["41 глава", "5 томов", "★ 8.4"]);
        let (plain, rich) = t.card(None, true);
        assert!(
            plain.starts_with("Т\nАниме дошло до главы 80\nМанхва · Драма, Фантастика · 2011\n"),
            "{plain}"
        );
        assert!(
            rich.contains("align=\"center\">Аниме дошло до главы 80</td>"),
            "{rich}"
        );
    }

    #[test]
    fn an_event_has_its_own_row() {
        let mut t = title("Т");
        t.event = Event {
            day: NaiveDate::from_ymd_opt(2026, 12, 22),
            premiere: true,
        };
        assert!(t.card(None, false).1.contains(
            "<tr><td colspan=\"3\" align=\"center\">Премьера во вторник, 22 декабря</td></tr><tr><td colspan=\"3\" align=\"center\">Драма, Фантастика</td></tr>"
        ));
        t.event.premiere = false;
        assert!(
            t.card(None, false)
                .0
                .contains("\nФинал во вторник, 22 декабря\n")
        );
    }

    /// Ширину на телефоне задаёт сумма ячеек: самые длинные значения должны помещаться в узкий экран.
    #[test]
    fn the_cells_stay_narrow_enough_for_a_phone() {
        let mut t = title("Т");
        (t.episodes, t.duration) = (Some(148), Some(24));
        t.genres = vec![
            "Приключения".into(),
            "Фантастика".into(),
            "Сверхъестественное".into(),
        ];
        let cells = t.cells();
        assert_eq!(cells, ["148 эп.", "≈ 59 ч 12 мин", "★ 8.4"]);
        assert!(cells.concat().chars().count() <= 26, "{cells:?}");
    }
}
