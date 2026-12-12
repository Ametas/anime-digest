//! Порядок по сходству с тем, что пользователь уже оценил: тайтл-кандидат похож на любимые тайтлы дневника — значит, понравится, на нелюбимые — нет.
//! Сходство — косинус признаков (жанры и теги каталога), где вес признака — его редкость в каталоге: общий признак («взрослые герои» у каждого второго) почти
//! ничего не значит, а редкий («игровой мир», «турниры») сильно сближает. Предсказание — взвешенное сходством среднее сигналов ближайших тайтлов дневника
//! со сжатием: слабые соседи дают слабый вывод. Так «мечи и RPG» из топа находят свои аналоги, а не усреднённый «вкус вообще».

use std::collections::HashMap;

use sqlx::PgPool;

use super::taste::{LIKED, TitleSignal};
use crate::{
    error::ApiError,
    services::tags::{
        metrics::pearson,
        vocab::{VOCAB_VERSION, feature_key},
    },
};

/// Сколько ближайших тайтлов дневника участвует в предсказании.
const NEIGHBORS: usize = 10;
/// Сходство ниже этого соседом не считается.
const MIN_SIMILARITY: f64 = 0.08;
/// Сжатие: сколько «нулевого сходства» добавляется к сумме сходств соседей, чтобы слабые соседи не давали уверенный вывод.
const SHRINK: f64 = 0.5;
/// Сколько похожих любимых тайтлов называем в объяснении.
const NAMED: usize = 2;
/// Сходство, с которого тайтл дневника называется «похожим».
const NAMED_MIN_SIMILARITY: f64 = 0.15;
/// Меньше тайтлов дневника — проверка точности ничего не значит.
const MIN_FIT_TITLES: usize = 10;

/// Признаки тайтла: жанры (`g<id>`) и теги каталога (`vocab::feature_key`).
pub fn genre_feature(id: i64) -> String {
    format!("g{id}")
}

/// Редкость признаков каталога и их кодирование в числа.
pub struct Space {
    idf: HashMap<String, f64>,
    unseen: f64,
    index: HashMap<String, usize>,
    weight: Vec<f64>,
}

/// Тайтл в пространстве признаков: отсортированные уникальные номера признаков и длина вектора.
pub struct Item {
    ids: Vec<usize>,
    norm: f64,
}

/// Тайтл дневника с его сигналом.
pub struct Known {
    item: Item,
    signal: f64,
    name: String,
}

impl Space {
    pub fn new(idf: HashMap<String, f64>, unseen: f64) -> Self {
        Space {
            idf,
            unseen,
            index: HashMap::new(),
            weight: Vec::new(),
        }
    }

    fn id_of(&mut self, feature: String) -> usize {
        if let Some(i) = self.index.get(&feature) {
            return *i;
        }
        let w = self.idf.get(&feature).copied().unwrap_or(self.unseen);
        self.weight.push(w);
        self.index.insert(feature, self.weight.len() - 1);
        self.weight.len() - 1
    }

    pub fn encode(&mut self, features: impl IntoIterator<Item = String>) -> Item {
        let mut ids: Vec<usize> = features.into_iter().map(|f| self.id_of(f)).collect();
        ids.sort_unstable();
        ids.dedup();
        let norm = ids
            .iter()
            .map(|i| self.weight[*i].powi(2))
            .sum::<f64>()
            .sqrt();
        Item { ids, norm }
    }

    pub fn known(&mut self, t: &TitleSignal) -> Known {
        Known {
            item: self.encode(t.features.iter().cloned()),
            signal: t.signal,
            name: t.name.clone(),
        }
    }

    /// Косинус признаков с весами редкости; у пустого тайтла сходства нет.
    fn similarity(&self, a: &Item, b: &Item) -> f64 {
        if a.norm == 0.0 || b.norm == 0.0 {
            return 0.0;
        }
        let (mut i, mut j, mut dot) = (0, 0, 0.0);
        while i < a.ids.len() && j < b.ids.len() {
            match a.ids[i].cmp(&b.ids[j]) {
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => {
                    dot += self.weight[a.ids[i]].powi(2);
                    i += 1;
                    j += 1;
                }
            }
        }
        dot / (a.norm * b.norm)
    }

    /// Предсказание сигнала для тайтла `item` по ближайшим тайтлам дневника (кроме `skip`) и названия похожих любимых.
    pub fn predict(&self, known: &[Known], item: &Item, skip: Option<usize>) -> (f64, Vec<String>) {
        let mut near: Vec<(f64, usize)> = known
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != skip)
            .map(|(i, k)| (self.similarity(item, &k.item), i))
            .filter(|(s, _)| *s >= MIN_SIMILARITY)
            .collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        near.truncate(NEIGHBORS);
        let total: f64 = near.iter().map(|(s, _)| s).sum();
        let predicted =
            near.iter().map(|(s, i)| s * known[*i].signal).sum::<f64>() / (total + SHRINK);
        let named = near
            .iter()
            .filter(|(s, i)| *s >= NAMED_MIN_SIMILARITY && known[*i].signal >= LIKED)
            .take(NAMED)
            .map(|(_, i)| known[*i].name.clone())
            .collect();
        (predicted, named)
    }

    /// Проверка точности на дневнике: каждый тайтл предсказывается по остальным, возвращается корреляция с настоящим сигналом.
    pub fn leave_one_out(&self, known: &[Known]) -> Option<f64> {
        if known.len() < MIN_FIT_TITLES {
            return None;
        }
        let predicted: Vec<f64> = (0..known.len())
            .map(|i| self.predict(known, &known[i].item, Some(i)).0)
            .collect();
        let actual: Vec<f64> = known.iter().map(|k| k.signal).collect();
        pearson(&predicted, &actual)
    }
}

/// Сколько видимых тайтлов каталога несёт каждый признак и сколько видимых тайтлов всего.
pub async fn load_df(db: &PgPool) -> Result<(HashMap<String, i64>, i64), ApiError> {
    let total: i64 = sqlx::query_scalar(concat!(
        "select count(*) from catalog.titles t where ",
        visible!("t")
    ))
    .fetch_one(db)
    .await?;
    let genres: Vec<(i64, i64)> = sqlx::query_as(concat!(
        "select tg.genre_id, count(*) from catalog.title_genres tg join catalog.genres g on g.id = tg.genre_id and not g.is_adult
         join catalog.titles t on t.id = tg.title_id where ",
        visible!("t"),
        " group by tg.genre_id"
    ))
    .fetch_all(db)
    .await?;
    let tags: Vec<(String, Option<i16>, i64)> = sqlx::query_as(concat!(
        "select c.tag, c.level, count(*) from catalog.current_title_tags c join catalog.titles t on t.id = c.title_id
         where c.vocab_version = $1 and ",
        visible!("t"),
        " group by c.tag, c.level"
    ))
    .bind(VOCAB_VERSION)
    .fetch_all(db)
    .await?;
    let mut df: HashMap<String, i64> = HashMap::new();
    for (id, n) in genres {
        *df.entry(genre_feature(id)).or_default() += n;
    }
    for (tag, level, n) in tags {
        *df.entry(feature_key(&tag, level)).or_default() += n;
    }
    Ok((df, total))
}

/// Редкость признаков каталога: `ln((N + 1) / (df + 1))`. Возвращает веса и вес неизвестного признака.
pub async fn load_idf(db: &PgPool) -> Result<(HashMap<String, f64>, f64), ApiError> {
    let (df, total) = load_df(db).await?;
    let idf = |n: i64| ((total as f64 + 1.0) / (n as f64 + 1.0)).ln();
    Ok((df.into_iter().map(|(k, n)| (k, idf(n))).collect(), idf(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::recommend::taste::Affinity;

    fn space() -> Space {
        // «adult_cast» у половины каталога, «game_world» и «tournament_battles» редкие, «romance_main» средний
        Space::new(
            HashMap::from([
                ("adult_cast".to_string(), 0.7),
                ("game_world".to_string(), 4.0),
                ("tournament_battles".to_string(), 3.5),
                ("romance_main".to_string(), 2.0),
            ]),
            6.0,
        )
    }

    fn sig(id: i64, name: &str, signal: f64, features: &[&str]) -> TitleSignal {
        TitleSignal {
            title_id: id,
            signal,
            affinity: Affinity::of(signal),
            name: name.into(),
            status: crate::services::diary::Status::Completed,
            rating: None,
            features: features.iter().map(|f| (*f).to_string()).collect(),
        }
    }

    fn diary(s: &mut Space) -> Vec<Known> {
        [
            sig(
                1,
                "Sword Online",
                1.0,
                &["game_world", "tournament_battles", "adult_cast"],
            ),
            sig(
                2,
                "Swords Arena",
                0.9,
                &["tournament_battles", "adult_cast"],
            ),
            sig(3, "Love Story", -0.8, &["romance_main", "adult_cast"]),
            sig(4, "Another Romance", -0.6, &["romance_main", "adult_cast"]),
        ]
        .iter()
        .map(|t| s.known(t))
        .collect()
    }

    #[test]
    fn a_title_like_the_loved_ones_scores_high_and_one_like_the_disliked_scores_low() {
        let mut s = space();
        let known = diary(&mut s);
        let rpg = s.encode(["game_world".to_string(), "adult_cast".to_string()]);
        let romance = s.encode(["romance_main".to_string(), "adult_cast".to_string()]);
        let (rpg_taste, named) = s.predict(&known, &rpg, None);
        let (romance_taste, none) = s.predict(&known, &romance, None);
        assert!(
            rpg_taste > 0.3 && romance_taste < -0.2,
            "{rpg_taste} {romance_taste}"
        );
        assert_eq!(
            named[0], "Sword Online",
            "самый похожий любимый назван первым"
        );
        assert!(none.is_empty(), "на нелюбимое «похоже на» не пишем");
    }

    #[test]
    fn a_common_feature_alone_says_almost_nothing() {
        let mut s = space();
        let known = diary(&mut s);
        let only_common = s.encode(["adult_cast".to_string()]);
        let (taste, _) = s.predict(&known, &only_common, None);
        assert!(taste.abs() < 0.25, "{taste}");
    }

    #[test]
    fn no_similar_titles_means_no_opinion_and_the_fit_needs_enough_titles() {
        let mut s = space();
        let known = diary(&mut s);
        let alien = s.encode(["something_else".to_string()]);
        assert_eq!(s.predict(&known, &alien, None).0, 0.0);
        assert_eq!(s.leave_one_out(&known), None, "четыре тайтла — мало");
    }
}
