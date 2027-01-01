//! Персонажи и сэйю: главные герои тайтлов и имена исполнителей — GraphQL, описание персонажа и список исполнителей — REST `GET /api/characters/{id}`
//! (в GraphQL исполнителей нет).

use super::*;
use crate::characters::{Character, CharacterDetails, Person};

fn text(v: &Value, key: &str) -> Option<String> {
    s(v, key).map(str::to_owned)
}

fn poster(v: &Value) -> Option<String> {
    v["poster"]["mainUrl"]
        .as_str()
        .filter(|u| u.starts_with("https://"))
        .map(str::to_owned)
}

/// Ответ `animes { id characterRoles { rolesEn character { id } } }` → номера главных героев по тайтлам, в порядке источника.
pub(super) fn parse_main_roles(titles: &[Value]) -> Vec<(String, Vec<String>)> {
    titles
        .iter()
        .filter_map(|title| {
            let heroes = title["characterRoles"]
                .as_array()?
                .iter()
                .filter(|r| {
                    r["rolesEn"]
                        .as_array()
                        .is_some_and(|roles| roles.iter().any(|x| x == "Main"))
                })
                .filter_map(|r| text(&r["character"], "id"))
                .collect();
            Some((text(title, "id")?, heroes))
        })
        .collect()
}

/// Ответ `characters { … }` → персонажи по номеру; без имени пропускаем.
pub(super) fn parse_characters(json: &Value) -> Result<HashMap<String, Character>, ProviderError> {
    Ok(list(json, "characters")?
        .iter()
        .filter_map(|c| {
            let id = text(c, "id")?;
            Some((
                id.clone(),
                Character {
                    external_id: id,
                    name: text(c, "name")?,
                    name_ru: text(c, "russian"),
                    name_ja: text(c, "japanese"),
                    poster_url: poster(c),
                },
            ))
        })
        .collect())
}

fn list<'a>(json: &'a Value, key: &str) -> Result<&'a Vec<Value>, ProviderError> {
    json["data"][key]
        .as_array()
        .ok_or_else(|| ProviderError::Unavailable(format!("graphql: no {key}")))
}

/// Shikimori считает узлы ответа и отказывает, если их слишком много: у «Детектива Конана» больше двух тысяч персонажей.
fn too_big(err: &ProviderError) -> bool {
    matches!(err, ProviderError::Unavailable(msg) if msg.contains("budget exceeded"))
}

/// Ответ `GET /api/characters/{id}`.
pub(super) fn parse_character(json: &Value) -> Result<CharacterDetails, String> {
    let voices = json["seyu"].as_array().ok_or("character without seyu")?;
    Ok(CharacterDetails {
        description: s(json, "description")
            .map(clean_description)
            .filter(|d| !d.is_empty()),
        voices: voices
            .iter()
            .filter_map(|p| p["id"].as_i64().map(|id| id.to_string()))
            .collect(),
    })
}

fn parse_people(json: &Value) -> Result<Vec<Person>, ProviderError> {
    Ok(list(json, "people")?
        .iter()
        .filter_map(|p| {
            Some(Person {
                external_id: text(p, "id")?,
                name: text(p, "name")?,
                name_ru: text(p, "russian"),
                name_ja: text(p, "japanese"),
                poster_url: poster(p),
            })
        })
        .collect())
}

impl ShikimoriProvider {
    /// В два шага: сначала номера главных героев, потом их имена. Одним запросом нельзя: имена всех второстепенных не помещаются в предел ответа.
    pub(super) async fn main_characters_of(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<HashMap<String, Vec<Character>>, ProviderError> {
        let roles = self.main_roles(call, ids).await?;
        let mut wanted: Vec<&str> = roles
            .iter()
            .flat_map(|(_, heroes)| heroes)
            .map(String::as_str)
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        let mut known = HashMap::new();
        for part in wanted.chunks(PAGE as usize) {
            let args = gql_string(&part.join(","));
            let json = self
                .query(
                    call,
                    &format!(
                        "{{ characters(ids: {args}, limit: {PAGE}) {{ id name russian japanese poster {{ mainUrl }} }} }}"
                    ),
                )
                .await?;
            known.extend(parse_characters(&json)?);
        }
        Ok(roles
            .into_iter()
            .map(|(title, heroes)| {
                let heroes = heroes.iter().filter_map(|id| known.get(id).cloned());
                (title, heroes.collect())
            })
            .collect())
    }

    /// Пакет, который не поместился в предел ответа, делим пополам. Не поместился один тайтл — его в ответе нет.
    async fn main_roles(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Vec<(String, Vec<String>)>, ProviderError> {
        let mut parts = vec![ids];
        let mut found = Vec::new();
        while let Some(part) = parts.pop() {
            let Some(args) = ids_args(part) else { continue };
            let query = format!(
                "{{ animes({args}) {{ id characterRoles {{ rolesEn character {{ id }} }} }} }}"
            );
            let json = self.query(call, &query).await?;
            match graphql_list(MediaType::Anime, &json) {
                Ok(titles) => found.extend(parse_main_roles(titles)),
                Err(err) if too_big(&err) && part.len() > 1 => {
                    let (a, b) = part.split_at(part.len() / 2);
                    parts.extend([a, b]);
                }
                Err(err) if too_big(&err) => {
                    tracing::warn!(title = ?part, "shikimori: too many characters, skipped");
                }
                Err(err) => return Err(err),
            }
        }
        Ok(found)
    }

    pub(super) async fn character_of(
        &self,
        call: Call,
        id: &str,
    ) -> Result<CharacterDetails, ProviderError> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ProviderError::NotFound);
        }
        let json = self
            .get_json(call, &format!("/api/characters/{id}"), &[])
            .await?;
        parse_character(&json).map_err(ProviderError::BadResponse)
    }

    /// Люди по номерам в том порядке, в каком их спросили: он и есть порядок исполнителей персонажа.
    pub(super) async fn people_of(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Vec<Person>, ProviderError> {
        let ids = clean_ids(ids);
        let mut found = Vec::with_capacity(ids.len());
        for part in ids.chunks(PAGE as usize) {
            // в отличие от тайтлов и персонажей, номера людей — массив, а не строка через запятую
            let args = serde_json::to_string(part).unwrap_or_default();
            let json = self
                .query(
                    call,
                    &format!(
                        "{{ people(ids: {args}, limit: {PAGE}) {{ id name russian japanese poster {{ mainUrl }} }} }}"
                    ),
                )
                .await?;
            found.extend(parse_people(&json)?);
        }
        found.sort_by_key(|p| ids.iter().position(|id| *id == p.external_id));
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_main_characters_are_taken() {
        let json = json!([{"id": "1535", "characterRoles": [
            {"rolesEn": ["Supporting"], "character": {"id": "75"}},
            {"rolesEn": ["Main"], "character": {"id": "71"}},
            {"rolesEn": ["Main"], "character": {"id": "80"}},
        ]}, {"id": "2", "characterRoles": []}]);
        assert_eq!(
            parse_main_roles(json.as_array().unwrap()),
            [
                ("1535".into(), vec!["71".into(), "80".into()]),
                ("2".into(), vec![])
            ]
        );
        let found = parse_characters(&json!({"data": {"characters": [
            {"id": "71", "name": "L Lawliet", "russian": "Эл", "japanese": "エル", "poster": {"mainUrl": "https://img/71.webp"}},
            {"id": "80", "name": "Light Yagami", "russian": "", "japanese": null, "poster": null},
            {"id": "81"},
        ]}}))
        .unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(
            found["71"].poster_url.as_deref(),
            Some("https://img/71.webp")
        );
        assert_eq!(found["80"].name_ru, None);
        assert!(parse_characters(&json!({"errors": []})).is_err());
    }

    #[test]
    fn a_character_keeps_text_without_markup_and_the_order_of_voices() {
        let c = parse_character(&json!({
            "description": "Дружил с [character=46494]Армином[/character].\r\n[spoiler=спойлер]Ушёл.[/spoiler]",
            "seyu": [{"id": 672}, {"id": 732}, {"name": "без номера"}],
        }))
        .unwrap();
        assert_eq!(c.description.as_deref(), Some("Дружил с Армином.\nУшёл."));
        assert_eq!(c.voices, ["672", "732"]);
        let empty = parse_character(&json!({"description": null, "seyu": []})).unwrap();
        assert!(empty.description.is_none() && empty.voices.is_empty());
        assert!(parse_character(&json!({"error": 1})).is_err());
    }
}
