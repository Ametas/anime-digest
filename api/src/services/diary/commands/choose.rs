//! Выбрать тайтл или спросить: чистое правило над найденными кандидатами (`docs/voice-commands.md`, «Поиск тайтла и сезона»).

use anime_commands::titles::{Level, Match, compare};
use chrono::NaiveDate;
use serde::Serialize;
use utoipa::ToSchema;

use super::{contract::CommandQuestionCode, seasons::trusted};
use crate::services::{catalog::numbering::Numbered, diary::Status};

/// Сколько вариантов показываем в вопросе.
pub const MAX_OPTIONS: usize = 5;

/// Кандидат или другой тайтл его франшизы.
#[derive(Debug, Clone)]
pub struct Title {
    pub id: i64,
    pub franchise: Option<i64>,
    /// На языке профиля.
    pub name: String,
    pub name_orig: String,
    /// Все известные названия.
    pub names: Vec<String>,
    pub aired_on: Option<NaiveDate>,
    pub year: Option<i32>,
    pub episodes_total: Option<i32>,
    pub image_url: Option<String>,
    /// Побочная история, в том числе по запасному правилу.
    pub side: bool,
    /// Признака побочной истории в каталоге ещё нет.
    pub side_unknown: bool,
    /// Полноценный сериал: может быть сезоном.
    pub series: bool,
    pub status: Option<Status>,
    pub progress: Option<i32>,
    /// Место в поиске; у остальных тайтлов франшизы — после всех.
    pub rank: usize,
}

/// Что сказано о тайтле.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ask<'a> {
    pub text: &'a str,
    pub season: Option<i32>,
    pub part: Option<i32>,
    pub year: Option<i32>,
}

/// Вариант вопроса; он же выбранный тайтл.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[schema(as = CommandOption)]
pub struct TitleOption {
    pub title_id: i64,
    pub display_name: String,
    pub season: Option<i32>,
    pub part: Option<i32>,
    pub year: Option<i32>,
    pub episodes_total: Option<i32>,
    pub in_diary: Option<Status>,
    pub progress: Option<i32>,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    Title,
    Season,
    Part,
}

impl Question {
    /// `questions[].code` контракта.
    pub fn code(self) -> CommandQuestionCode {
        match self {
            Question::Title => CommandQuestionCode::ChooseTitle,
            Question::Season => CommandQuestionCode::ChooseSeason,
            Question::Part => CommandQuestionCode::ChoosePart,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Found(TitleOption),
    Ask {
        question: Question,
        options: Vec<TitleOption>,
        /// Подошло больше, чем показано: предложить уточнить год.
        more: bool,
    },
    NotFound,
}

struct Hit<'a> {
    title: &'a Title,
    found: Match,
}

/// Тайтл сезонной линии и его номер.
struct Place<'a> {
    title: &'a Title,
    number: Option<Numbered>,
}

impl Place<'_> {
    fn season(&self) -> Option<i32> {
        self.number.and_then(|n| i32::try_from(n.season).ok())
    }

    fn part(&self) -> Option<i32> {
        self.number?.part.and_then(|n| i32::try_from(n).ok())
    }

    fn option(&self) -> TitleOption {
        let t = self.title;
        TitleOption {
            title_id: t.id,
            display_name: t.name.clone(),
            season: self.season(),
            part: self.part(),
            year: t.year,
            episodes_total: t.episodes_total,
            in_diary: t.status,
            progress: t.progress,
            image_url: t.image_url.clone(),
        }
    }
}

fn alone(title: &Title) -> Place<'_> {
    Place {
        title,
        number: None,
    }
}

fn question(question: Question, places: &[&Place]) -> Choice {
    Choice::Ask {
        question,
        options: places
            .iter()
            .take(MAX_OPTIONS)
            .map(|p| p.option())
            .collect(),
        more: places.len() > MAX_OPTIONS,
    }
}

/// Тайтл без франшизы — сам себе франшиза.
fn story(t: &Title) -> i64 {
    t.franchise.unwrap_or(-t.id)
}

/// Лучшее совпадение среди названий тайтла.
fn best(text: &str, t: &Title) -> Option<Match> {
    t.names.iter().filter_map(|n| compare(text, n)).max()
}

/// Франшиза с подошедшими тайтлами.
struct Story<'a> {
    hits: Vec<Hit<'a>>,
    /// Основная сериальная линия по дате выхода.
    line: Vec<Place<'a>>,
}

impl<'a> Story<'a> {
    fn new(id: i64, titles: &'a [Title], hits: Vec<Hit<'a>>) -> Self {
        // полноценный сериал с тем же названием, но вне основной истории, — ремейк или другая ветка
        let rival = |t: &Title| t.side && hits.iter().any(|h| h.title.id == t.id);
        let mut line: Vec<&Title> = titles
            .iter()
            .filter(|t| story(t) == id && t.series && (!t.side || rival(t)))
            .collect();
        let rivals = line.len() > 1 && line.iter().any(|t| t.side);
        line.sort_by_key(|t| (t.aired_on.is_none(), t.aired_on, t.id));
        let numbers = trusted(&line, rivals);
        let line = line
            .into_iter()
            .zip(numbers)
            .map(|(title, number)| Place { title, number })
            .collect();
        Self { hits, line }
    }

    fn rank(&self) -> usize {
        self.hits.iter().map(|h| h.title.rank).min().unwrap_or(0)
    }

    fn in_line(&self, title: &Title) -> bool {
        self.line.iter().any(|p| p.title.id == title.id)
    }

    fn hit(&self, place: &Place) -> Option<Match> {
        let found = self.hits.iter().find(|h| h.title.id == place.title.id);
        found.map(|h| h.found)
    }

    /// Сезоны для вопроса: «Смотрю» первым, остальные по номеру.
    fn seasons<'b>(pool: &[&'b Place<'a>]) -> Vec<&'b Place<'a>> {
        let mut list = pool.to_vec();
        list.sort_by_key(|p| {
            let number = p
                .season()
                .map_or((i32::MAX, 0), |s| (s, p.part().unwrap_or(1)));
            (p.title.status != Some(Status::Watching), number)
        });
        list
    }

    /// Название подошло ровно одному сезону, и это не первый: «Токийский гуль √A». Имя первого сезона называет всю франшизу, поэтому не решает.
    /// Если у первого вовсе нет имени этой письменностью, единственность ничего не значит.
    fn own_name(&self, text: &str) -> Option<&Place<'a>> {
        let mut named = self.line.iter().filter(|p| self.hit(p).is_some());
        let (only, None) = (named.next()?, named.next()) else {
            return None;
        };
        let first = &self.line[0].title;
        let cyrillic = |s: &str| s.chars().any(|c| matches!(c, 'а'..='я' | 'А'..='Я'));
        let comparable = first.names.iter().any(|n| cyrillic(n) == cyrillic(text));
        let exact = self.hit(only).is_some_and(|m| m.exact);
        (exact && comparable && only.title.id != first.id).then_some(only)
    }

    fn choose(&self, ask: &Ask) -> Choice {
        let narrowed = ask.season.is_some() || ask.part.is_some();
        if !self.hits.iter().any(|h| self.in_line(h.title)) {
            return self.outside_the_line(narrowed);
        }
        if !narrowed && let Some(place) = self.own_name(ask.text) {
            return Choice::Found(place.option());
        }
        // номер в самом названии («Фрирен 2») уже отобрал нужные тайтлы
        let numbered = ask.text.ends_with(|c: char| c.is_ascii_digit());
        let pool: Vec<&Place> = self
            .line
            .iter()
            .filter(|p| !numbered || self.hit(p).is_some())
            .collect();
        let fits: Vec<&Place> = pool
            .iter()
            .copied()
            .filter(|p| ask.season.is_none() || p.season() == ask.season)
            .collect();
        let Some(first) = fits.first() else {
            return question(Question::Season, &Self::seasons(&pool));
        };
        let same = fits.iter().all(|p| p.season() == first.season());
        let one_season = fits.len() == 1 || same && first.season().is_some();
        if !one_season {
            return question(Question::Season, &Self::seasons(&fits));
        }
        let Some(part) = ask.part else {
            return match fits.as_slice() {
                [only] => Choice::Found(only.option()),
                _ => question(Question::Part, &Self::seasons(&fits)),
            };
        };
        let parts: Vec<&&Place> = fits
            .iter()
            .filter(|p| p.part().unwrap_or(1) == part)
            .collect();
        match (parts.as_slice(), fits.len()) {
            ([only], _) => Choice::Found(only.option()),
            // частей у сезона нет: «вторая часть» могла значить «второй сезон»
            (_, 1) => question(Question::Season, &Self::seasons(&pool)),
            _ => question(Question::Part, &Self::seasons(&fits)),
        }
    }

    /// Подошли только фильмы, OVA и спешлы. Их выбирают по полному собственному названию.
    fn outside_the_line(&self, narrowed: bool) -> Choice {
        if let [hit] = self.hits.as_slice()
            && !narrowed
            && (hit.found.level == Level::Full || self.line.is_empty())
        {
            return Choice::Found(alone(hit.title).option());
        }
        let places: Vec<Place> = self.hits.iter().map(|h| alone(h.title)).collect();
        question(Question::Title, &places.iter().collect::<Vec<_>>())
    }

    /// Чем франшиза представлена в вопросе «какой тайтл».
    fn sample(&self, ask: &Ask) -> Option<TitleOption> {
        match self.choose(ask) {
            Choice::Found(option) => Some(option),
            Choice::Ask { options, .. } => options.into_iter().next(),
            Choice::NotFound => None,
        }
    }

    /// Все подошедшие тайтлы и сезоны этого года.
    fn of_year(&self, year: i32) -> Vec<TitleOption> {
        let line = self.line.iter().map(Place::option);
        let other = self
            .hits
            .iter()
            .filter(|h| !self.in_line(h.title))
            .map(|h| alone(h.title).option());
        line.chain(other).filter(|o| o.year == Some(year)).collect()
    }
}

/// Вопрос «какой тайтл»: записи дневника первыми, дальше порядок поиска.
fn which(mut options: Vec<TitleOption>) -> Choice {
    options.sort_by_key(|o| o.in_diary.is_none());
    let more = options.len() > MAX_OPTIONS;
    options.truncate(MAX_OPTIONS);
    Choice::Ask {
        question: Question::Title,
        options,
        more,
    }
}

/// Известные тайтлы по номерам, в том же порядке. Номера сезонов — те же, что при поиске.
pub fn describe(titles: &[Title], ids: &[i64]) -> Vec<TitleOption> {
    let asked: Vec<&Title> = ids
        .iter()
        .filter_map(|id| titles.iter().find(|t| t.id == *id))
        .collect();
    asked
        .iter()
        .map(|title| {
            let found = Match {
                level: Level::Full,
                exact: false,
            };
            let hits = asked
                .iter()
                .filter(|t| story(t) == story(title))
                .map(|title| Hit { title, found })
                .collect();
            let own = Story::new(story(title), titles, hits);
            let place = own.line.iter().find(|p| p.title.id == title.id);
            place.map_or_else(|| alone(title).option(), Place::option)
        })
        .collect()
}

/// Сезонная линия, в которую входит тайтл.
pub fn line(titles: &[Title], id: i64) -> Vec<TitleOption> {
    let Some(title) = titles.iter().find(|t| t.id == id) else {
        return Vec::new();
    };
    let own = Story::new(story(title), titles, Vec::new());
    own.line.iter().map(Place::option).collect()
}

/// Решить по кандидатам. `sure` — только совпадения, по которым можно выбирать; без него — похожие названия, и тогда всегда вопрос.
pub fn choose(titles: &[Title], ask: &Ask, sure: bool) -> Choice {
    let mut hits: Vec<Hit> = titles
        .iter()
        .filter_map(|title| {
            let found = best(ask.text, title)?;
            Some(Hit { title, found })
        })
        .filter(|h| (h.found.level > Level::Similar) == sure)
        .collect();
    let Some(level) = hits.iter().map(|h| h.found.level).max() else {
        return Choice::NotFound;
    };
    hits.retain(|h| h.found.level == level);
    hits.sort_by_key(|h| (h.title.rank, h.title.id));
    let mut ids: Vec<i64> = Vec::new();
    for hit in &hits {
        if !ids.contains(&story(hit.title)) {
            ids.push(story(hit.title));
        }
    }
    let mut stories: Vec<Story> = ids
        .into_iter()
        .map(|id| {
            let (own, rest) = std::mem::take(&mut hits)
                .into_iter()
                .partition(|h| story(h.title) == id);
            hits = rest;
            Story::new(id, titles, own)
        })
        .collect();
    stories.sort_by_key(Story::rank);
    if let Some(year) = ask.year {
        let mut dated: Vec<TitleOption> = stories.iter().flat_map(|s| s.of_year(year)).collect();
        if sure && dated.len() == 1 {
            return Choice::Found(dated.remove(0));
        }
        if !dated.is_empty() {
            return which(dated);
        }
    }
    let samples = || stories.iter().filter_map(|s| s.sample(ask)).collect();
    match (stories.as_slice(), sure && ask.year.is_none()) {
        ([one], true) => one.choose(ask),
        // похожее название одной франшизы: сразу показываем её сезоны
        ([one], false) => match one.choose(ask) {
            Choice::Ask { options, more, .. } => Choice::Ask {
                question: Question::Title,
                options,
                more,
            },
            _ => which(samples()),
        },
        _ => which(samples()),
    }
}

/// Сезон по числу без слова «сезон» («Overlord 2»). Годится только номер, который есть в самом названии: выведенный по порядку был бы догадкой.
pub fn by_number(titles: &[Title], ask: &Ask, n: i32) -> Option<Choice> {
    let asked = Ask {
        season: Some(n),
        ..*ask
    };
    let found = choose(titles, &asked, true);
    let Choice::Found(option) = &found else {
        return None;
    };
    let title = titles.iter().find(|t| t.id == option.title_id)?;
    let named = crate::services::catalog::numbering::number([title.name_orig.as_str()]);
    named[0].explicit.then_some(found)
}
