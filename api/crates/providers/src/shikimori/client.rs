//! Запросы к Shikimori: GraphQL и REST, разбор статусов ответа и постраничные выборки.

use super::*;

impl ShikimoriProvider {
    pub fn new(settings: ProviderSettings, gate: Gate) -> anyhow::Result<Self> {
        let http = crate::http_client(&settings)?;
        Ok(Self {
            settings,
            gate,
            http,
        })
    }

    /// Запрос GraphQL: общий для всех выборок разбор статуса и учёт отказов.
    pub(super) async fn query(&self, call: Call, query: &str) -> Result<Value, ProviderError> {
        let url = format!("{}/api/graphql", self.settings.base_url);
        let body = json!({ "query": query });
        let response = self
            .gate
            .execute(call.class, call.wait, || self.http.post(&url).json(&body))
            .await?;
        if !response.status().is_success() {
            let msg = format!("status {}", response.status());
            self.gate.report_failure(&msg).await;
            return Err(ProviderError::Unavailable(msg));
        }
        read_json(&self.gate, response).await
    }

    pub(super) async fn graphql(
        &self,
        call: Call,
        args: &str,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        self.graphql_of(MediaType::Anime, call, args).await
    }

    pub(super) async fn graphql_of(
        &self,
        media: MediaType,
        call: Call,
        args: &str,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let fields = match media {
            MediaType::Anime => FIELDS,
            MediaType::Manga => MANGA_FIELDS,
        };
        let json = self
            .query(
                call,
                &format!("{{ {}({args}) {{ {fields} }} }}", root(media)),
            )
            .await?;
        match parse_page_of(media, &json, &self.settings.base_url) {
            Ok(page) => Ok(page),
            Err(e) => {
                self.gate.report_failure(&e.to_string()).await;
                Err(e)
            }
        }
    }

    pub(super) async fn search_of(
        &self,
        media: MediaType,
        call: Call,
        query: &str,
        page: u32,
        limit: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        let limit = limit.clamp(1, PAGE);
        let args = format!(
            "search: {}, page: {}, limit: {limit}, censored: false",
            gql_string(query),
            page.clamp(1, 100)
        );
        let mut p = self.graphql_of(media, call, &args).await?;
        // GraphQL Shikimori не сообщает о следующей странице: полная страница значит, что она, вероятно, есть.
        p.has_more = p.items.len() + p.bad.len() >= limit as usize;
        drop_adult(&mut p);
        Ok(p)
    }

    /// Связи участников франшизы одним запросом GraphQL: вид и соседи по `sequel`/`prequel` (для `providers::story`).
    pub(super) async fn story_nodes(
        &self,
        call: Call,
        ids: &[String],
    ) -> Result<Vec<story::StoryNode>, ProviderError> {
        let ids: Vec<String> = clean_ids(ids).into_iter().take(PAGE as usize).collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let query = format!(
            "{{ animes(ids: {}, limit: {PAGE}, censored: false) {{ id kind related {{ relationKind anime {{ id }} }} }} }}",
            gql_string(&ids.join(","))
        );
        let json = self.query(call, &query).await?;
        parse_story_nodes(&json).map_err(ProviderError::BadResponse)
    }

    pub(super) async fn get_json(
        &self,
        call: Call,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Value, ProviderError> {
        let url = format!("{}{path}", self.settings.base_url);
        let response = self
            .gate
            .execute(call.class, call.wait, || self.http.get(&url).query(query))
            .await?;
        match response.status().as_u16() {
            404 => return Err(ProviderError::NotFound),
            // 401/403 с JSON-ответом самого Shikimori — закрытый список; заглушка защиты от ботов приходит HTML.
            401 | 403 => {
                let is_json = response
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v.contains("json"));
                return if is_json {
                    Err(ProviderError::Forbidden)
                } else {
                    self.gate.report_failure("403 without json").await;
                    Err(ProviderError::Unavailable("status 403".into()))
                };
            }
            s if !(200..300).contains(&s) => {
                let msg = format!("status {s}");
                self.gate.report_failure(&msg).await;
                return Err(ProviderError::Unavailable(msg));
            }
            _ => {}
        }
        read_json(&self.gate, response).await
    }
}

impl ShikimoriProvider {
    /// Страница популярного в разделе, если массовый обход разрешён.
    pub(super) async fn popular_of(
        &self,
        media: MediaType,
        call: Call,
        page: u32,
    ) -> Result<Page<SourceTitle>, ProviderError> {
        if !self.settings.bulk_crawl {
            return Err(ProviderError::Unsupported("bulk_crawl"));
        }
        let args = format!(
            "order: popularity, page: {}, limit: {PAGE}, censored: false",
            page.max(1)
        );
        let mut p = self.graphql_of(media, call, &args).await?;
        p.has_more = p.items.len() + p.bad.len() >= PAGE as usize;
        drop_adult(&mut p);
        Ok(p)
    }

    /// Публичный список раздела по нику.
    pub(super) async fn list_of(
        &self,
        media: MediaType,
        call: Call,
        user: &str,
    ) -> Result<Page<ListEntry>, ProviderError> {
        // Ник кодируется как сегмент пути; `is_nickname=1` — искать по нику, а не по числовому id.
        let profile = self
            .get_json(
                call,
                &format!("/api/users/{}", encode_segment(user)),
                &[("is_nickname", "1".into())],
            )
            .await?;
        let user_id = profile
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| ProviderError::BadResponse("user without id".into()))?;
        // 18+ среди строк списка решается по деталям тайтла, когда импорт дойдёт до него: в самом списке жанров нет.
        self.rates(media, call, user_id).await
    }

    pub(super) async fn rates(
        &self,
        media: MediaType,
        call: Call,
        user_id: i64,
    ) -> Result<Page<ListEntry>, ProviderError> {
        let mut out = Page::default();
        for page in 1..=MAX_RATES_PAGES {
            let query = [
                ("page", page.to_string()),
                ("limit", RATES_PAGE.to_string()),
            ];
            let json = self
                .get_json(
                    call,
                    &format!("/api/users/{user_id}/{}_rates", media.as_str()),
                    &query,
                )
                .await?;
            let rows = json
                .as_array()
                .ok_or_else(|| ProviderError::BadResponse("rates is not an array".into()))?;
            for row in rows {
                match parse_rate_of(media, row) {
                    Ok(e) => out.items.push(e),
                    Err(error) => out.bad.push(BadRecord {
                        external_id: row[media.as_str()].get("id").map(|v| v.to_string()),
                        error,
                        payload: row.clone(),
                    }),
                }
            }
            if rows.len() < RATES_PAGE as usize {
                return Ok(out);
            }
        }
        Ok(out)
    }
}
