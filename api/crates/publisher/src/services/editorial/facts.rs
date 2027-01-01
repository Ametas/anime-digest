//! Факты с дословными цитатами. Модель выписывает факт и место в источнике, код проверяет, что цитата там действительно есть.
//! Пост потом пишется только по прошедшим проверку фактам, поэтому выдуманному взяться неоткуда. Ошибку в самом источнике это не ловит.
use super::ChannelRules;
use super::*;
use crate::services::channel_voice;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct EditorialFact {
    pub fact: String,
    /// Дословный отрывок источника, на котором держится факт.
    pub quote: String,
}

pub(super) const BRIEF: &str = "Ты — редактор, который проверяет факты. Выпиши из источника факты для короткого поста об аниме. Каждый факт — одно законченное предложение \
по-русски, понятное без контекста, и к нему дословная цитата из источника на языке источника: непрерывный отрывок до трёхсот знаков, скопированный без изменений и \
сокращений. Факт утверждает ровно то, что сказано в цитате: если там предположение или слова участника, так и напиши. Числа в факте только те, что есть в цитате, \
и цифрами. Не добавляй ничего от себя, не выписывай сюжет, оценки критиков, продажи и списки. Ответь только массивом JSON без пояснений: \
[{\"fact\":\"…\",\"quote\":\"…\"}]. Подходящих фактов нет — верни [].";

/// `focus` — какие именно факты нужны рубрике. Возвращает только подтверждённые.
pub(super) async fn extract(
    llm: &Llm,
    model: &ModelSpec,
    channel: EditorialChannel,
    focus: &str,
    source: &str,
    patience: std::time::Duration,
) -> Result<Vec<EditorialFact>, channel_voice::Silent> {
    let system = vec![channel.task(BRIEF), focus.into()];
    let text = format!("Источник:\n{source}");
    let answer = channel_voice::ask_within(patience, llm, model, system, text).await?;
    Ok(confirmed(json_items(&answer), source))
}

/// Массив JSON из ответа модели: пояснения вокруг и негодные записи отбрасываем.
pub(super) fn json_items<T: serde::de::DeserializeOwned>(answer: &str) -> Vec<T> {
    let (Some(from), Some(to)) = (answer.find('['), answer.rfind(']')) else {
        return vec![];
    };
    let raw: Vec<serde_json::Value> = answer
        .get(from..=to)
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    raw.into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

/// Только буквы и цифры через один пробел: кавычки, тире и переносы у источника и модели расходятся.
fn plain(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn confirmed(facts: Vec<EditorialFact>, source: &str) -> Vec<EditorialFact> {
    let source = format!(" {} ", plain(source));
    let mut seen = std::collections::HashSet::new();
    facts
        .into_iter()
        .map(|f| EditorialFact {
            fact: f.fact.split_whitespace().collect::<Vec<_>>().join(" "),
            quote: f.quote.split_whitespace().collect::<Vec<_>>().join(" "),
        })
        .filter(|f| {
            let quote = plain(&f.quote);
            (10..=400).contains(&f.fact.chars().count())
                && (15..=500).contains(&quote.chars().count())
                && !f.fact.contains("://")
                // границы слов: цитата не должна совпасть с серединой слова
                && source.contains(&format!(" {quote} "))
                && anime_mascots::speech::numbers_within(&f.fact, &f.quote)
                && seen.insert(quote)
        })
        .take(12)
        .collect()
}

/// Факты для модели, которая пишет пост: без цитат, чтобы не переносить чужие формулировки.
pub(super) fn brief(facts: &[EditorialFact]) -> String {
    facts
        .iter()
        .map(|f| format!("— {}", f.fact))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Сообщение модератору: на чём держится пост. В канал не уходит.
pub(super) fn evidence(facts: &[EditorialFact], source: Option<&str>) -> String {
    let mut text = "Проверка фактов. Цитаты найдены в источнике дословно.".to_owned();
    if let Some(source) = source {
        text.push_str(&format!("\n{source}"));
    }
    for f in facts {
        let item = format!("\n\n• {}\n«{}»", f.fact, f.quote);
        // предел сообщения Telegram — 4096 знаков, ниже ещё может стоять пост коллеги
        if text.chars().count() + item.chars().count() > 2900 {
            break;
        }
        text.push_str(&item);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_facts_with_a_real_quote_and_its_numbers_survive() {
        let source = "The anime was made in about 6 months. Abe was still writing the final script \n after episode 7 “aired”.";
        let fact = |fact: &str, quote: &str| EditorialFact {
            fact: fact.into(),
            quote: quote.into(),
        };
        let kept = confirmed(
            vec![
                fact(
                    "Аниме сделали примерно за 6 месяцев.",
                    "The anime was made in about 6 months",
                ),
                fact(
                    "Финал дописывали после показа 7 серии.",
                    "writing the final script after episode 7 \"aired\"",
                ),
                fact(
                    "Аниме сделали за 5 месяцев.",
                    "made in about 6 months. Abe was",
                ),
                fact(
                    "Над сериалом работали 6 месяцев подряд.",
                    "The anime was made within 6 months",
                ),
                fact(
                    "Повтор той же цитаты с фактом.",
                    "the anime was made in about 6 months!",
                ),
                fact(
                    "Обрывок слова не считается цитатой.",
                    "ime was made in about 6 mont",
                ),
                fact("Слишком короткая цитата тут.", "Abe was"),
            ],
            source,
        );
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert!(brief(&kept).starts_with("— Аниме сделали примерно за 6 месяцев.\n— Финал"));
        assert!(!brief(&kept).contains("made"));
        let text = evidence(&kept, Some("https://source.example"));
        assert!(text.contains("https://source.example") && text.contains("«The anime was made"));
        assert!(evidence(&vec![kept[0].clone(); 200], None).chars().count() <= 4096);
    }

    #[test]
    fn json_is_found_inside_an_explanation() {
        let items: Vec<EditorialFact> =
            json_items("Вот:\n```json\n[{\"fact\":\"а\",\"quote\":\"б\"},{\"fact\":1}]\n```");
        assert_eq!(items.len(), 1);
        for junk in ["", "нет массива", "] [", "[не json]"] {
            assert!(json_items::<EditorialFact>(junk).is_empty(), "{junk}");
        }
    }
}
