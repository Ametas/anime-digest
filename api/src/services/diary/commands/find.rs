//! Кандидаты для названия из фразы: общий поиск каталога, все названия найденных тайтлов и сезоны их франшиз. Своего поиска здесь нет.

use std::collections::HashMap;

use anime_commands::{
    Mention, Name, Number, Span,
    titles::{Level, compare},
};
use chrono::NaiveDate;
use sqlx::{FromRow, PgPool};

use super::{
    Targets,
    choose::{self, Ask, Choice, Title, TitleOption, by_number, choose},
    draft::What,
};
use crate::{
    error::ApiError,
    services::{
        catalog::{MAX_QUERY_CHARS, MIN_QUERY_CHARS, language, local_search},
        diary::Status,
        providers::{MediaType, story::is_side, text::normalize},
    },
};

/// Поисков на одну фразу.
const MAX_SEARCHES: usize = 12;
/// Столько тайтлов берём из поиска. Показываем пять, но «такая франшиза одна» решаем по всем: у частого слова («клинок») подходящих больше
/// страницы выдачи.
const POOL: i64 = 200;

/// Что нашлось для одного названия.
#[derive(Debug)]
pub struct Target {
    /// Название, как его сказали: по нему повторяется поиск.
    pub query: String,
    /// Число, которое не вошло ни в название, ни в сезон, ни в год: «Фрирен 9».
    pub number: Option<Number>,
    pub choice: Choice,
}

#[derive(FromRow)]
struct Row {
    id: i64,
    franchise_id: Option<i64>,
    name: String,
    name_orig: String,
    names: Vec<String>,
    kind: Option<String>,
    aired_on: Option<NaiveDate>,
    year: Option<i32>,
    episodes_total: Option<i32>,
    poster_url: Option<String>,
    side_story: Option<bool>,
    series: bool,
    status: Option<Status>,
    progress: Option<i32>,
}

/// Поиск в пределах одной фразы: повторные названия и второй разбор запас не тратят.
pub struct Finder<'a> {
    db: &'a PgPool,
    user_id: i64,
    lang: String,
    left: usize,
    found: HashMap<String, Vec<Title>>,
    /// Названия всех просмотренных кандидатов.
    names: Vec<String>,
}

impl<'a> Finder<'a> {
    pub async fn new(db: &'a PgPool, user_id: i64) -> Result<Self, ApiError> {
        Ok(Self {
            db,
            user_id,
            lang: language::of_user(db, user_id).await?,
            left: MAX_SEARCHES,
            found: HashMap::new(),
            names: Vec::new(),
        })
    }

    /// Найти кандидатов; `false` — запас поисков кончился.
    pub async fn look(&mut self, text: &str) -> Result<bool, ApiError> {
        let norm = normalize(text);
        if self.found.contains_key(&norm) {
            return Ok(true);
        }
        let titles = if (MIN_QUERY_CHARS..=MAX_QUERY_CHARS).contains(&norm.chars().count()) {
            if self.left == 0 {
                return Ok(false);
            }
            self.left -= 1;
            self.load(&norm).await?
        } else {
            Vec::new()
        };
        self.found.insert(norm, titles);
        Ok(true)
    }

    /// Есть ли среди просмотренных тайтл ровно с таким названием.
    pub fn knows(&self, text: &str) -> bool {
        self.names
            .iter()
            .any(|n| compare(text, n).is_some_and(|m| m.exact))
    }

    async fn load(&mut self, norm: &str) -> Result<Vec<Title>, ApiError> {
        let hits = local_search(self.db, self.user_id, MediaType::Anime, norm, POOL, 0).await?;
        let ids: Vec<i64> = hits.iter().map(|h| h.id).collect();
        let names: Vec<(i64, String)> = sqlx::query_as(
            "select title_id, name from catalog.title_names where title_id = any($1)",
        )
        .bind(&ids)
        .fetch_all(self.db)
        .await?;
        let close: Vec<i64> = names
            .iter()
            .filter(|(_, name)| compare(norm, name).is_some())
            .map(|(id, _)| *id)
            .collect();
        self.names.extend(names.into_iter().map(|(_, name)| name));
        self.titles_of(&close, &ids).await
    }

    /// Видимые тайтлы вместе с остальными тайтлами их франшиз. `order` — порядок выдачи поиска.
    async fn titles_of(&self, ids: &[i64], order: &[i64]) -> Result<Vec<Title>, ApiError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "select t.id, ft.franchise_id, ",
            title_name!("t", "$3"),
            " as name, t.name_orig,
                array(select n.name from catalog.title_names n where n.title_id = t.id) as names,
                t.kind, t.aired_on, extract(year from t.aired_on)::int as year, t.episodes_total, t.poster_url,
                ft.side_story, coalesce(",
            full_series!("t"),
            ", false) as series, e.status, e.progress
             from catalog.titles t
             left join catalog.franchise_titles ft on ft.title_id = t.id
             left join diary.entries e on e.title_id = t.id and e.user_id = $2
             where (t.id = any($1) or ft.franchise_id in
                    (select f.franchise_id from catalog.franchise_titles f where f.title_id = any($1)))
               and ",
            visible!("t"),
            " order by t.id"
        ))
        .bind(ids)
        .bind(self.user_id)
        .bind(&self.lang)
        .fetch_all(self.db)
        .await?;
        let rank = |id| order.iter().position(|i| *i == id).unwrap_or(usize::MAX);
        Ok(rows
            .into_iter()
            .map(|r| Title {
                rank: rank(r.id),
                id: r.id,
                franchise: r.franchise_id,
                name: r.name,
                name_orig: r.name_orig,
                names: r.names,
                aired_on: r.aired_on,
                year: r.year,
                episodes_total: r.episodes_total,
                image_url: r.poster_url,
                // тайтл без франшизы побочным быть не может
                side: r.franchise_id.is_some() && is_side(r.side_story, r.kind.as_deref()),
                side_unknown: r.side_story.is_none(),
                series: r.series,
                status: r.status,
                progress: r.progress,
            })
            .collect())
    }

    /// Тайтлы по номерам из черновика: номер от клиента ещё не значит, что тайтл виден.
    pub async fn describe(&self, ids: &[i64]) -> Result<Vec<TitleOption>, ApiError> {
        Ok(choose::describe(&self.titles_of(ids, ids).await?, ids))
    }

    /// Сезоны франшизы, в которую входит тайтл.
    pub async fn line(&self, id: i64) -> Result<Vec<TitleOption>, ApiError> {
        Ok(choose::line(&self.titles_of(&[id], &[id]).await?, id))
    }

    /// Поиск по отдельному названию: уточнённому или из открытого вопроса.
    pub async fn again(
        &mut self,
        query: &str,
        season: Option<i32>,
        part: Option<i32>,
        year: Option<i32>,
    ) -> Result<What, ApiError> {
        let whole = Name {
            text: query.to_owned(),
            span: Span { start: 0, end: 0 },
            bare: None,
        };
        let mention = Mention {
            span: whole.span,
            readings: vec![vec![whole]],
            season,
            part,
            year,
            steps: None,
            status: None,
            rating: None,
            row: None,
            number: None,
        };
        Ok(match self.mention(&mention).await? {
            Targets::Found(found) if !found.is_empty() => found[0].what(),
            _ => What::NotFound {
                query: Some(query.to_owned()),
            },
        })
    }

    /// Тайтлы упоминания. Берётся первое прочтение, где по каждому названию есть полное совпадение или часть названия; нет такого —
    /// остаток целиком становится вопросом с похожими или «не нашёл».
    pub async fn mention(&mut self, mention: &Mention) -> Result<Targets, ApiError> {
        let Some(whole) = mention.readings.first().and_then(|r| r.first()) else {
            return Ok(Targets::Unnamed);
        };
        for reading in &mention.readings {
            let mut targets = Vec::with_capacity(reading.len());
            for name in reading {
                if !self.look(searched(name)).await? {
                    return Ok(Targets::TooMany);
                }
                match self.sure(name, mention) {
                    Some(target) => targets.push(target),
                    None => break,
                }
            }
            if targets.len() == reading.len() {
                return Ok(Targets::Found(targets));
            }
        }
        Ok(Targets::Found(vec![self.similar(whole, mention)]))
    }

    fn titles(&self, name: &Name) -> &[Title] {
        self.found
            .get(&normalize(searched(name)))
            .map_or(&[], Vec::as_slice)
    }

    fn sure(&self, name: &Name, mention: &Mention) -> Option<Target> {
        let titles = self.titles(name);
        let ask = |text| Ask {
            text,
            season: mention.season,
            part: mention.part,
            year: mention.year,
        };
        let target = |query: &str, number, choice| {
            Some(Target {
                query: query.to_owned(),
                number,
                choice,
            })
        };
        let whole = choose(titles, &ask(&name.text), true);
        if whole != Choice::NotFound {
            return target(&name.text, None, whole);
        }
        let bare = name.bare.as_ref()?;
        let n = bare.number.value;
        // число в названии цифрами, а сказано словом: «Моб Психо сто»
        let digits = format!("{} {n}", bare.text);
        let spoken = choose(titles, &ask(&digits), true);
        if spoken != Choice::NotFound {
            return target(&name.text, None, spoken);
        }
        let asked = ask(&bare.text);
        if asked.year.is_none()
            && titles.iter().any(|t| t.year == Some(n))
            && let found @ Choice::Found(_) = choose(
                titles,
                &Ask {
                    year: Some(n),
                    ..asked
                },
                true,
            )
        {
            return target(&bare.text, None, found);
        }
        if asked.season.is_none()
            && let Some(found) = by_number(titles, &asked, n)
        {
            return target(&bare.text, None, found);
        }
        match choose(titles, &asked, true) {
            Choice::NotFound => None,
            choice => target(&bare.text, Some(bare.number), choice),
        }
    }

    /// Похожие названия: всегда вопрос, даже если кандидат один.
    fn similar(&self, name: &Name, mention: &Mention) -> Target {
        let (query, number) = match &name.bare {
            Some(bare) => (bare.text.as_str(), Some(bare.number)),
            None => (name.text.as_str(), None),
        };
        let titles = self.titles(name);
        let near = |text: &str| {
            titles.iter().any(|t| {
                let levels = t.names.iter().filter_map(|n| compare(text, n));
                levels.map(|m| m.level).max() == Some(Level::Similar)
            })
        };
        // «Мог Психо 100»: с числом похоже больше, чем без него
        let (query, number) = if number.is_some() && near(&name.text) && !near(query) {
            (name.text.as_str(), None)
        } else {
            (query, number)
        };
        let ask = Ask {
            text: query,
            season: mention.season,
            part: mention.part,
            year: mention.year,
        };
        match choose(titles, &ask, false) {
            // ничего не нашлось: число могло быть частью названия, поэтому уточняем его целиком
            Choice::NotFound => Target {
                query: name.text.clone(),
                number: None,
                choice: Choice::NotFound,
            },
            choice => Target {
                query: query.to_owned(),
                number,
                choice,
            },
        }
    }
}

/// Что искать: без числа на конце, чтобы один поиск ответил и на «Моб Психо 100», и на «Фрирен 9».
fn searched(name: &Name) -> &str {
    name.bare.as_ref().map_or(&name.text, |b| &b.text)
}
