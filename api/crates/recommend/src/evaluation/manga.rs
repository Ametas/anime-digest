//! Проверка подбора манги на открытых списках читателей (`docs/manga/recommendations.md`): тот же код порядка, что в выдаче, без базы. Данные в репозиторий не
//! кладём, папку задаёт `MANGA_EVAL_DIR`: `mangas.json`, `animes.json` (каталог Shikimori), `lists.json` (списки без имён и номеров людей), `similar.json`.
//! Проба тегов: рядом лежит `tags.json` (`{"vocab": "v2", "tags": {номер: ["school", "comedy:2"]}}`), тогда кандидаты и история — только манга из него, а
//! известность по-прежнему считается по всему каталогу. Пустые списки тегов дают точку сравнения на той же выборке.
//! Запуск: `cargo test --release -p anime-recommend manga_order -- --ignored --nocapture`.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use super::place;
use crate::{
    co_watch::{self, CoWatch, key_of},
    order::{Candidate, Weights, features_of, rank_with},
    similar::{Item, Model, Params, Space},
    taste::{self, ProfileEntry, TitleSignal},
};
use anime_core::{
    diary::Status,
    vocab::{self, feature_key, level_feature},
};
use anime_providers::{GenreEntry, MediaType, adult::hidden_by_genres};

#[derive(Deserialize)]
struct Title {
    id: i64,
    name: String,
    score: Option<f64>,
    members: i32,
    /// Номер у источника (у аниме и манги разные), русское и английское имя.
    genres: Vec<(i64, String, String)>,
    franchise: Option<String>,
    rating: Option<String>,
}

#[derive(Deserialize)]
struct Lists {
    manga: Vec<(i64, String, i16)>,
    anime: Vec<(i64, String, i16)>,
}

/// Номера аниме сдвинуты: в одном наборе с мангой они не должны совпасть.
const ANIME: i64 = 10_000_000;
/// Убранных историй на человека: у читавшего сотни тайтлов они не должны перевесить остальных.
const HELD: usize = 25;
/// Веса популярности и «похожих» в вариантах порядка.
const POPS: [f64; 5] = [0.0, 0.30, 0.45, 0.60, 1.00];
const CO: [(f64, f64); 7] = [
    (0.3, 0.6),
    (0.3, 1.0),
    (0.6, 0.6),
    (0.6, 1.0),
    (0.6, 1.5),
    (1.0, 1.0),
    (1.0, 1.5),
];
/// Разметка пробы: словарь и теги манги (уровень — через двоеточие).
#[derive(Deserialize)]
struct Tags {
    vocab: String,
    tags: HashMap<i64, Vec<String>>,
}

impl Tags {
    fn read() -> Option<Self> {
        let dir = std::env::var("MANGA_EVAL_DIR").expect("MANGA_EVAL_DIR");
        std::path::Path::new(&format!("{dir}/tags.json"))
            .exists()
            .then(|| read("tags.json"))
    }

    fn of(&self, id: i64) -> Vec<(String, Option<i16>)> {
        self.tags[&id]
            .iter()
            .map(|t| match t.split_once(':') {
                Some((k, l)) => (k.to_string(), l.parse().ok()),
                None => (t.clone(), None),
            })
            .collect()
    }
}

struct Data {
    tags: Option<Tags>,
    /// Видимая манга по одной на историю и та же манга поимённо.
    pool: Vec<Candidate>,
    by_id: HashMap<i64, Title>,
    franchises: HashMap<String, i64>,
    genres: HashMap<String, i64>,
    space: Space,
    co: CoWatch,
    lists: Vec<Lists>,
}

fn read<T: for<'a> Deserialize<'a>>(name: &str) -> T {
    let dir = std::env::var("MANGA_EVAL_DIR").expect("MANGA_EVAL_DIR");
    serde_json::from_str(&std::fs::read_to_string(format!("{dir}/{name}")).expect(name))
        .expect(name)
}

fn visible(t: &Title, media: MediaType) -> bool {
    let genres: Vec<GenreEntry> = t
        .genres
        .iter()
        .map(|(id, ru, en)| GenreEntry {
            key: id.to_string(),
            name_ru: Some(ru.clone()),
            name_en: Some(en.clone()),
        })
        .collect();
    !hidden_by_genres(media, &genres, t.rating.as_deref())
}

impl Data {
    fn load() -> Self {
        let mut titles: Vec<Title> = read("mangas.json");
        titles.retain(|t| visible(t, MediaType::Manga));
        let count = titles.len();
        let mut animes: Vec<Title> = read("animes.json");
        animes.retain(|t| visible(t, MediaType::Anime));
        for a in &mut animes {
            a.id += ANIME;
        }
        titles.extend(animes);
        let mut d = Data {
            tags: Tags::read(),
            pool: vec![],
            by_id: HashMap::new(),
            franchises: HashMap::new(),
            genres: HashMap::new(),
            space: Space::from_df(HashMap::new(), 0),
            co: CoWatch::default(),
            lists: read("lists.json"),
        };
        let mut df: HashMap<String, i64> = HashMap::new();
        let mut members: Vec<i32> = titles[..count].iter().map(|t| t.members).collect();
        members.sort_unstable();
        for (i, t) in titles.into_iter().enumerate() {
            if d.tags.as_ref().is_some_and(|x| !x.tags.contains_key(&t.id)) {
                continue;
            }
            let next = d.franchises.len() as i64 + 1;
            let franchise = t
                .franchise
                .clone()
                .map(|f| *d.franchises.entry(f).or_insert(next));
            let mut ids = Vec::new();
            for (_, _, en) in &t.genres {
                let next = d.genres.len() as i64 + 1;
                ids.push(*d.genres.entry(en.clone()).or_insert(next));
            }
            let names: Vec<String> = t.genres.iter().map(|g| g.1.clone()).collect();
            if i < count {
                let (tag_keys, tag_levels) = d
                    .tags
                    .as_ref()
                    .map(|x| x.of(t.id))
                    .unwrap_or_default()
                    .into_iter()
                    .unzip();
                let c = Candidate {
                    id: t.id,
                    score: t.score,
                    members: t.members,
                    genre_ids: ids,
                    genre_names: names,
                    tag_keys,
                    tag_levels,
                    franchise,
                    popularity: members.partition_point(|m| *m < t.members) as f64 / count as f64,
                };
                for f in features_of(&c) {
                    *df.entry(f).or_default() += 1;
                }
                d.pool.push(c);
            }
            d.by_id.insert(t.id, t);
        }
        d.space = Space::from_df(df, d.pool.len() as i64);
        if let Some(v) = d.tags.as_ref().and_then(|t| vocab::known(&t.vocab)) {
            d.space = d.space.with_vocab(v);
        }
        // «похожие» указывают и на то, чего в пуле нет: такие места отбрасываем, номер места прежний
        let keys: HashMap<i64, i64> = d
            .pool
            .iter()
            .map(|c| (c.id, key_of(c.franchise, c.id)))
            .collect();
        let similar: HashMap<String, Vec<i64>> = read("similar.json");
        d.co = CoWatch::from_lists(
            similar
                .into_iter()
                .map(|(id, list)| {
                    let list = list.iter().enumerate();
                    let list = list.filter_map(|(r, s)| Some((*keys.get(s)?, r as i16)));
                    (id.parse().unwrap(), list.collect())
                })
                .collect(),
        );
        // одна запись на историю: самая известная
        d.pool.sort_by_key(|c| std::cmp::Reverse(c.members));
        let mut seen = HashSet::new();
        d.pool.retain(|c| seen.insert(key_of(c.franchise, c.id)));
        d
    }

    fn history(&self, rates: &[(i64, String, i16)], shift: i64) -> Vec<TitleSignal> {
        let entries: Vec<ProfileEntry> = rates
            .iter()
            .filter_map(|(id, status, score)| {
                let t = self.by_id.get(&(id + shift))?;
                let marks = self.tags.as_ref().map(|x| x.of(t.id)).unwrap_or_default();
                Some(ProfileEntry {
                    title_id: t.id,
                    status: match status.as_str() {
                        "completed" => Status::Completed,
                        "watching" | "rewatching" => Status::Watching,
                        "on_hold" => Status::OnHold,
                        "dropped" => Status::Dropped,
                        _ => return None,
                    },
                    rating: (*score > 0).then_some(*score),
                    genres: t
                        .genres
                        .iter()
                        .map(|(_, ru, en)| (self.genres[en], ru.clone()))
                        .collect(),
                    tags: marks.iter().map(|(t, l)| feature_key(t, *l)).collect(),
                    levels: marks
                        .iter()
                        .filter_map(|(t, l)| Some(level_feature(t, (*l)?)))
                        .collect(),
                    name: t.name.clone(),
                    franchise: t.franchise.as_ref().map(|f| self.franchises[f]),
                })
            })
            .collect();
        taste::build(&entries).titles
    }
}

/// Имена вариантов в порядке [`scores`].
fn names() -> Vec<String> {
    let mut out = vec!["по популярности".to_string(), "только похожие".into()];
    out.extend(POPS.map(|p| format!("вкус, популярность {p}")));
    out.extend(CO.map(|(p, w)| format!("вкус, популярность {p}, похожие {w}")));
    out
}

/// Очки кандидатов `set` по каждому варианту.
fn scores(
    d: &Data,
    space: &mut Space,
    items: &[Item],
    set: &[usize],
    rest: &[TitleSignal],
) -> Vec<Vec<f64>> {
    let model = Model::build_with(space, rest, Params::default());
    let keys: Vec<i64> = set
        .iter()
        .map(|&i| key_of(d.pool[i].franchise, d.pool[i].id))
        .collect();
    let norm = co_watch::normalized(&d.co.signals(rest), &keys);
    let mut out = vec![Vec::with_capacity(set.len()); 2 + POPS.len() + CO.len()];
    for (&i, v) in set.iter().zip(&norm) {
        let c = &d.pool[i];
        let a = model.assess(&items[i], None);
        let mut row = vec![c.popularity, v + 1e-3 * c.popularity];
        row.extend(POPS.map(|p| rank_with(&a, c, p)));
        row.extend(CO.map(|(p, w)| rank_with(&a, c, p) + co_watch::bonus(*v, a.below_niche, w)));
        for (col, v) in out.iter_mut().zip(row) {
            col.push(v);
        }
    }
    out
}

/// Место убранной истории: доля кандидатов ниже неё и само место.
type Hit = (f64, f64);

fn hit(scores: &[f64], target: usize) -> Hit {
    let p = place(scores, target);
    (1.0 - (p - 1.0) / (scores.len() as f64 - 1.0), p)
}

/// Средние по людям (каждый весит одинаково): перцентиль, медианное место, доли первых 10, 50 и 100.
fn print(name: &str, people: &[Vec<Hit>]) {
    let people: Vec<&Vec<Hit>> = people.iter().filter(|p| !p.is_empty()).collect();
    let mean = |f: &dyn Fn(&Vec<Hit>) -> f64| {
        people.iter().map(|p| f(p)).sum::<f64>() / people.len() as f64
    };
    let top =
        |k: f64| 100.0 * mean(&|p| p.iter().filter(|h| h.1 <= k).count() as f64 / p.len() as f64);
    let median = mean(&|p| super::median(p.iter().map(|h| h.1).collect()));
    println!(
        "{name:<34} людей {:>3}  перцентиль {:.3}  медиана {median:>5.0}  первые 10/50/100: {:>4.1} / {:>4.1} / {:>4.1} %",
        people.len(),
        mean(&|p| p.iter().map(|h| h.0).sum::<f64>() / p.len() as f64),
        top(10.0),
        top(50.0),
        top(100.0),
    );
}

/// Результаты одного человека: варианты «без одной истории» и подбор манги по дневнику аниме.
struct Person {
    history: usize,
    covered: bool,
    /// Человек из половины «для выбора» (вторая — «для отчёта»).
    tune: bool,
    own: Vec<Vec<Hit>>,
    /// То же для начинающих: первые [`KNOWN`] историй известны, остальные угадываем; варианты — [`START`].
    starts: Vec<Vec<Vec<Hit>>>,
}

/// Сколько историй манги уже отмечено у начинающего.
const KNOWN: [usize; 4] = [0, 3, 10, 25];

/// Боевые веса и название варианта с ними.
const PRODUCTION: &str = "боевой порядок манги";
const MANGA: Weights = Weights::of(MediaType::Manga);

/// Настройка порядка для начинающего.
struct Start {
    name: &'static str,
    /// Учитывать ли вкус и брать ли в него дневник аниме.
    taste: bool,
    anime: bool,
    popularity: f64,
    /// Вес «похожих»; `originals` — считать и по первоисточникам просмотренных аниме.
    co: f64,
    originals: bool,
    /// Надбавка самому первоисточнику.
    boost: f64,
}

const fn begin(
    name: &'static str,
    taste: bool,
    anime: bool,
    popularity: f64,
    co: f64,
    originals: bool,
    boost: f64,
) -> Start {
    Start {
        name,
        taste,
        anime,
        popularity,
        co,
        originals,
        boost,
    }
}

const START: [Start; 13] = [
    begin("по популярности", false, false, 1.0, 0.0, false, 0.0),
    begin(
        "как у аниме: вкус по манге",
        true,
        false,
        0.3,
        0.6,
        false,
        0.0,
    ),
    begin("вкус по аниме и манге", true, true, 0.3, 0.6, false, 0.0),
    begin(
        "+ похожие на первоисточники",
        true,
        true,
        0.3,
        0.6,
        true,
        0.0,
    ),
    begin("+ первоисточникам 0.25", true, true, 0.3, 0.6, true, 0.25),
    begin("+ первоисточникам 0.5", true, true, 0.3, 0.6, true, 0.5),
    begin("+ популярность 0.6", true, true, 0.6, 0.6, true, 0.25),
    begin("+ популярность 1", true, true, 1.0, 0.6, true, 0.25),
    begin(
        "популярность 0.6, похожие 1",
        true,
        true,
        0.6,
        1.0,
        true,
        0.25,
    ),
    begin(
        "популярность 1, похожие 1",
        true,
        true,
        1.0,
        1.0,
        true,
        0.25,
    ),
    begin(
        PRODUCTION,
        true,
        false,
        MANGA.popularity,
        MANGA.co_watch,
        true,
        MANGA.original,
    ),
    begin(
        "без вкуса: популярность 1, похожие 1",
        false,
        false,
        1.0,
        1.0,
        true,
        0.25,
    ),
    begin(
        "без вкуса и первоисточников",
        false,
        false,
        1.0,
        1.0,
        false,
        0.0,
    ),
];

/// Начинающий читатель: из манги известны `known` историй, есть дневник аниме.
#[allow(clippy::too_many_arguments)]
fn start(
    d: &Data,
    items: &[Item],
    space: &mut Space,
    own: &[TitleSignal],
    anime: &[TitleSignal],
    keys: &[i64],
    place_of: &HashMap<i64, usize>,
    known: usize,
) -> Vec<Vec<Hit>> {
    let step = keys.len() / known.max(1);
    let seen: HashSet<i64> = (0..known).map(|i| keys[i * step]).collect();
    let few: Vec<TitleSignal> = own
        .iter()
        .filter(|t| seen.contains(&key_of(t.franchise, t.title_id)))
        .cloned()
        .collect();
    let both: Vec<TitleSignal> = anime.iter().chain(&few).cloned().collect();
    // первоисточник просмотренного аниме — как прочитанная манга с тем же статусом
    let mut watched: HashSet<i64> = HashSet::new();
    let mut originals = few.clone();
    for t in anime {
        if let Some(f) = t.franchise
            && let Some(&i) = place_of.get(&f)
            && watched.insert(f)
        {
            originals.push(TitleSignal {
                title_id: d.pool[i].id,
                ..t.clone()
            });
        }
    }
    let set: Vec<usize> = (0..d.pool.len())
        .filter(|&i| !seen.contains(&key_of(d.pool[i].franchise, d.pool[i].id)))
        .collect();
    let set_keys: Vec<i64> = set
        .iter()
        .map(|&i| key_of(d.pool[i].franchise, d.pool[i].id))
        .collect();
    let co = [&few, &originals].map(|h| co_watch::normalized(&d.co.signals(h), &set_keys));
    let models = [few.as_slice(), &both, MANGA.taste(&few)].map(|h| {
        let m = Model::build_with(space, h, Params::default());
        set.iter()
            .map(|&i| m.assess(&items[i], None))
            .collect::<Vec<_>>()
    });
    let targets: Vec<usize> = set_keys
        .iter()
        .enumerate()
        .filter(|(_, k)| keys.binary_search(k).is_ok())
        .map(|(i, _)| i)
        .collect();
    START
        .iter()
        .map(|v| {
            let co = &co[usize::from(v.originals)];
            let scores: Vec<f64> = set
                .iter()
                .enumerate()
                .map(|(n, &i)| {
                    let c = &d.pool[i];
                    let production = usize::from(v.name == PRODUCTION) * 2;
                    let a = &models[usize::from(v.anime) + production][n];
                    let base = if v.taste {
                        rank_with(a, c, v.popularity) + co_watch::bonus(co[n], a.below_niche, v.co)
                    } else {
                        v.popularity * c.popularity + v.co * co[n]
                    };
                    let original = c.franchise.is_some_and(|f| watched.contains(&f));
                    base + v.boost * f64::from(original)
                })
                .collect();
            targets.iter().map(|&t| hit(&scores, t)).collect()
        })
        .collect()
}

fn person(d: &Data, (n, l): (usize, &Lists), items: &[Item], space: &mut Space) -> Person {
    let own = d.history(&l.manga, 0);
    let mut keys: Vec<i64> = own
        .iter()
        .map(|t| key_of(t.franchise, t.title_id))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    let place_of: HashMap<i64, usize> = d
        .pool
        .iter()
        .enumerate()
        .map(|(i, c)| (key_of(c.franchise, c.id), i))
        .collect();
    let mut out = vec![vec![]; names().len()];
    for held in keys.iter().step_by(keys.len().div_ceil(HELD)) {
        let Some(&target) = place_of.get(held) else {
            continue;
        };
        let rest: Vec<TitleSignal> = own
            .iter()
            .filter(|t| key_of(t.franchise, t.title_id) != *held)
            .cloned()
            .collect();
        let read: HashSet<i64> = keys.iter().copied().filter(|k| k != held).collect();
        let set: Vec<usize> = (0..d.pool.len())
            .filter(|&i| !read.contains(&key_of(d.pool[i].franchise, d.pool[i].id)))
            .collect();
        let target = set.iter().position(|&i| i == target).unwrap();
        for (o, s) in out.iter_mut().zip(scores(d, space, items, &set, &rest)) {
            o.push(hit(&s, target));
        }
    }
    let anime = d.history(&l.anime, ANIME);
    let mut starts = Vec::new();
    if anime.len() >= 20 && keys.len() >= 15 {
        for known in KNOWN {
            starts.push(start(
                d, items, space, &own, &anime, &keys, &place_of, known,
            ));
        }
    }
    let covered = own
        .iter()
        .filter(|t| d.co.covered(std::slice::from_ref(t)) > 0)
        .count();
    Person {
        history: keys.len(),
        tune: n % 2 == 0,
        covered: covered * 10 >= own.len() * 9,
        own: out,
        starts,
    }
}

#[test]
#[ignore = "нужны данные: MANGA_EVAL_DIR"]
fn manga_order_on_open_lists() {
    let mut d = Data::load();
    let mut space = d.space.clone();
    let items: Vec<Item> = d
        .pool
        .iter()
        .map(|c| space.candidate(features_of(c)))
        .collect();
    let lists = std::mem::take(&mut d.lists);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let people: Vec<Person> = std::thread::scope(|s| {
        let (d, lists, items) = (&d, &lists, &items);
        let jobs: Vec<_> = (0..threads)
            .map(|t| {
                let mut space = space.clone();
                s.spawn(move || {
                    let mine = lists.iter().enumerate().skip(t).step_by(threads);
                    mine.map(|l| person(d, l, items, &mut space))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    let mut sizes: Vec<f64> = people.iter().map(|p| p.history as f64).collect();
    println!(
        "\nКандидатов {}, людей {}, историй у человека (медиана) {}",
        d.pool.len(),
        people.len(),
        super::median(std::mem::take(&mut sizes))
    );
    let show = |title: &str, filter: &dyn Fn(&&Person) -> bool, from: usize| {
        println!("\n{title}");
        for (i, n) in names().iter().enumerate().skip(from) {
            let rows: Vec<_> = people
                .iter()
                .filter(filter)
                .map(|p| p.own[i].clone())
                .collect();
            print(n, &rows);
        }
    };
    show("Все", &|_| true, 0);
    show("Похожие загружены, для выбора", &|p| p.covered && p.tune, 0);
    show(
        "Похожие загружены, для отчёта",
        &|p| p.covered && !p.tune,
        0,
    );
    show("Историй до 60", &|p| p.history <= 60, 0);
    show("Историй больше 60", &|p| p.history > 60, 0);
    for (k, known) in KNOWN.iter().enumerate() {
        for (half, tune) in [("для выбора", true), ("для отчёта", false)] {
            println!("\nНовичок, известно историй манги {known}, {half}");
            for (i, v) in START.iter().enumerate() {
                let rows = people
                    .iter()
                    .filter(|p| p.covered && p.tune == tune && !p.starts.is_empty());
                print(
                    v.name,
                    &rows.map(|p| p.starts[k][i].clone()).collect::<Vec<_>>(),
                );
            }
        }
    }
}
