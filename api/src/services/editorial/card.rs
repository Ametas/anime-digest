//! Карточка тайтла в посте — таблица Telegram: название со ссылкой по центру, строка фактов по ячейкам, описание во всю ширину.
//! Объединения ячеек в Markdown нет, поэтому таблица идёт тегами: Rich Markdown их принимает, но разметку внутри не разбирает.
use super::{
    blurbs,
    titles::{Title, duration},
};
use crate::services::catalog::{
    excerpt,
    public::page::{self, esc},
    slug::slug,
};

/// Разделитель между карточками.
pub(super) const DIVIDER: &str = "\n\n---\n\n";

impl Title {
    /// Простой текст для истории и таблица для Telegram.
    pub fn card(&self, site: Option<&str>, with_year: bool) -> (String, String) {
        let name = excerpt::cut(&self.name, 140);
        let event = self.event.label();
        let facts = self.cells(with_year);
        let about = blurbs::about(self);
        let link = match site {
            Some(site) => format!(
                "<a href=\"{}\">{}</a>",
                esc(&format!("{site}{}", page::path(self.id, &slug(&self.orig)))),
                esc(&name)
            ),
            None => esc(&name),
        };
        let cols = facts.len().max(1);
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
        if let Some(event) = &event {
            rich.push_str(&wide("center", &esc(event)));
        }
        if !facts.is_empty() {
            let cells: String = facts
                .iter()
                .map(|f| format!("<td align=\"center\">{}</td>", esc(f)))
                .collect();
            rich.push_str(&format!("<tr>{cells}</tr>"));
        }
        if let Some(about) = &about {
            rich.push_str(&wide("left", &esc(about)));
        }
        rich.push_str("</table>");
        let plain = [Some(name), event, Some(facts.join(" · ")), about]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        (plain, rich)
    }

    /// Жанры, объём, время просмотра и оценка — только то, что известно.
    fn cells(&self, with_year: bool) -> Vec<String> {
        let year = self.year.filter(|_| with_year).map(|y| y.to_string());
        let size = match (self.kind.as_deref(), self.episodes) {
            (Some("movie"), _) => Some("фильм".to_owned()),
            (_, Some(n)) if n > 1 => Some(format!("{n} эп.")),
            _ => None,
        };
        let volume: Vec<String> = [year, size].into_iter().flatten().collect();
        [
            self.genres.join(", "),
            volume.join(" · "),
            // длительность серии в каталоге средняя, поэтому время примерное
            self.minutes()
                .map(|m| format!("≈ {}", duration(m)))
                .unwrap_or_default(),
            self.score
                .filter(|s| *s > 0.0)
                .map(|s| format!("★ {s:.1}"))
                .unwrap_or_default(),
        ]
        .into_iter()
        .filter(|c| !c.is_empty())
        .collect()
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
    fn the_card_is_a_table_with_a_centered_link_and_a_wide_description() {
        let (plain, rich) =
            title("Врата <Штейна> & \"Ко\"").card(Some("https://site.example"), false);
        assert_eq!(
            rich,
            "<table bordered>\
<tr><td colspan=\"4\" align=\"center\"><b><a href=\"https://site.example/anime/1-steins-gate\">Врата &lt;Штейна&gt; &amp; &quot;Ко&quot;</a></b></td></tr>\
<tr><td align=\"center\">Драма, Фантастика</td><td align=\"center\">12 эп.</td><td align=\"center\">≈ 4 ч 36 мин</td><td align=\"center\">★ 8.4</td></tr>\
<tr><td colspan=\"4\" align=\"left\">Учёный шлёт письма в прошлое.</td></tr></table>"
        );
        assert_eq!(
            plain,
            "Врата <Штейна> & \"Ко\"\nДрама, Фантастика · 12 эп. · ≈ 4 ч 36 мин · ★ 8.4\nУчёный шлёт письма в прошлое."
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
        t.kind = Some("movie".into());
        (t.duration, t.episodes) = (Some(120), Some(1));
        assert_eq!(t.cells(true), ["2011 · фильм", "≈ 2 ч"]);
        // снимок, сохранённый до новых полей, по-прежнему читается
        let old: Title =
            serde_json::from_str(r#"{"id":1,"name":"Т","episodes":3,"duration":24,"poster":null}"#)
                .unwrap();
        assert_eq!(old.cells(true), ["3 эп.", "≈ 1 ч 12 мин"]);
    }

    #[test]
    fn an_event_has_its_own_row() {
        let mut t = title("Т");
        t.event = Event {
            day: NaiveDate::from_ymd_opt(2026, 12, 22),
            premiere: true,
        };
        assert!(t.card(None, false).1.contains(
            "<tr><td colspan=\"4\" align=\"center\">Премьера во вторник, 22 декабря</td></tr><tr><td align=\"center\">Драма"
        ));
        t.event.premiere = false;
        assert!(
            t.card(None, false)
                .0
                .contains("\nФинал во вторник, 22 декабря\n")
        );
    }
}
