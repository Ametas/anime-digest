//! Состав франшизы у Kitsu по связям `mediaRelationships` (`anime/{id}/media-relationships?include=destination`). Один запрос на аниме: у Kitsu
//! нет пакетного запроса связей, поэтому обход в ширину ограничен [`MAX_TITLES`] участниками. Вид и дату выхода участника даёт `included`
//! запроса его соседа (поэтому отдельного запроса на каждого не нужно, кроме стартового тайтла). Манга и другие виды носителей отбрасываются.

use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

use super::{
    Call, Franchise, FranchiseMember, Provider, ProviderError, kitsu::KitsuProvider, story,
    types::canonical_kind,
};

/// Роли связи, по которым аниме считаются одной франшизой. Не берём `character`, `other` и `adaptation` (она ведёт к манге).
const RELATIONS: [&str; 9] = [
    "sequel",
    "prequel",
    "alternative_setting",
    "alternative_version",
    "side_story",
    "parent_story",
    "summary",
    "full_story",
    "spinoff",
];
/// Предел обхода: столько участников (и запросов) у одной франшизы.
const MAX_TITLES: usize = 25;
/// Связей на страницу ответа (больше сервер не отдаёт) и сколько страниц читается у одного тайтла.
const PAGE: usize = 20;
const MAX_PAGES: usize = 3;

/// Сосед по связи: id аниме у Kitsu, вид и время выхода (секунды Unix) из `included`.
#[derive(Debug, PartialEq)]
pub struct Edge {
    pub id: i64,
    pub kind: Option<String>,
    pub at: Option<i64>,
    pub role: String,
}

/// Разбор ответа `media-relationships?include=destination`: связи с аниме (манга и прочее отброшены) и признак следующей страницы.
pub fn parse_edges(json: &Value) -> Result<(Vec<Edge>, bool), String> {
    let data = json
        .get("data")
        .and_then(Value::as_array)
        .ok_or("kitsu: no data in relationships response")?;
    let mut included: BTreeMap<i64, &Value> = BTreeMap::new();
    for row in json
        .get("included")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if row.get("type").and_then(Value::as_str) == Some("anime")
            && let Some(id) = row_id(row)
        {
            included.insert(id, row);
        }
    }
    let mut edges = Vec::new();
    for rel in data {
        let Some(role) = rel.pointer("/attributes/role").and_then(Value::as_str) else {
            continue;
        };
        let dest = rel.pointer("/relationships/destination/data");
        if dest.and_then(|d| d.get("type")).and_then(Value::as_str) != Some("anime") {
            continue;
        }
        let Some(id) = dest.and_then(row_id) else {
            continue;
        };
        let row = included.get(&id);
        edges.push(Edge {
            id,
            kind: row.and_then(|r| kind_and_date(r).0),
            at: row.and_then(|r| kind_and_date(r).1),
            role: role.to_string(),
        });
    }
    let more = json
        .pointer("/links/next")
        .and_then(Value::as_str)
        .is_some();
    Ok((edges, more))
}

fn row_id(v: &Value) -> Option<i64> {
    v.get("id")?.as_str()?.parse().ok().filter(|i| *i > 0)
}

/// Вид (канонический) и время выхода записи аниме.
pub fn kind_and_date(row: &Value) -> (Option<String>, Option<i64>) {
    let kind = row
        .pointer("/attributes/subtype")
        .and_then(Value::as_str)
        .and_then(canonical_kind);
    let at = row
        .pointer("/attributes/startDate")
        .and_then(Value::as_str)
        .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|d| d.and_utc().timestamp());
    (kind, at)
}

impl KitsuProvider {
    /// Связи одного аниме (до [`MAX_PAGES`] страниц).
    async fn relations_of(&self, call: Call, id: i64) -> Result<Vec<Edge>, ProviderError> {
        let mut out = Vec::new();
        for page in 0..MAX_PAGES {
            let json = self
                .get(
                    call,
                    &format!("anime/{id}/media-relationships"),
                    &[
                        ("include", "destination".to_string()),
                        ("fields[anime]", "subtype,startDate".to_string()),
                        ("page[limit]", PAGE.to_string()),
                        ("page[offset]", (page * PAGE).to_string()),
                    ],
                )
                .await?;
            let (edges, more) = match parse_edges(&json) {
                Ok(r) => r,
                Err(e) => {
                    Provider::gate(self).report_failure(&e).await;
                    return Err(ProviderError::BadResponse(e));
                }
            };
            out.extend(edges);
            if !more {
                break;
            }
        }
        Ok(out)
    }

    /// Вид и время выхода стартового тайтла (его самого в связях соседей может не быть). Нет тайтла — `NotFound`.
    async fn kind_and_date_of(
        &self,
        call: Call,
        id: i64,
    ) -> Result<(Option<String>, Option<i64>), ProviderError> {
        let json = self
            .get(
                call,
                &format!("anime/{id}"),
                &[("fields[anime]", "subtype,startDate".to_string())],
            )
            .await?;
        let row = json
            .get("data")
            .ok_or_else(|| ProviderError::BadResponse("kitsu: no data in anime response".into()))?;
        Ok(kind_and_date(row))
    }

    pub(super) async fn franchise_of(
        &self,
        call: Call,
        external_id: &str,
    ) -> Result<Franchise, ProviderError> {
        let start: i64 = external_id
            .parse()
            .ok()
            .filter(|i| *i > 0)
            .ok_or(ProviderError::NotFound)?;
        // id → (вид, время выхода); обход в ширину
        let mut found: BTreeMap<i64, (Option<String>, Option<i64>)> = BTreeMap::new();
        found.insert(start, self.kind_and_date_of(call, start).await?);
        let mut nodes: Vec<story::StoryNode> = Vec::new();
        let mut queue = VecDeque::from([start]);
        let mut fetched = 0usize;
        while let Some(id) = queue.pop_front() {
            if fetched >= MAX_TITLES {
                break;
            }
            let edges = match self.relations_of(call, id).await {
                Ok(e) => e,
                // пропавший участник обхода не отменяет остальных
                Err(ProviderError::NotFound) if id != start => continue,
                Err(e) => return Err(e),
            };
            fetched += 1;
            let role_is = |set: &[&str]| edges.iter().any(|e| set.contains(&e.role.as_str()));
            nodes.push(story::StoryNode {
                id: id.to_string(),
                kind: found.get(&id).and_then(|f| f.0.clone()),
                chain: edges
                    .iter()
                    .filter(|e| matches!(e.role.as_str(), "sequel" | "prequel"))
                    .map(|e| e.id.to_string())
                    .collect(),
                side: role_is(&["full_story", "parent_story"]),
            });
            for e in edges
                .iter()
                .filter(|e| RELATIONS.contains(&e.role.as_str()))
            {
                if !found.contains_key(&e.id) && found.len() < MAX_TITLES {
                    found.insert(e.id, (e.kind.clone(), e.at));
                    queue.push_back(e.id);
                }
            }
        }
        let mut members: Vec<(i64, Option<i64>)> =
            found.iter().map(|(id, (_, at))| (*id, *at)).collect();
        members.sort_by_key(|(id, at)| (at.unwrap_or(i64::MAX), *id));
        // ключ франшизы — наименьший id Kitsu в ней: один и тот же из любого её тайтла
        let key = members
            .iter()
            .map(|(id, _)| *id)
            .min()
            .map(|i| i.to_string());
        let order: Vec<String> = members.iter().map(|(id, _)| id.to_string()).collect();
        let main = story::main_story(&nodes, &order);
        Ok(Franchise {
            key,
            main,
            members: members
                .iter()
                .enumerate()
                .map(|(n, (id, at))| FranchiseMember {
                    external_id: id.to_string(),
                    weight: -(n as i64),
                    at: *at,
                })
                .collect(),
            ..Franchise::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn edges_keep_anime_only_with_kind_and_date_from_included() {
        let doc = json!({
            "data": [
                {"attributes": {"role": "sequel"}, "relationships": {"destination": {"data": {"type": "anime", "id": "7"}}}},
                {"attributes": {"role": "adaptation"}, "relationships": {"destination": {"data": {"type": "manga", "id": "7"}}}},
                {"attributes": {"role": "side_story"}, "relationships": {"destination": {"data": {"type": "anime", "id": "9"}}}}
            ],
            "included": [
                {"type": "anime", "id": "7", "attributes": {"subtype": "TV", "startDate": "2024-01-05"}},
                {"type": "manga", "id": "7", "attributes": {"subtype": "manga"}}
            ],
            "links": {"next": "https://kitsu.io/next"}
        });
        let (edges, more) = parse_edges(&doc).unwrap();
        assert!(more);
        assert_eq!(edges.len(), 2, "{edges:?}");
        assert_eq!(edges[0].id, 7);
        assert_eq!(edges[0].kind.as_deref(), Some("tv"));
        assert_eq!(edges[0].at, Some(1_704_412_800));
        assert_eq!(edges[1].kind, None, "соседа нет в included");
    }
}
