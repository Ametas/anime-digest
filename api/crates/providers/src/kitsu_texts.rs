//! Английские названия и описания Kitsu по номерам MyAnimeList (`docs/i18n-design.md`): до 20 тайтлов одним запросом
//! `mappings?filter[externalSite]=myanimelist/…&include=item`. Берём только тексты: статусы, оценки и прочие данные каталога этот путь не трогает.

use serde_json::Value;

use super::{
    Call, MediaType, ProviderError,
    kitsu::{KitsuProvider, SEARCH_PAGE},
    text::{clean_description, numeric_ids},
};

/// Больше сервер за раз не отдаёт.
pub const TEXTS_BATCH: usize = SEARCH_PAGE;
/// Подпись длиннее — уже не имя автора.
const CREDIT_CHARS: usize = 80;

/// Тексты тайтла на английском.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TitleText {
    pub mal_id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    /// Чей текст описания: «MAL Rewrite», «Crunchyroll». Показываем подписью.
    pub credit: Option<String>,
}

impl KitsuProvider {
    pub(super) async fn texts(
        &self,
        media: MediaType,
        call: Call,
        mal_ids: &[String],
    ) -> Result<Vec<TitleText>, ProviderError> {
        let ids = numeric_ids(mal_ids, TEXTS_BATCH);
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let kind = media.as_str();
        let json = self
            .get(
                call,
                "mappings",
                &[
                    ("filter[externalSite]", format!("myanimelist/{kind}")),
                    ("filter[externalId]", ids.join(",")),
                    ("include", "item".into()),
                    ("fields[mappings]", "externalId,item".into()),
                    (
                        &format!("fields[{kind}]"),
                        "titles,canonicalTitle,synopsis".into(),
                    ),
                    ("page[limit]", TEXTS_BATCH.to_string()),
                ],
            )
            .await?;
        parse(&json)
    }
}

fn parse(json: &Value) -> Result<Vec<TitleText>, ProviderError> {
    let list = |key: &str| json.get(key).and_then(Value::as_array);
    let rows =
        list("data").ok_or_else(|| ProviderError::BadResponse("mappings without data".into()))?;
    let empty = Vec::new();
    let items = list("included").unwrap_or(&empty);
    let mut out: Vec<TitleText> = Vec::new();
    for row in rows {
        let Some(mal_id) = row
            .pointer("/attributes/externalId")
            .and_then(Value::as_str)
        else {
            continue;
        };
        let link = |k: &str| {
            row.pointer(&format!("/relationships/item/data/{k}"))
                .and_then(Value::as_str)
        };
        let Some(attrs) = items
            .iter()
            .find(|i| {
                link("id").is_some()
                    && i["id"].as_str() == link("id")
                    && i["type"].as_str() == link("type")
            })
            .and_then(|i| i.get("attributes"))
        else {
            continue;
        };
        let text = |p: &str| {
            attrs
                .pointer(p)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
        };
        let (description, credit) = text("/synopsis").map(split_credit).unwrap_or_default();
        let found = TitleText {
            mal_id: mal_id.to_owned(),
            name: text("/titles/en")
                .or_else(|| text("/titles/en_us"))
                .map(str::to_owned),
            description: Some(description).filter(|d| !d.is_empty()),
            credit,
        };
        // на один номер бывает две записи Kitsu: берём ту, где есть описание
        match out.iter_mut().find(|t| t.mal_id == found.mal_id) {
            Some(known) if known.description.is_none() => *known = found,
            Some(_) => {}
            None => out.push(found),
        }
    }
    Ok(out)
}

/// Описание без хвоста и автор из него: `… (Source: ANN)`, `… [Written by MAL Rewrite]`. Примечания после автора и абзац `Note: …` к сюжету не относятся.
fn split_credit(raw: &str) -> (String, Option<String>) {
    let lower = raw.to_ascii_lowercase();
    let tag = ["(source:", "[source:", "[written by", "(written by"]
        .iter()
        .filter_map(|t| lower.rfind(t).map(|at| (at, at + t.len())))
        .min();
    let (body, credit) = match tag {
        Some((at, end)) => {
            let rest = &raw[end..];
            let name = rest[..rest.find([')', ']', '\n']).unwrap_or(rest.len())].trim();
            (&raw[..at], Some(name.to_owned()))
        }
        None => (raw, None),
    };
    let lower = body.to_ascii_lowercase();
    let note = ["\nnote:", "\nnotes:"]
        .iter()
        .filter_map(|n| lower.find(n))
        .min();
    let body = &body[..note.unwrap_or(body.len())];
    let credit = credit.filter(|c| !c.is_empty() && c.chars().count() <= CREDIT_CHARS);
    (clean_description(body), credit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_author_is_kept_apart_from_the_text() {
        let split = |raw| {
            let (text, credit) = split_credit(raw);
            (text, credit.unwrap_or_default())
        };
        let same = |raw, text: &str, credit: &str| {
            assert_eq!(split(raw), (text.to_owned(), credit.to_owned()), "{raw}");
        };
        same("A story.\n\n(Source: ANN)", "A story.", "ANN");
        same(
            "A story.\n[Written by MAL Rewrite]",
            "A story.",
            "MAL Rewrite",
        );
        same(
            "A story.\n\n(Source: Tappytoon)\n\nNote: Chapter count includes a prologue.",
            "A story.",
            "Tappytoon",
        );
        same("A story.\n\nNote: Won an award.", "A story.", "");
        same("The source: a spring.", "The source: a spring.", "");
        same("(Source: X)", "", "X");
    }

    #[test]
    fn texts_are_found_by_the_number_and_a_second_record_does_not_hide_the_first() {
        let row = |mal: &str, id: &str| json!({"attributes": {"externalId": mal}, "relationships": {"item": {"data": {"type": "anime", "id": id}}}});
        let item = |id: &str, en: Value, synopsis: Value| json!({"type": "anime", "id": id, "attributes": {"titles": {"en": en, "en_jp": "Romaji"}, "canonicalTitle": "Canonical", "synopsis": synopsis}});
        let page = json!({
            "data": [row("1535", "7"), row("1535", "8"), row("20", "9"), row("30", "404")],
            "included": [
                item("7", json!("Death Note"), json!(null)),
                item("8", json!("Death Note"), json!("A shinigami.<br>(Source: Viz)")),
                item("9", json!(null), json!("")),
            ],
        });
        let texts = parse(&page).unwrap();
        assert_eq!(texts.len(), 2, "{texts:?}");
        assert_eq!(texts[0].description.as_deref(), Some("A shinigami."));
        assert_eq!(texts[0].credit.as_deref(), Some("Viz"));
        // английского названия нет: ромадзи у каталога уже есть, за английское его не выдаём
        assert_eq!((&texts[1].name, &texts[1].description), (&None, &None));
        assert!(parse(&json!({"errors": []})).is_err());
    }
}
