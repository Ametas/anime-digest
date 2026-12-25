//! Профиль вкуса: что пользователю понравилось и что нет, по ЕГО шкале оценок.
//!
//! Абсолютный порог («хорошо — от 7») не годится: у одних почти всё 8–10, у других 5–7. Поэтому оценка переводится в сигнал от −1 до +1
//! по месту в собственном распределении пользователя (процентильный ранг; равные оценки делят середину). Медиана пользователя — ноль,
//! его лучшие оценки — около +1, худшие — около −1. Сигнал одинаково читают подбор по каталогу, «Продолжения» и ИИ-чат.
//!
//! * Оценок меньше [`MIN_RATED`] — распределение ещё ничего не говорит, берётся абсолютная шкала (7 — ноль, 10 — +1, 4 — −1).
//! * Все оценки одинаковы — разброса нет, сигнал оценок равен нулю (сказать нечего, а не «всё любимое»).
//! * Без оценки сигнал задаёт статус: просмотрено — слегка положительный, брошено — отрицательный, «в планах» — сигнала нет.
//!
//! Веса жанров и тегов — сглаженное отклонение среднего сигнала признака от среднего сигнала самого пользователя: общий признак не становится любимым только
//! потому, что пользователь в целом оценивает положительно, а признак с одним тайтлом не перевешивает признак с десятью.

use std::collections::BTreeMap;

use sqlx::{FromRow, PgPool};

use anime_core::diary::Status;
use anime_core::error::ApiError;
use anime_providers::MediaType;

/// Сколько оценок нужно, чтобы доверять распределению пользователя; меньше — абсолютная шкала.
pub const MIN_RATED: usize = 10;
/// Граница «любимого» и «не понравилось» (по модулю): сигнал не меньше этого значения — любимое, не больше минус этого — не понравилось.
pub const STRONG: f64 = 0.5;
/// Граница «понравилось»: меньший положительный сигнал (например, просмотрено без оценки) ещё не «понравилось».
pub const LIKED: f64 = 0.15;
/// Сигнал просмотренного тайтла без оценки: слегка положительный (дошёл до конца).
pub const UNRATED_COMPLETED: f64 = 0.1;
/// Сигнал тайтла «смотрю» без оценки: почти нейтральный.
pub const UNRATED_WATCHING: f64 = 0.05;
/// Сигнал брошенного тайтла без оценки.
pub const UNRATED_DROPPED: f64 = -0.6;
/// Брошенный тайтл с оценкой не бывает «лучше» этого значения: оценка редко отменяет само бросание.
pub const DROPPED_CEILING: f64 = -0.3;
/// Сглаживание веса признака: сколько «нулевых» тайтлов добавляется к каждому жанру и тегу. Пять, а не два: признак с тремя-четырьмя любимыми тайтлами
/// («школа» у нескольких удачных сериалов) иначе обгоняет признак, который проходит через десяток любимых, и профиль выглядит случайным.
pub const GENRE_SMOOTHING: f64 = 5.0;
/// Сколько тайтлов дневника должно нести тег, чтобы он вошёл в профиль: один-два тайтла о вкусе не говорят (так же устроена метрика пользы тегов).
pub const TAG_MIN_COUNT: usize = 3;

/// Отношение пользователя к тайтлу.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Affinity {
    /// Любимое: верхние оценки пользователя.
    Loved,
    /// Понравилось: заметно выше его медианы.
    Liked,
    /// Ни то ни другое.
    Neutral,
    /// Относительно не понравилось: нижние оценки пользователя или брошено.
    Disliked,
}

impl Affinity {
    pub fn of(signal: f64) -> Self {
        if signal >= STRONG {
            Affinity::Loved
        } else if signal >= LIKED {
            Affinity::Liked
        } else if signal > -STRONG {
            Affinity::Neutral
        } else {
            Affinity::Disliked
        }
    }
}

/// Шкала пользователя: как переводить оценку в сигнал.
#[derive(Debug, Clone)]
pub struct RatingScale {
    /// Сколько оценок 1..10 (индекс 0 — оценка 1).
    counts: [usize; 10],
    total: usize,
}

impl RatingScale {
    pub fn from_ratings(ratings: impl IntoIterator<Item = i16>) -> Self {
        let mut counts = [0usize; 10];
        let mut total = 0;
        for r in ratings {
            if (1..=10).contains(&r) {
                counts[(r - 1) as usize] += 1;
                total += 1;
            }
        }
        RatingScale { counts, total }
    }

    /// Хватает ли оценок, чтобы шкала была относительной (иначе — абсолютная).
    pub fn is_relative(&self) -> bool {
        self.total >= MIN_RATED
    }

    pub fn rated(&self) -> usize {
        self.total
    }

    /// Сигнал оценки, −1..+1.
    pub fn signal(&self, rating: i16) -> f64 {
        let r = rating.clamp(1, 10);
        if !self.is_relative() {
            return ((f64::from(r) - 7.0) / 3.0).clamp(-1.0, 1.0);
        }
        let idx = (r - 1) as usize;
        let below: usize = self.counts[..idx].iter().sum();
        let rank = (below as f64 + 0.5 * self.counts[idx] as f64) / self.total as f64;
        (rank - 0.5) * 2.0
    }
}

/// Сигнал записи дневника; `None` — сигнала нет («в планах»: пользователь ещё ничего не решил).
pub fn entry_signal(scale: &RatingScale, status: Status, rating: Option<i16>) -> Option<f64> {
    let rated = rating.map(|r| scale.signal(r));
    match status {
        Status::Planned => None,
        Status::Completed => Some(rated.unwrap_or(UNRATED_COMPLETED)),
        Status::Watching => Some(rated.unwrap_or(UNRATED_WATCHING)),
        Status::OnHold => Some(rated.unwrap_or(0.0)),
        Status::Dropped => Some(rated.map_or(UNRATED_DROPPED, |s| s.min(DROPPED_CEILING))),
    }
}

/// Запись дневника с жанрами: вход подсчёта профиля.
#[derive(Debug, Clone)]
pub struct ProfileEntry {
    pub title_id: i64,
    pub status: Status,
    pub rating: Option<i16>,
    /// Жанры тайтла (идентификатор и название); взрослые жанры сюда не попадают.
    pub genres: Vec<(i64, String)>,
    /// Признаки по тегам каталога (`vocab::feature_key`); пусто, если тайтл не размечен.
    pub tags: Vec<String>,
    /// Порядковые признаки точных уровней (`vocab::level_feature`): нужны только сходству.
    pub levels: Vec<String>,
    /// Название для «похоже на …».
    pub name: String,
    /// Франшиза каталога: единица наблюдения для интереса и проверки; у тайтла без франшизы — `None` (он сам себе франшиза).
    pub franchise: Option<i64>,
}

/// Сигнал одной записи.
#[derive(Debug, Clone, PartialEq)]
pub struct TitleSignal {
    pub title_id: i64,
    pub signal: f64,
    pub affinity: Affinity,
    pub name: String,
    pub status: Status,
    pub rating: Option<i16>,
    pub franchise: Option<i64>,
    /// Признаки тайтла: жанры (`similar::genre_feature`) и теги каталога; по ним считается сходство тайтлов.
    pub features: Vec<String>,
}

/// Вес жанра у пользователя.
#[derive(Debug, Clone, PartialEq)]
pub struct GenreWeight {
    pub id: i64,
    pub name: String,
    /// Сглаженное среднее сигнала по жанру, примерно −1..+1.
    pub weight: f64,
    /// Сколько тайтлов с сигналом в жанре.
    pub count: usize,
}

/// Вес признака-тега у пользователя (флаг или корзина уровня): так же, как у жанра.
#[derive(Debug, Clone, PartialEq)]
pub struct TagWeight {
    /// Ключ признака: `isekai` или `fanservice:high`.
    pub key: String,
    /// Сглаженное среднее сигнала по тайтлам с этим признаком, примерно −1..+1.
    pub weight: f64,
    pub count: usize,
}

/// Профиль вкуса пользователя.
#[derive(Debug, Clone)]
pub struct TasteProfile {
    pub scale: RatingScale,
    /// Сигналы по записям, у которых он есть (без «в планах»).
    pub titles: Vec<TitleSignal>,
    /// Жанры от самых любимых к самым нелюбимым.
    pub genres: Vec<GenreWeight>,
    /// Теги каталога от самых любимых к самым нелюбимым; только признаки, встретившиеся не меньше `TAG_MIN_COUNT` раз.
    pub tags: Vec<TagWeight>,
}

impl TasteProfile {
    /// Любимые жанры: положительный вес, не больше `n`.
    pub fn loved_genres(&self, n: usize) -> Vec<&GenreWeight> {
        self.genres
            .iter()
            .filter(|g| g.weight > 0.0)
            .take(n)
            .collect()
    }

    /// Нелюбимые жанры (худшие первыми): отрицательный вес, не больше `n`.
    pub fn disliked_genres(&self, n: usize) -> Vec<&GenreWeight> {
        self.genres
            .iter()
            .rev()
            .filter(|g| g.weight < 0.0)
            .take(n)
            .collect()
    }

    /// Любимые теги: положительный вес, не больше `n`.
    pub fn loved_tags(&self, n: usize) -> Vec<&TagWeight> {
        self.tags
            .iter()
            .filter(|t| t.weight > 0.0)
            .take(n)
            .collect()
    }

    /// Тайтлы с заданным отношением (например, любимые — основа для «похожего»).
    pub fn titles_with(&self, affinity: Affinity) -> impl Iterator<Item = &TitleSignal> {
        self.titles.iter().filter(move |t| t.affinity == affinity)
    }
}

/// Строит профиль по записям (чистая функция, без БД).
pub fn build(entries: &[ProfileEntry]) -> TasteProfile {
    let scale = RatingScale::from_ratings(entries.iter().filter_map(|e| e.rating));
    let mut titles = Vec::new();
    // жанр → (сумма сигналов, число тайтлов, название)
    let mut by_genre: BTreeMap<i64, (f64, usize, String)> = BTreeMap::new();
    // признак-тег → (сумма сигналов, число тайтлов)
    let mut by_tag: BTreeMap<&str, (f64, usize)> = BTreeMap::new();
    for e in entries {
        let Some(signal) = entry_signal(&scale, e.status, e.rating) else {
            continue;
        };
        titles.push(TitleSignal {
            title_id: e.title_id,
            signal,
            affinity: Affinity::of(signal),
            name: e.name.clone(),
            status: e.status,
            rating: e.rating,
            franchise: e.franchise,
            features: e
                .genres
                .iter()
                .map(|(id, name)| super::similar::genre_feature(*id, name))
                .chain(e.tags.iter().cloned())
                .chain(e.levels.iter().cloned())
                .collect(),
        });
        for (gid, name) in &e.genres {
            let slot = by_genre.entry(*gid).or_insert((0.0, 0, name.clone()));
            slot.0 += signal;
            slot.1 += 1;
        }
        for key in &e.tags {
            let slot = by_tag.entry(key.as_str()).or_insert((0.0, 0));
            slot.0 += signal;
            slot.1 += 1;
        }
    }
    // вес — насколько тайтлы признака выше или ниже ВАШЕГО среднего: общий признак («взрослые герои» есть почти у всего) не считается любимым только потому,
    // что вы в целом оцениваете положительно
    let mean = if titles.is_empty() {
        0.0
    } else {
        titles.iter().map(|t| t.signal).sum::<f64>() / titles.len() as f64
    };
    let weight_of =
        |sum: f64, count: usize| (sum - count as f64 * mean) / (count as f64 + GENRE_SMOOTHING);
    let mut tags: Vec<TagWeight> = by_tag
        .into_iter()
        .filter(|(_, (_, count))| *count >= TAG_MIN_COUNT)
        .map(|(key, (sum, count))| TagWeight {
            key: key.to_string(),
            weight: weight_of(sum, count),
            count,
        })
        .collect();
    tags.sort_by(|a, b| {
        b.weight
            .total_cmp(&a.weight)
            .then(b.count.cmp(&a.count))
            .then(a.key.cmp(&b.key))
    });
    let mut genres: Vec<GenreWeight> = by_genre
        .into_iter()
        .map(|(id, (sum, count, name))| GenreWeight {
            id,
            name,
            weight: weight_of(sum, count),
            count,
        })
        .collect();
    genres.sort_by(|a, b| {
        b.weight
            .total_cmp(&a.weight)
            .then(b.count.cmp(&a.count))
            .then(a.name.cmp(&b.name))
    });
    TasteProfile {
        scale,
        titles,
        genres,
        tags,
    }
}

#[derive(FromRow)]
struct Row {
    title_id: i64,
    name: String,
    franchise: Option<i64>,
    status: Status,
    rating: Option<i16>,
    genre_ids: Vec<i64>,
    genre_names: Vec<String>,
}

/// Профиль пользователя по его дневнику. Берутся только видимые тайтлы (единый предикат `visible!`) и невзрослые жанры.
pub async fn load(db: &PgPool, user_id: i64) -> Result<TasteProfile, ApiError> {
    load_in(db, user_id, anime_core::vocab::VOCAB_VERSION).await
}

/// Профиль с тегами словаря заданной версии.
pub async fn load_in(
    db: &PgPool,
    user_id: i64,
    vocab_version: &str,
) -> Result<TasteProfile, ApiError> {
    load_of(db, user_id, &[MediaType::Anime], vocab_version).await
}

/// Профиль по записям перечисленных разделов.
pub async fn load_of(
    db: &PgPool,
    user_id: i64,
    media: &[MediaType],
    vocab_version: &str,
) -> Result<TasteProfile, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select e.title_id, coalesce(t.name_ru, t.name_orig) as name, ", story_of!("t"), " as franchise, e.status, e.rating,
                coalesce(array_agg(g.id order by g.id) filter (where g.id is not null), '{}') as genre_ids,
                coalesce(array_agg(g.name_ru order by g.id) filter (where g.id is not null), '{}') as genre_names
         from diary.entries e
         join catalog.titles t on t.id = e.title_id
         left join catalog.title_genres tg on tg.title_id = t.id
         left join catalog.genres g on g.id = tg.genre_id and not g.is_adult
         where e.user_id = $1 and t.media_type = any($2) and ",
        visible_any!("t"),
        "
         group by t.id, e.title_id, e.status, e.rating"
    ))
    .bind(user_id)
    .bind(media.iter().map(|m| m.as_str()).collect::<Vec<_>>())
    .fetch_all(db)
    .await?;
    let ids: Vec<i64> = rows.iter().map(|r| r.title_id).collect();
    let mut tags = super::tag_features::of_titles_in(db, &ids, vocab_version).await?;
    let entries: Vec<ProfileEntry> = rows
        .into_iter()
        .map(|r| ProfileEntry {
            title_id: r.title_id,
            status: r.status,
            rating: r.rating,
            genres: r.genre_ids.into_iter().zip(r.genre_names).collect(),
            tags: tags
                .get_mut(&r.title_id)
                .map(|t| std::mem::take(&mut t.tags))
                .unwrap_or_default(),
            levels: tags
                .get_mut(&r.title_id)
                .map(|t| std::mem::take(&mut t.levels))
                .unwrap_or_default(),
            name: r.name,
            franchise: r.franchise,
        })
        .collect();
    Ok(build(&entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Распределение владельца (скриншот 10.12.2026): 5×5, 6×10, 7×14, 8×17, 9×5, 10×4 — всего 55 оценок.
    fn owner_scale() -> RatingScale {
        let mut v = Vec::new();
        for (r, n) in [(5, 5), (6, 10), (7, 14), (8, 17), (9, 5), (10, 4)] {
            v.extend(std::iter::repeat_n(r, n));
        }
        RatingScale::from_ratings(v)
    }

    fn affinity(scale: &RatingScale, rating: i16) -> Affinity {
        Affinity::of(scale.signal(rating))
    }

    #[test]
    fn the_scale_is_relative_to_the_users_own_ratings() {
        let s = owner_scale();
        assert!(s.is_relative());
        assert_eq!(s.rated(), 55);
        // у владельца «понравилось» — это 8, «любимое» — 9 и 10, «не понравилось» — 5 и 6, семёрка — ничего особенного
        assert_eq!(affinity(&s, 10), Affinity::Loved);
        assert_eq!(affinity(&s, 9), Affinity::Loved);
        assert_eq!(affinity(&s, 8), Affinity::Liked);
        assert_eq!(affinity(&s, 7), Affinity::Neutral);
        assert_eq!(affinity(&s, 6), Affinity::Disliked);
        assert_eq!(affinity(&s, 5), Affinity::Disliked);
    }

    #[test]
    fn the_same_rating_means_different_things_on_different_scales() {
        // строгий пользователь: оценки 3–7, для него семёрка — вершина
        let strict = RatingScale::from_ratings([3, 3, 4, 4, 5, 5, 5, 6, 6, 7, 7, 7]);
        assert_eq!(affinity(&strict, 7), Affinity::Loved);
        assert_eq!(affinity(&owner_scale(), 7), Affinity::Neutral);
        // и наоборот: щедрый ставит 9–10, и девятка — нижний край
        let generous = RatingScale::from_ratings([8, 8, 9, 9, 9, 9, 10, 10, 10, 10, 10, 10]);
        assert_eq!(affinity(&generous, 8), Affinity::Disliked);
    }

    #[test]
    fn few_ratings_use_the_absolute_scale() {
        let s = RatingScale::from_ratings([9, 4, 7]);
        assert!(!s.is_relative());
        assert_eq!(affinity(&s, 9), Affinity::Loved);
        assert_eq!(affinity(&s, 8), Affinity::Liked);
        assert_eq!(affinity(&s, 7), Affinity::Neutral);
        assert_eq!(affinity(&s, 5), Affinity::Disliked);
        assert_eq!(s.signal(7), 0.0);
        assert_eq!(s.signal(10), 1.0);
        assert_eq!(s.signal(1), -1.0);
    }

    #[test]
    fn identical_ratings_carry_no_signal() {
        let s = RatingScale::from_ratings(std::iter::repeat_n(8, 20));
        assert_eq!(s.signal(8), 0.0);
    }

    #[test]
    fn without_a_rating_the_status_decides() {
        let s = owner_scale();
        assert_eq!(entry_signal(&s, Status::Planned, None), None);
        assert_eq!(
            entry_signal(&s, Status::Completed, None),
            Some(UNRATED_COMPLETED)
        );
        assert_eq!(
            entry_signal(&s, Status::Watching, None),
            Some(UNRATED_WATCHING)
        );
        assert_eq!(entry_signal(&s, Status::OnHold, None), Some(0.0));
        let dropped = entry_signal(&s, Status::Dropped, None).unwrap();
        assert_eq!(Affinity::of(dropped), Affinity::Disliked);
        assert_eq!(
            Affinity::of(entry_signal(&s, Status::Completed, None).unwrap()),
            Affinity::Neutral,
            "просмотрено без оценки — слегка положительно, но не «понравилось»"
        );
    }

    #[test]
    fn a_dropped_title_is_never_better_than_the_dropped_ceiling() {
        let s = owner_scale();
        let loved_but_dropped = entry_signal(&s, Status::Dropped, Some(10)).unwrap();
        assert_eq!(loved_but_dropped, DROPPED_CEILING);
        let disliked_and_dropped = entry_signal(&s, Status::Dropped, Some(5)).unwrap();
        assert!(disliked_and_dropped < DROPPED_CEILING);
        // у просмотренного оценка работает как есть
        assert!(entry_signal(&s, Status::Completed, Some(10)).unwrap() > 0.9);
    }

    fn entry(id: i64, status: Status, rating: Option<i16>, genres: &[(i64, &str)]) -> ProfileEntry {
        ProfileEntry {
            title_id: id,
            status,
            rating,
            genres: genres.iter().map(|(g, n)| (*g, (*n).to_string())).collect(),
            tags: Vec::new(),
            levels: Vec::new(),
            name: format!("t{id}"),
            franchise: None,
        }
    }

    fn with_tags(mut e: ProfileEntry, tags: &[&str]) -> ProfileEntry {
        e.tags = tags.iter().map(|t| (*t).to_string()).collect();
        e
    }

    #[test]
    fn tag_weights_follow_the_signals_and_a_tag_needs_enough_titles_to_count() {
        let mut entries = Vec::new();
        // десять оценок: «исекай» у любимых, «школа» у нелюбимых, «гарем» только у одного любимого тайтла
        for i in 0..5 {
            entries.push(with_tags(
                entry(i, Status::Completed, Some(10), &[]),
                &["isekai", "fanservice:high"],
            ));
            entries.push(with_tags(
                entry(100 + i, Status::Completed, Some(4), &[]),
                &["school", "fanservice:high"],
            ));
        }
        entries.push(with_tags(
            entry(200, Status::Completed, Some(10), &[]),
            &["harem"],
        ));
        entries.push(with_tags(
            entry(300, Status::Planned, None, &[]),
            &["school"],
        ));
        let p = build(&entries);
        let weight = |k: &str| p.tags.iter().find(|t| t.key == k).map(|t| t.weight);
        assert!(
            weight("isekai").unwrap() > 0.2 && weight("school").unwrap() < -0.2,
            "{:?}",
            p.tags
        );
        // фансервис у любимых и нелюбимых поровну: вес около нуля, он ничего о вкусе не говорит
        assert!(
            weight("fanservice:high").unwrap().abs() < 0.15,
            "{:?}",
            p.tags
        );
        assert_eq!(weight("harem"), None, "один тайтл — мало");
        assert_eq!(
            p.tags.iter().find(|t| t.key == "school").unwrap().count,
            5,
            "«в планах» не считается"
        );
        assert_eq!(p.tags[0].key, "isekai", "любимые первыми");
        assert_eq!(
            p.loved_tags(5)
                .iter()
                .map(|t| t.key.as_str())
                .collect::<Vec<_>>(),
            ["isekai"]
        );
    }

    #[test]
    fn a_feature_every_title_has_weighs_nothing_even_when_the_user_is_generous() {
        // шесть просмотренных без оценки (сигнал у всех +0,1): общий тег и жанр есть у каждого, о вкусе они не говорят
        let entries: Vec<ProfileEntry> = (0..6)
            .map(|i| {
                with_tags(
                    entry(i, Status::Completed, None, &[(1, "Драма")]),
                    &["adult_cast"],
                )
            })
            .collect();
        let p = build(&entries);
        assert!(
            p.tags[0].weight.abs() < 1e-9 && p.genres[0].weight.abs() < 1e-9,
            "{:?} {:?}",
            p.tags,
            p.genres
        );
    }

    #[test]
    fn genre_weights_follow_the_signals_and_are_smoothed() {
        let action = (1, "Экшен");
        let ecchi = (2, "Этти");
        let drama = (3, "Драма");
        let mut entries = Vec::new();
        // десять оценок, чтобы шкала была относительной: экшен — любимые, драма — нелюбимые
        for i in 0..5 {
            entries.push(entry(i, Status::Completed, Some(10), &[action]));
            entries.push(entry(100 + i, Status::Completed, Some(4), &[drama]));
        }
        // этти: один любимый тайтл — вес меньше, чем у экшена с пятью (сглаживание)
        entries.push(entry(200, Status::Completed, Some(10), &[ecchi]));
        // «в планах» вес не меняет
        entries.push(entry(300, Status::Planned, None, &[drama]));
        let p = build(&entries);
        let names: Vec<&str> = p.genres.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Экшен", "Этти", "Драма"]);
        assert!(p.genres[0].weight > p.genres[1].weight);
        assert!(p.genres[2].weight < 0.0);
        assert_eq!(p.genres[2].count, 5, "«в планах» не считается");
        assert_eq!(
            p.loved_genres(5)
                .iter()
                .map(|g| g.name.as_str())
                .collect::<Vec<_>>(),
            ["Экшен", "Этти"]
        );
        assert_eq!(p.disliked_genres(5)[0].name, "Драма");
        assert!(p.titles.iter().all(|t| t.title_id != 300));
    }

    #[test]
    fn titles_are_grouped_by_affinity() {
        let entries: Vec<ProfileEntry> = (0..12)
            .map(|i| entry(i, Status::Completed, Some(1 + (i % 10) as i16), &[]))
            .collect();
        let p = build(&entries);
        let loved: Vec<i64> = p.titles_with(Affinity::Loved).map(|t| t.title_id).collect();
        let rating = |id: &i64| entries[*id as usize].rating.unwrap();
        assert!(loved.iter().any(|id| rating(id) == 10));
        assert!(loved.iter().all(|id| rating(id) >= 8), "{loved:?}");
        let disliked: Vec<i64> = p
            .titles_with(Affinity::Disliked)
            .map(|t| t.title_id)
            .collect();
        assert!(disliked.iter().all(|id| rating(id) <= 3), "{disliked:?}");
    }
}
