//! Таблицы в постах канала (`docs/editorial.md`, «Ширина таблиц»). Ширину столбцов Telegram считает сам, задать её нельзя. Старые версии на Android
//! переносят текст ячейки по пределу ещё до того, как растянут таблицу: при двух столбцах это половина ширины, при трёх и больше две трети. Поэтому
//! столбцов всегда три: либо длинная ячейка занимает два, либо стоят три настоящих столбца. Объединения ячеек в Markdown нет, отсюда теги.

/// Вид строки; ячейки — готовый HTML.
#[derive(Clone, Copy)]
pub(super) enum Table {
    /// Название на два столбца, справа короткое значение.
    Pair,
    /// Короткое значение, название, короткое значение. Название обязательно идёт через [`lines`].
    Triple,
}

pub(super) const END: &str = "</table>";

/// Знаков в строке названия, когда по бокам от него два коротких столбца: две трети ширины и они вместе не помещаются, и старый Telegram
/// увёл бы таблицу за край экрана.
const LINE: usize = 25;

/// Название по строкам не длиннее [`LINE`]; слово длиннее стоит отдельной строкой.
pub(super) fn lines(name: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for word in name.split_whitespace() {
        match out.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= LINE => {
                line.push(' ');
                line.push_str(word);
            }
            _ => out.push(word.to_owned()),
        }
    }
    out
}

impl Table {
    /// Начало таблицы с подписями столбцов.
    pub fn head(self, labels: &[&str]) -> String {
        let labels: Vec<String> = labels.iter().map(|l| format!("<b>{l}</b>")).collect();
        let cells: Vec<&str> = labels.iter().map(String::as_str).collect();
        format!("<table bordered>{}", self.row(&cells))
    }

    pub fn row(self, cells: &[&str]) -> String {
        let styles: &[&str] = match self {
            Self::Pair => &["colspan=\"2\" align=\"left\"", "align=\"right\""],
            Self::Triple => &["align=\"left\"", "align=\"left\"", "align=\"right\""],
        };
        debug_assert_eq!(styles.len(), cells.len());
        let cells: String = styles
            .iter()
            .zip(cells)
            .map(|(style, cell)| format!("<td {style}>{cell}</td>"))
            .collect();
        format!("<tr>{cells}</tr>")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_has_three_columns() {
        let pair = format!(
            "{}{}{END}",
            Table::Pair.head(&["А", "Б"]),
            Table::Pair.row(&["в", "г"])
        );
        assert_eq!(pair.matches("colspan=\"2\"").count(), 2, "{pair}");
        assert_eq!(pair.matches("<td").count(), 4, "{pair}");
        assert_eq!(
            Table::Triple.head(&["А", "Б", "В"]),
            "<table bordered><tr><td align=\"left\"><b>А</b></td><td align=\"left\"><b>Б</b></td><td align=\"right\"><b>В</b></td></tr>"
        );
    }

    #[test]
    fn a_long_name_is_split_by_words_and_loses_nothing() {
        let name = "Прохождение параллельного мира вместе с богиней, у которой нет последователей";
        let split = lines(name);
        assert!(split.len() > 2);
        assert!(split.iter().all(|l| l.chars().count() <= LINE), "{split:?}");
        assert_eq!(split.join(" "), name);
        assert_eq!(lines("Ван-Пис"), ["Ван-Пис"]);
        let long = "О".repeat(LINE + 5);
        assert_eq!(lines(&format!("а {long} б")), ["а", &long, "б"]);
    }
}
