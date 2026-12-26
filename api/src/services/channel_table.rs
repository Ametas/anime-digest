//! Таблицы в постах канала. Telegram на телефоне переносит текст ячейки по пределу ещё до того, как растянет таблицу: при двух столбцах это
//! половина ширины, при трёх две трети. Поэтому столбцов всегда три, а длинная ячейка занимает два: ей хватает места, и таблица не шире экрана
//! (`docs/editorial.md`, «Ширина таблиц»). Объединения ячеек в Markdown нет, отсюда теги.

/// Какая из двух ячеек строки длинная.
#[derive(Clone, Copy)]
pub(super) enum Wide {
    /// Название, а справа короткое значение.
    First,
    /// Слева короткое значение, дальше название.
    Last,
}

pub(super) const END: &str = "</table>";

impl Wide {
    /// Начало таблицы с подписями столбцов.
    pub fn head(self, [left, right]: [&str; 2]) -> String {
        let row = self.row([&format!("<b>{left}</b>"), &format!("<b>{right}</b>")]);
        format!("<table bordered>{row}")
    }

    /// Строка; ячейки — готовый HTML.
    pub fn row(self, [left, right]: [&str; 2]) -> String {
        match self {
            Self::First => format!(
                "<tr><td colspan=\"2\" align=\"left\">{left}</td><td align=\"right\">{right}</td></tr>"
            ),
            Self::Last => format!(
                "<tr><td align=\"left\">{left}</td><td colspan=\"2\" align=\"left\">{right}</td></tr>"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_has_three_columns() {
        for wide in [Wide::First, Wide::Last] {
            let table = format!("{}{}{END}", wide.head(["А", "Б"]), wide.row(["в", "г"]));
            assert_eq!(table.matches("colspan=\"2\"").count(), 2, "{table}");
            assert_eq!(table.matches("<td").count(), 4, "{table}");
        }
    }
}
