//! Промпт разметки и разбор ответа модели. Системная часть (правила и словарь) одна на все тайтлы, поэтому кэшируется у поставщика;
//! меняется только карточка тайтла. Ответ — один JSON-объект; разбор строгий к словарю: чужие теги, уровни вне 0–3 и мусор отбрасываются.

use serde_json::Value;

use crate::vocab::{self, Kind};
use anime_providers::MediaType;

/// Сколько знаков описания отдаём модели.
const DESCRIPTION_CHARS: usize = 1500;
const VIBE_CHARS: usize = 200;
const EXTRA_MAX: usize = 3;
const EXTRA_CHARS: usize = 30;
const EXTRA_WORDS: usize = 3;

/// Данные тайтла для разметки.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TitleInput {
    pub id: i64,
    pub name: String,
    pub name_orig: String,
    pub year: Option<i32>,
    pub kind: Option<String>,
    pub episodes_total: Option<i32>,
    /// У манги своё вступление промпта и объём в главах и томах.
    #[sqlx(try_from = "String")]
    pub media_type: MediaType,
    pub chapters_total: Option<i32>,
    pub volumes_total: Option<i32>,
    pub description: Option<String>,
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Text,
    Memory,
}

impl Source {
    pub fn code(self) -> &'static str {
        match self {
            Source::Text => "text",
            Source::Memory => "memory",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedTag {
    pub tag: &'static str,
    pub level: Option<i16>,
    /// Уверенность и источник есть только в пилотном ответе; в компактном (боевом) их нет.
    pub confidence: Option<f32>,
    pub source: Option<Source>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsed {
    /// Данных мало: тегов нет.
    pub unknown: bool,
    pub vibe: Option<String>,
    pub extra: Vec<String>,
    pub tags: Vec<ParsedTag>,
}

const INTRO: &str = "Ты размечаешь аниме тегами для сервиса подбора. По данным о тайтле (название, год, жанры источников, описание) выбери теги СТРОГО из словаря ниже: \
другие теги ставить нельзя.\n\n\
Правила:\n";

/// Вступление и оговорки для манги: словарь общий с аниме (вкус человека один), поэтому определения не меняем, а говорим, как их читать.
const INTRO_MANGA: &str = "Ты размечаешь мангу, манхву и маньхуа тегами для сервиса подбора. По данным о тайтле (название, вид, год, жанры источника, \
описание) выбери теги СТРОГО из словаря ниже: другие теги ставить нельзя. Словарь общий с аниме: где в определении сказано про серии, сезоны, экран, кадры и \
зрителя, читай главы, арки, страницы и читателя.\n\n\
Правила:\n\
- Размечай саму мангу, а не её экранизацию: если аниме охватило только начало или изменило тон, решает манга.\n\
- Манхва и веб-романы: перерождение в мире книги или игры — isekai; возврат героя в собственное прошлое — петля времени (time_loop или \
time_manipulation, что есть в словаре), а не isekai. Наш мир сам стал игрой или сюжетом романа, героя никуда не перенесло — тоже не isekai.\n\
- Студенты вуза — adult_cast, а не school. В длинной истории тег места и возраста ставь по большей части глав.\n\
- Рисовку (теги art_…) не ставь никогда: по карточке её не видно.\n";

fn intro(media: MediaType) -> &'static str {
    match media {
        MediaType::Anime => INTRO,
        MediaType::Manga => INTRO_MANGA,
    }
}

/// Правила, общие у пилота и боевого режима: что считать тегом и как читать жанры.
const SHARED_RULES: &str = "- Если описания и жанров недостаточно и тайтл тебе твёрдо не знаком, верни unknown=true и пустой список тегов.\n\
- Флаг ставь, только если он определяет тайтл в целом: верен для большей части истории, а не для одной серии, арки или вступления. Обычно \
3–7 флагов; лучше меньше, но точно. Пример: если школа упоминается только в начале, а дальше всё действие идёт в другом месте (в игре, в другом мире), тега \
«школа» нет. Выбирай широкие теги, а не самые узкие из подходящих.\n\
- Теги-уровни ставь по описанным ступеням 0–3, только когда данных хватает.\n\
- Жанры источников — сильный сигнал: «Этти» значит, что фансервис не ниже 2; «Гарем» — тег harem; «Комедия» — юмор не ниже 2. Если жанр явно противоречит \
сюжету, опирайся на описание.\n";

/// Системная часть пилота: правила, словарь и подробный ответ (уверенность, источник, vibe, свободные слова). Один блок: он целиком ложится под точку кэша.
pub fn system_blocks() -> Vec<String> {
    let rules = format!(
        "{INTRO}\
- Ставь только то, что можешь честно обосновать. Для каждого тега укажи confidence (0–1: насколько ты уверен) и source: \"text\", если вывод опирается на \
описание и жанры из карточки, или \"memory\", если описания не хватает и ты опираешься на собственное знание этого тайтла. Не выдумывай: если не уверен в \
сюжете, снижай confidence или не ставь тег.\n\
{SHARED_RULES}\
- Для тегов-уровней указывай число level 0–3; флагам level не нужен.\n\
- vibe: одно предложение (до 200 знаков) о том, каков это тайтл по ощущению, живым языком, без спойлеров.\n\
- extra: до трёх общих слов или коротких фраз (1–2 слова, строчными буквами) о том, что важно в тайтле, но не помещается в словарь. Слово должно \
подходить десяткам других тайтлов («кулинария», «магическая академия», «месть», «путешествие»). Запрещено: имена героев, названия мест, организаций, \
богов и самого тайтла, номера сезонов и частей («третий сезон»), пересказ сюжета. Нет подходящего общего слова — оставь список пустым.\n\
- Ничего не пиши вне JSON.\n\n\
Ответ — один JSON-объект такого вида:\n\
{{\"unknown\": false, \"vibe\": \"...\", \"extra\": [\"...\"], \"tags\": [{{\"tag\": \"isekai\", \"confidence\": 0.9, \"source\": \"text\"}}, \
{{\"tag\": \"fanservice\", \"level\": 2, \"confidence\": 0.7, \"source\": \"memory\"}}]}}\n\n"
    );
    vec![format!("{rules}{}", vocab::vocabulary_text())]
}

/// Правила разметки словарём `v3`: только флаги, границы тегов — в их определениях.
const V3_RULES: &str = "- Если описания и жанров недостаточно и тайтл тебе твёрдо не знаком, верни unknown=true и пустой список тегов.\n\
- Размечай устойчивую концепцию всей франшизы и повторяющиеся механики сюжета, а не эпизоды, вступления и отдельные арки. Для сезонов одной истории теги общие.\n\
- Флаг ставь, только если есть положительное основание: описание, жанр источника или твёрдое знание тайтла. Узкие механики не выводи из широких жанров: \
фэнтези не значит прокачку, школа не значит гарем, экшен не значит турниры.\n\
- Читай определение целиком: часть после тире (когда тега нет) важнее названия. Близкие теги независимы: игровой мир, система уровней, подземелья, рост героя, \
мастерство героя ставь каждый по своему определению, а не набором.\n\
- Жанры источников — сильный сигнал («Гарем» — harem, «Этти» — fanservice), но если жанр явно противоречит описанию, опирайся на описание.\n\
- Обычно 5–10 флагов. Не добирай до нормы, слабые предположения не ставь. Только ключи словаря, по алфавиту.\n";

/// Системная часть боевой разметки: те же правила и словарь, ответ только списком тегов (мало выходных токенов, значит дёшево).
pub fn system_blocks_compact() -> Vec<String> {
    system_blocks_compact_in(vocab::VOCAB_VERSION, MediaType::Anime)
}

/// То же для словаря заданной версии; `v3` без уровней и со своими правилами.
pub fn system_blocks_compact_in(version: &str, media: MediaType) -> Vec<String> {
    let intro = intro(media);
    if version == crate::vocab_v3::VOCAB_V3 {
        let rules = format!(
            "{intro}{V3_RULES}\
- Ничего не пиши вне JSON.\n\n\
Ответ — один JSON-объект: {{\"unknown\": false, \"tags\": [\"dungeon_crawl\", \"level_system\"]}}. Каждый тег — ключ из словаря.\n\n"
        );
        return vec![format!("{rules}{}", vocab::vocabulary_text_of(version))];
    }
    let rules = format!(
        "{intro}\
- Ставь только то, что можешь честно обосновать: не уверен — не ставь тег.\n\
{SHARED_RULES}\
- Ничего не пиши вне JSON.\n\n\
Ответ — один JSON-объект: {{\"unknown\": false, \"tags\": [\"isekai\", \"fanservice:2\", \"pace:1\"]}}. Флаг записывай ключом тега, тег-уровень — \
ключом, двоеточием и числом 0–3.\n\n"
    );
    vec![format!("{rules}{}", vocab::vocabulary_text())]
}

/// Описание формата порции (несколько карточек в одном запросе): общее для ручного пилота и разметки порциями через API.
pub const PORTION_FORMAT: &str = "ФОРМАТ ПОРЦИИ. Я буду присылать по несколько карточек подряд; каждая начинается со строки `### <номер>`. Размечай каждую карточку \
независимо от остальных. Для каждой верни ровно одну строку JSON: {\"id\": <номер>, \"unknown\": false, \"tags\": [\"ключ\", …]}. Все строки — \
одним блоком кода, без пояснений, в порядке карточек, по одной строке на карточку (если данных мало — \"unknown\": true и пустой список тегов).";

/// Карточки порции подряд: каждая начинается со строки `### <номер>`.
pub fn cards_text(titles: &[TitleInput]) -> String {
    titles
        .iter()
        .map(|t| format!("### {}\n{}", t.id, user_text(t)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Системная часть запроса порцией: правила и словарь версии и формат порции.
pub fn portion_system(version: &str, media: MediaType) -> Vec<String> {
    let mut blocks = system_blocks_compact_in(version, media);
    let last = blocks.pop().unwrap_or_default();
    blocks.push(format!("{last}\n\n{PORTION_FORMAT}"));
    blocks
}

/// Карточка тайтла для запроса.
pub fn user_text(t: &TitleInput) -> String {
    let mut out = format!("Название: {} / {}\n", t.name, t.name_orig);
    if let Some(y) = t.year {
        out.push_str(&format!("Год: {y}\n"));
    }
    if let Some(k) = &t.kind {
        out.push_str(&format!("Вид: {k}\n"));
    }
    for (label, n) in [
        ("Серий", t.episodes_total),
        ("Томов", t.volumes_total),
        ("Глав", t.chapters_total),
    ] {
        if let Some(n) = n {
            out.push_str(&format!("{label}: {n}\n"));
        }
    }
    if !t.genres.is_empty() {
        out.push_str(&format!("Жанры источников: {}\n", t.genres.join(", ")));
    }
    match t
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        Some(d) => out.push_str(&format!(
            "Описание: {}\n",
            d.chars().take(DESCRIPTION_CHARS).collect::<String>()
        )),
        None => out.push_str("Описание: нет\n"),
    }
    out
}

fn clip(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
}

/// Свободное слово допускается, только если оно общее: не имя собственное (заглавная буква не в первом слове), без цифр, без «сезон»/«часть» и без слов
/// из названия самого тайтла (`names`). Слово приводится к строчным; пустое и слишком длинное отбрасывается.
fn general_word(raw: &str, names: &[&str]) -> Option<String> {
    let w = clip(raw, EXTRA_CHARS);
    let tokens: Vec<&str> = w.split_whitespace().collect();
    if tokens.is_empty() || tokens.len() > EXTRA_WORDS || w.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    if tokens
        .iter()
        .skip(1)
        .any(|t| t.chars().next().is_some_and(char::is_uppercase))
    {
        return None;
    }
    let lower = w.to_lowercase();
    let low_tokens: Vec<String> = lower.split_whitespace().map(str::to_owned).collect();
    let counted = low_tokens
        .iter()
        .any(|t| t.starts_with("сезон") || t.starts_with("season") || t == "часть" || t == "part");
    let from_title = low_tokens
        .iter()
        .filter(|t| t.chars().count() >= 4)
        .any(|t| {
            names.iter().any(|n| {
                n.to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|nt| nt == t)
            })
        });
    if counted || from_title {
        return None;
    }
    Some(lower)
}

/// Достаёт первый JSON-объект из ответа: модель может обернуть его текстом или кодовым блоком, а после него дописать пояснение или второй объект.
/// Берём ровно один объект с первой `{`, всё после него игнорируем (раньше текст резался до последней `}`, и любой хвост ломал разбор).
fn json_object(text: &str) -> Result<Value, String> {
    let Some(start) = text.find('{') else {
        return Err("no JSON object in the answer".into());
    };
    match serde_json::Deserializer::from_str(&text[start..])
        .into_iter::<Value>()
        .next()
    {
        Some(Ok(v)) if v.is_object() => Ok(v),
        Some(Ok(_)) => Err("the answer is not an object".into()),
        Some(Err(e)) => Err(format!("bad JSON: {e}")),
        None => Err("no JSON object in the answer".into()),
    }
}

/// Разбирает ответ модели. `names` — названия тайтла (русское и оригинальное): слова из них в свободных словах бесполезны. Ошибка — если JSON не нашёлся
/// или не объект; всё остальное отбрасывается по частям.
pub fn parse(text: &str, names: &[&str]) -> Result<Parsed, String> {
    let json = json_object(text)?;
    let obj = json.as_object().ok_or("the answer is not an object")?;
    let unknown = obj.get("unknown").and_then(Value::as_bool).unwrap_or(false);
    let vibe = obj
        .get("vibe")
        .and_then(Value::as_str)
        .map(|v| clip(v, VIBE_CHARS))
        .filter(|v| !v.is_empty());
    let mut extra: Vec<String> = Vec::new();
    for word in obj
        .get("extra")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if let Some(w) = general_word(word, names).filter(|w| !extra.contains(w)) {
            extra.push(w);
        }
    }
    extra.truncate(EXTRA_MAX);
    let mut tags: Vec<ParsedTag> = Vec::new();
    if !unknown {
        for item in obj
            .get("tags")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(def) = item
                .get("tag")
                .and_then(Value::as_str)
                .and_then(vocab::find)
            else {
                continue;
            };
            if tags.iter().any(|t| t.tag == def.key) {
                continue;
            }
            let level = match def.kind {
                Kind::Flag => None,
                Kind::Level => match item.get("level").and_then(Value::as_i64) {
                    Some(l) if (0..=3).contains(&l) => Some(l as i16),
                    _ => continue,
                },
            };
            let confidence = item
                .get("confidence")
                .and_then(Value::as_f64)
                .map_or(0.5, |c| c.clamp(0.0, 1.0)) as f32;
            let source = if item.get("source").and_then(Value::as_str) == Some("text") {
                Source::Text
            } else {
                Source::Memory
            };
            tags.push(ParsedTag {
                tag: def.key,
                level,
                confidence: Some(confidence),
                source: Some(source),
            });
        }
    }
    Ok(Parsed {
        unknown,
        vibe,
        extra,
        tags,
    })
}

/// Разбирает компактный ответ боевой разметки: `{"unknown": false, "tags": ["isekai", "fanservice:2"]}`. Чужие ключи, уровни вне 0–3, уровень-тег
/// без уровня и повторы отбрасываются; `unknown` — тегов нет.
pub fn parse_compact(text: &str) -> Result<Parsed, String> {
    parse_compact_in(vocab::VOCAB_VERSION, text)
}

/// Разбор компактного ответа по словарю заданной версии: ключи и вид тегов (флаг или уровень) берутся из него.
pub fn parse_compact_in(version: &str, text: &str) -> Result<Parsed, String> {
    let json = json_object(text)?;
    let unknown = json
        .get("unknown")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut tags: Vec<ParsedTag> = Vec::new();
    if !unknown {
        for item in json
            .get("tags")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let (key, level) = match item.split_once(':') {
                Some((k, l)) => (k.trim(), l.trim().parse::<i64>().ok()),
                None => (item.trim(), None),
            };
            let Some(def) = vocab::find_in(version, key) else {
                continue;
            };
            if tags.iter().any(|t| t.tag == def.key) {
                continue;
            }
            let level = match def.kind {
                Kind::Flag => None,
                Kind::Level => match level {
                    Some(l) if (0..=3).contains(&l) => Some(l as i16),
                    _ => continue,
                },
            };
            tags.push(ParsedTag {
                tag: def.key,
                level,
                confidence: None,
                source: None,
            });
        }
    }
    Ok(Parsed {
        unknown,
        tags,
        ..Parsed::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> TitleInput {
        TitleInput {
            id: 1,
            name: "Врата Штейна".into(),
            name_orig: "Steins;Gate".into(),
            year: Some(2011),
            kind: Some("tv".into()),
            episodes_total: Some(24),
            media_type: MediaType::Anime,
            chapters_total: None,
            volumes_total: None,
            description: Some("Описание".into()),
            genres: vec!["Триллер".into(), "Фантастика".into()],
        }
    }

    #[test]
    fn the_card_has_the_facts_and_marks_a_missing_description() {
        let t = user_text(&input());
        assert!(
            t.contains("Врата Штейна / Steins;Gate")
                && t.contains("Год: 2011")
                && t.contains("Жанры источников: Триллер, Фантастика")
        );
        let none = user_text(&TitleInput {
            description: None,
            ..input()
        });
        assert!(none.contains("Описание: нет"));
        let long = user_text(&TitleInput {
            description: Some("я".repeat(5000)),
            ..input()
        });
        assert!(long.chars().count() < 1700, "описание обрезано");
    }

    #[test]
    fn manga_gets_its_own_rules_and_the_same_vocabulary() {
        for version in ["v2", "v3"] {
            let manga = &system_blocks_compact_in(version, MediaType::Manga)[0];
            let anime = &system_blocks_compact_in(version, MediaType::Anime)[0];
            assert!(manga.contains("манхву") && !anime.contains("манхву"));
            assert!(manga.ends_with(&vocab::vocabulary_text_of(version)));
        }
        let card = user_text(&TitleInput {
            media_type: MediaType::Manga,
            episodes_total: None,
            chapters_total: Some(652),
            volumes_total: Some(20),
            ..input()
        });
        assert!(card.contains("Томов: 20\nГлав: 652\n") && !card.contains("Серий"));
    }

    #[test]
    fn a_good_answer_is_parsed_with_the_text_around_the_json_ignored() {
        let p = parse(
            "Вот ответ:\n```json\n{\"unknown\": false, \"vibe\": \"Мрачная фантастика\", \"extra\": [\"микроволновка\", \"  \", \"петли\"], \
             \"tags\": [{\"tag\": \"time_loop\", \"confidence\": 0.9, \"source\": \"text\"}, {\"tag\": \"fanservice\", \"level\": 0, \"confidence\": 0.8}]}\n```",
            &[],
        )
        .unwrap();
        assert!(!p.unknown);
        assert_eq!(p.vibe.as_deref(), Some("Мрачная фантастика"));
        assert_eq!(p.extra, ["микроволновка", "петли"]);
        assert_eq!(p.tags.len(), 2);
        assert_eq!(
            (p.tags[0].tag, p.tags[0].level, p.tags[0].source),
            ("time_loop", None, Some(Source::Text))
        );
        // уровень 0 — значимое значение, источник по умолчанию — память
        assert_eq!(
            (p.tags[1].tag, p.tags[1].level, p.tags[1].source),
            ("fanservice", Some(0), Some(Source::Memory))
        );
    }

    #[test]
    fn the_vocabulary_is_enforced_and_junk_is_dropped() {
        let p = parse(
            "{\"tags\": [{\"tag\": \"made_up\", \"confidence\": 1}, {\"tag\": \"fanservice\", \"confidence\": 0.9}, {\"tag\": \"pace\", \"level\": 7, \"confidence\": 0.9}, \
             {\"tag\": \"isekai\", \"confidence\": 5}, {\"tag\": \"isekai\", \"confidence\": 0.1}]}",
            &[],
        )
        .unwrap();
        // чужой тег, уровень-тег без уровня, уровень вне 0–3 и повтор отброшены; уверенность ограничена единицей
        assert_eq!(p.tags.len(), 1);
        assert_eq!((p.tags[0].tag, p.tags[0].confidence), ("isekai", Some(1.0)));
    }

    #[test]
    fn free_words_must_be_general_not_names_seasons_or_the_title() {
        let names = [
            "Может, я встречу тебя в подземелье?",
            "Dungeon ni Deai wo Motomeru",
        ];
        let p = parse(
            "{\"extra\": [\"подземелье Орарио\", \"третий сезон\", \"Season 2\", \"война фамилий\", \"подземелье\", \"VR-игра\", \"охота на боссов\", \"Охота На Боссов\", \"боги\"]}",
            &names,
        )
        .unwrap();
        // имя собственное, сезон, цифра и слово из названия отброшены; повтор и заглавные приведены к одному виду; не больше трёх
        assert_eq!(p.extra, ["война фамилий", "vr-игра", "охота на боссов"]);
    }

    #[test]
    fn the_compact_answer_is_a_list_of_keys_with_levels_and_junk_is_dropped() {
        let p = parse_compact(
            "```json\n{\"unknown\": false, \"tags\": [\"isekai\", \"fanservice:2\", \"pace\", \"darkness:7\", \"made_up\", \"isekai\", \" comedy : 3 \"]}\n```",
        )
        .unwrap();
        let got: Vec<(&str, Option<i16>)> = p.tags.iter().map(|t| (t.tag, t.level)).collect();
        // уровень-тег без уровня, уровень вне 0–3, чужой ключ и повтор отброшены; пробелы терпим
        assert_eq!(
            got,
            [
                ("isekai", None),
                ("fanservice", Some(2)),
                ("comedy", Some(3))
            ]
        );
        assert!(
            p.tags
                .iter()
                .all(|t| t.confidence.is_none() && t.source.is_none())
        );
        assert!(
            parse_compact("{\"unknown\": true, \"tags\": [\"isekai\"]}")
                .unwrap()
                .tags
                .is_empty()
        );
        assert!(parse_compact("не знаю").is_err());
    }

    #[test]
    fn text_or_a_second_object_after_the_json_does_not_break_the_answer() {
        // это и были 189 ошибок боевого прогона: «trailing characters»
        let two = "{\"unknown\": false, \"tags\": [\"isekai\"]}\n\n{\"unknown\": true}";
        assert_eq!(parse_compact(two).unwrap().tags.len(), 1);
        let prose = "```json\n{\"unknown\": false, \"tags\": [\"harem\", \"comedy:2\"]}\n```\nПоставил по описанию {жанры} источника.";
        assert_eq!(parse_compact(prose).unwrap().tags.len(), 2);
        assert_eq!(
            parse("{\"tags\": []} и ещё {текст}", &[])
                .unwrap()
                .tags
                .len(),
            0
        );
        // оборванный объект по-прежнему ошибка, а не тихо пустой ответ
        assert!(parse_compact("{\"unknown\": false, \"tags\": [\"isekai\"").is_err());
    }

    #[test]
    fn the_compact_system_part_has_the_vocabulary_but_no_pilot_fields() {
        let c = &system_blocks_compact()[0];
        assert!(c.contains("isekai:") && c.contains("fanservice:") && c.contains("unknown"));
        assert!(!c.contains("confidence") && !c.contains("vibe") && !c.contains("extra"));
        assert!(c.chars().count() < system_blocks()[0].chars().count());
    }

    #[test]
    fn unknown_means_no_tags_and_a_non_json_answer_is_an_error() {
        let p = parse(
            "{\"unknown\": true, \"tags\": [{\"tag\": \"isekai\", \"confidence\": 1}]}",
            &[],
        )
        .unwrap();
        assert!(p.unknown && p.tags.is_empty());
        assert!(parse("Не знаю такого аниме", &[]).is_err());
        assert!(parse("{ broken", &[]).is_err());
    }

    #[test]
    fn the_system_part_is_one_cacheable_block_with_the_vocabulary() {
        let blocks = system_blocks();
        assert_eq!(blocks.len(), 1);
        assert!(
            blocks[0].contains("isekai:")
                && blocks[0].contains("fanservice:")
                && blocks[0].contains("unknown=true")
        );
    }

    #[test]
    fn the_v3_answer_is_flags_only_and_read_by_the_v3_vocabulary() {
        let text = r#"{"unknown": false, "tags": ["level_system", "fanservice", "pace:1", "fanservice:2", "urban_fantasy"]}"#;
        let v3 = parse_compact_in("v3", text).unwrap();
        let keys: Vec<_> = v3.tags.iter().map(|t| (t.tag, t.level)).collect();
        assert_eq!(keys, [("level_system", None), ("fanservice", None)]);
        // в v2 тот же ключ — шкала: без числа его не принимаем, с числом принимаем
        let v2 = parse_compact_in("v2", text).unwrap();
        let keys: Vec<_> = v2.tags.iter().map(|t| (t.tag, t.level)).collect();
        assert_eq!(
            keys,
            [
                ("pace", Some(1)),
                ("fanservice", Some(2)),
                ("urban_fantasy", None)
            ]
        );
        let v3_prompt = &system_blocks_compact_in("v3", MediaType::Anime)[0];
        assert!(v3_prompt.contains("level_system:") && !v3_prompt.contains("pace:"));
        assert!(system_blocks_compact()[0].contains("pace:"));
    }
}
