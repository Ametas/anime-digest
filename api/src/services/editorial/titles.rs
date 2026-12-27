//! Тайтлы рубрики: колонки выборки, снимок выпуска, его сверка и обложка. Карточка тайтла — в `card.rs`, пост со списком — в `listing.rs`.
use super::*;
use crate::services::{catalog::excerpt, channel_memory};
pub(super) use anime_core::text::plural;
use chrono::Datelike;

/// Колонки [`Title`] для тайтла с псевдонимом `t`.
macro_rules! editorial_title_cols {
    () => {
        "t.id,coalesce(nullif(t.name_ru,''),t.name_orig) as name,t.name_orig as orig,
         t.episodes_total as episodes,t.duration_min as duration,t.poster_url as poster,
         t.media_type='manga' as manga,t.chapters_total as chapters,t.volumes_total as volumes,
         t.score::float8 as score,extract(year from t.aired_on)::int as year,t.kind,t.description as about,
         array(select g.name_ru from catalog.title_genres tg join catalog.genres g on g.id=tg.genre_id
               where tg.title_id=t.id and not g.is_adult order by g.id limit 3) as genres"
    };
}
pub(super) use editorial_title_cols;

/// Снимок тайтла в `editorial_posts.facts`. Новые поля — с `default`: в очереди могут лежать старые снимки.
#[derive(Clone, Serialize, Deserialize, FromRow)]
pub(super) struct Title {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub orig: String,
    pub episodes: Option<i32>,
    pub duration: Option<i32>,
    pub poster: Option<String>,
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default)]
    pub year: Option<i32>,
    #[serde(default)]
    pub kind: Option<String>,
    /// Описание каталога: из него пишется `blurb`.
    #[serde(default)]
    pub about: Option<String>,
    /// Описание для карточки словами маскота.
    #[serde(default)]
    #[sqlx(skip)]
    pub blurb: Option<blurbs::Blurb>,
    #[serde(default)]
    pub genres: Vec<String>,
    /// Манга, манхва или маньхуа: вместо серий главы и тома.
    #[serde(default)]
    #[sqlx(default)]
    pub manga: bool,
    #[serde(default)]
    #[sqlx(default)]
    pub chapters: Option<i32>,
    #[serde(default)]
    #[sqlx(default)]
    pub volumes: Option<i32>,
    /// Своё у рубрики манги: вышедшие главы («60–62») или на чём остановилось аниме.
    #[serde(default)]
    #[sqlx(default)]
    pub mark: Option<String>,
    /// Тестовый пример из каталога: факты рубрики для него не проверялись.
    #[serde(default)]
    #[sqlx(default)]
    pub example: bool,
    #[serde(default)]
    #[sqlx(flatten)]
    pub event: Event,
}

/// Премьера или финал в ближайшие дни (рубрика «В фокусе недели»); у остальных рубрик пусто.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize, FromRow)]
pub(super) struct Event {
    #[sqlx(default)]
    pub day: Option<NaiveDate>,
    #[sqlx(default)]
    pub premiere: bool,
}

impl Event {
    /// «Премьера в четверг, 25 декабря».
    pub fn label(&self) -> Option<String> {
        let day = self.day?;
        Some(format!(
            "{} {}, {}",
            if self.premiere {
                "Премьера"
            } else {
                "Финал"
            },
            channel_memory::on_weekday(day),
            day_month(day)
        ))
    }
}

/// «25 декабря».
pub(super) fn day_month(day: NaiveDate) -> String {
    const MONTHS: [&str; 12] = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ];
    format!("{} {}", day.day(), MONTHS[day.month0() as usize])
}

/// Снимок выпуска в `editorial_posts.facts`. До появления тем это был просто список тайтлов — читаем оба вида.
#[derive(Serialize)]
pub(super) struct Facts {
    pub theme: Option<String>,
    pub titles: Vec<Title>,
}

impl Facts {
    pub fn read(raw: &serde_json::Value) -> Result<Self, serde_json::Error> {
        Ok(Self {
            theme: raw["theme"].as_str().map(str::to_owned),
            titles: Vec::deserialize(raw.get("titles").unwrap_or(raw))?,
        })
    }

    /// Снимок выпуска из базы; нечитаемый считается пустым, и выпуск снимается.
    pub async fn load(conn: &mut PgConnection, id: i64) -> Result<Self, sqlx::Error> {
        let raw: serde_json::Value =
            sqlx::query_scalar("select facts from hub.editorial_posts where id=$1")
                .bind(id)
                .fetch_one(conn)
                .await?;
        Ok(Self::read(&raw).unwrap_or(Self {
            theme: None,
            titles: vec![],
        }))
    }

    pub fn ids(&self) -> Vec<i64> {
        self.titles.iter().map(|t| t.id).collect()
    }

    /// Сверка снимка: `ok` — факты тайтла по-прежнему верны.
    pub fn keep(self, ok: impl Fn(&Title) -> bool) -> rubric::Check {
        let theme = self.theme;
        let (titles, lost): (Vec<_>, Vec<_>) = self.titles.into_iter().partition(ok);
        if titles.is_empty() {
            rubric::Check::Invalid
        } else if lost.is_empty() {
            rubric::Check::Valid
        } else {
            rubric::Check::Shrunk {
                facts: serde_json::json!(Facts { theme, titles }),
                lost: lost.into_iter().map(|t| (t.id, t.name)).collect(),
            }
        }
    }
}

impl Title {
    /// Полное время просмотра, минут.
    pub fn minutes(&self) -> Option<i64> {
        let total = i64::from(self.duration?) * i64::from(self.episodes.unwrap_or(1));
        (total > 0).then_some(total)
    }
}

pub(super) fn duration(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} мин"),
        (h, 0) => format!("{h} ч"),
        (h, m) => format!("{h} ч {m} мин"),
    }
}

pub(super) fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Жанры всех тайтлов без повторов, через запятую.
pub(super) fn genres(titles: &[Title]) -> String {
    let all: std::collections::BTreeSet<&str> = titles
        .iter()
        .flat_map(|t| t.genres.iter().map(String::as_str))
        .collect();
    all.into_iter().collect::<Vec<_>>().join(", ")
}

/// Снимок для очереди: описание укорачиваем сразу, чтобы не хранить его целиком.
pub(super) fn snapshot(theme: Option<&str>, mut titles: Vec<Title>) -> Option<rubric::Snapshot> {
    for t in &mut titles {
        t.about = t
            .about
            .take()
            .map(|a| excerpt::sentences(&a, blurbs::SOURCE))
            .filter(|a| !a.is_empty());
    }
    (!titles.is_empty()).then(|| {
        rubric::Snapshot::new(
            titles.iter().map(|t| t.id).collect(),
            serde_json::json!(Facts {
                theme: theme.map(str::to_owned),
                titles,
            }),
        )
    })
}

impl Title {
    /// Оценка с одним знаком; нуля у источника не бывает, это «оценок нет».
    pub fn score_text(&self) -> Option<String> {
        self.score.filter(|s| *s > 0.0).map(|s| format!("{s:.1}"))
    }
}

/// Обложка рубрики: заголовок в две строки, постеры тайтлов, подпись под ними и маскот в позе выпуска.
pub(super) async fn cover(
    bin: &str,
    job: &super::preparation::Job,
    headline: [&str; 2],
    label: &str,
    titles: &[Title],
) -> anyhow::Result<Vec<u8>> {
    let data = posters::frames(titles.iter().map(|t| t.poster.as_deref())).await;
    let args = [
        "--rubric",
        &job.author,
        headline[0],
        headline[1],
        label,
        job.pose,
    ];
    crate::services::channel_runtime::cover(bin, &args, &data).await
}

/// Сверка поста с прикреплённым тайтлом или без него: снимается, только если тайтл скрыли.
pub(super) async fn still_visible(
    conn: &mut PgConnection,
    id: i64,
) -> Result<rubric::Check, sqlx::Error> {
    let ids = Facts::load(conn, id).await?.ids();
    let visible: i64 = sqlx::query_scalar(concat!(
        "select count(*) from catalog.titles t where t.id=any($1) and ",
        visible_any!("t")
    ))
    .bind(&ids)
    .fetch_one(conn)
    .await?;
    Ok(if visible == ids.len() as i64 {
        rubric::Check::Valid
    } else {
        rubric::Check::Invalid
    })
}

/// Сверка списка: выпадают только скрытые тайтлы.
pub(super) async fn keep_visible(
    conn: &mut PgConnection,
    id: i64,
) -> Result<rubric::Check, sqlx::Error> {
    let facts = Facts::load(conn, id).await?;
    let ok: Vec<i64> = sqlx::query_scalar(concat!(
        "select t.id from catalog.titles t where t.id=any($1) and ",
        visible_any!("t")
    ))
    .bind(facts.ids())
    .fetch_all(conn)
    .await?;
    Ok(facts.keep(|t| ok.contains(&t.id)))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn title(name: &str) -> Title {
        Title {
            id: 1,
            name: name.into(),
            orig: "Steins;Gate".into(),
            episodes: Some(12),
            duration: Some(23),
            poster: None,
            score: Some(8.44),
            year: Some(2011),
            kind: Some("tv".into()),
            about: Some("Учёный шлёт письма в прошлое.".into()),
            blurb: None,
            genres: vec!["Драма".into(), "Фантастика".into()],
            example: false,
            manga: false,
            chapters: None,
            volumes: None,
            mark: None,
            event: Event::default(),
        }
    }

    #[test]
    fn the_snapshot_keeps_its_theme_when_a_title_is_lost() {
        let mut second = title("Второй");
        second.id = 2;
        let raw = snapshot(Some("think"), vec![title("Первый"), second])
            .unwrap()
            .facts;
        let rubric::Check::Shrunk { facts, lost } = Facts::read(&raw).unwrap().keep(|t| t.id == 2)
        else {
            panic!("a title must be lost");
        };
        assert_eq!(lost, [(1, "Первый".to_owned())]);
        let left = Facts::read(&facts).unwrap();
        assert_eq!(
            (left.theme.as_deref(), left.ids()),
            (Some("think"), vec![2])
        );
        // список без темы — снимок до миграции 0064
        let old = serde_json::json!([{"id":7,"name":"Т","episodes":3,"duration":24,"poster":null}]);
        assert_eq!(Facts::read(&old).unwrap().ids(), [7]);
    }

    #[test]
    fn numerals_agree_with_nouns() {
        for (n, word) in [
            (1, "серия"),
            (3, "серии"),
            (11, "серий"),
            (21, "серия"),
            (112, "серий"),
            (25, "серий"),
        ] {
            assert_eq!(plural(n, "серия", "серии", "серий"), word, "{n}");
        }
    }
}
