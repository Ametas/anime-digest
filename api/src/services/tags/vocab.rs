//! Словарь тегов каталога (версия `VOCAB_VERSION`): что модель вправе ставить тайтлу. Словарь закрытый, модель выбирает только из него; всё
//! остальное она может сказать свободными словами (`extra`) и одной строкой `vibe`, а мы раз в какое-то время смотрим частые слова и продвигаем
//! их в словарь (версия растёт, старые прогоны остаются привязанными к своей версии).
//!
//! Теги двух видов: флаг («есть/нет») и уровень 0–3 с описанием каждой ступени. Определения нужны модели в промпте: без них «гарем» и «этти»
//! каждый раз понимаются по-своему.

/// Версия словаря: меняем состав или смысл тегов — меняем версию.
pub const VOCAB_VERSION: &str = "v2";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Flag,
    /// Уровень 0–3; `levels` — смысл ступеней 0, 1, 2, 3.
    Level,
}

#[derive(Debug, Clone, Copy)]
pub struct Tag {
    pub key: &'static str,
    /// Название для интерфейса.
    pub ru: &'static str,
    pub kind: Kind,
    /// Определение для модели: что именно значит тег.
    pub help: &'static str,
    /// Ступени уровня 0..3 (у флагов пусто).
    pub levels: [&'static str; 4],
}

pub(super) const fn flag(key: &'static str, ru: &'static str, help: &'static str) -> Tag {
    Tag {
        key,
        ru,
        kind: Kind::Flag,
        help,
        levels: ["", "", "", ""],
    }
}

const fn level(
    key: &'static str,
    ru: &'static str,
    help: &'static str,
    levels: [&'static str; 4],
) -> Tag {
    Tag {
        key,
        ru,
        kind: Kind::Level,
        help,
        levels,
    }
}

pub const TAGS: &[Tag] = &[
    // --- мир и сюжет
    flag(
        "isekai",
        "Исекай",
        "Герой переносится или перерождается в другой мир (фэнтези-мир, игра, иная эпоха).",
    ),
    flag(
        "game_world",
        "Игровой мир",
        "Действие в игре: MMO, VR, система уровней и характеристик, смерть в игре значима.",
    ),
    flag(
        "urban_fantasy",
        "Городское фэнтези",
        "Магия, нечисть, демоны и спецслужбы в современном городе; обычная жизнь рядом с тайной.",
    ),
    flag(
        "dark_fantasy",
        "Тёмное фэнтези",
        "Фэнтези-мир жестокий и мрачный: война, проклятия, упадок, выживание.",
    ),
    flag(
        "scifi",
        "Научная фантастика",
        "Технологии будущего, космос, ИИ, киборги.",
    ),
    flag(
        "mecha",
        "Меха",
        "Боевые роботы управляются людьми и играют большую роль.",
    ),
    flag(
        "post_apocalypse",
        "Постапокалипсис",
        "Мир после катастрофы, руины, выживание.",
    ),
    flag(
        "historical",
        "Историческое",
        "Реальная историческая эпоха как основа сеттинга (самураи, империи и т. п.).",
    ),
    flag(
        "time_loop",
        "Петля времени",
        "Перемотка, возвраты в прошлое, повтор одного отрезка времени как двигатель сюжета.",
    ),
    flag(
        "horror",
        "Хоррор",
        "Цель — напугать: ужасы, мистическая жуть, триллерная жуть.",
    ),
    flag(
        "mystery",
        "Тайна и детектив",
        "Расследования, загадки, постепенное раскрытие правды.",
    ),
    flag(
        "survival",
        "Выживание",
        "Смертельные игры, ловушки, борьба за жизнь с ограниченными ресурсами.",
    ),
    flag(
        "politics_intrigue",
        "Политика и интриги",
        "Заговоры, борьба за власть, стратегия, переговоры важны не меньше боёв.",
    ),
    flag(
        "military",
        "Военное",
        "Армия, отряды, операции, война как основа сюжета.",
    ),
    flag(
        "crime",
        "Криминал",
        "Мафия, преступники, полиция, расследования с насилием.",
    ),
    // --- герой
    flag(
        "weak_to_strong",
        "Рост героя",
        "Слабый или обычный герой постепенно становится сильным: прокачка, тренировки, победы над сильными.",
    ),
    flag(
        "overpowered_hero",
        "Всесильный герой",
        "Герой почти непобедим с начала; интерес не в том, победит ли он.",
    ),
    flag(
        "antihero_lead",
        "Антигерой или злодей в центре",
        "Главный герой морально серый, злодей или играет против «правильного».",
    ),
    flag(
        "ensemble_cast",
        "Ансамбль",
        "Несколько равноправных героев, а не один главный.",
    ),
    flag(
        "found_family",
        "Найденная семья",
        "Одиночки или изгои собираются в команду, которая становится семьёй.",
    ),
    flag(
        "adult_cast",
        "Взрослые герои",
        "Главные герои взрослые (примерно от 20 лет), с работой и взрослыми проблемами.",
    ),
    // --- отношения
    flag(
        "harem",
        "Гарем",
        "Вокруг героя собираются несколько девушек, которые к нему неравнодушны, и это заметно в сюжете.",
    ),
    flag(
        "reverse_harem",
        "Обратный гарем",
        "Вокруг героини собираются несколько парней, неравнодушных к ней.",
    ),
    flag(
        "romance_main",
        "Романтика главная",
        "Любовная линия — основной двигатель сюжета, а не фон.",
    ),
    flag(
        "slow_burn",
        "Неловкая романтика",
        "Отношения строятся медленно, через смущение, неловкие ситуации и недосказанность, без напора.",
    ),
    // --- жизнь и дело
    flag(
        "school",
        "Школа",
        "Основное действие большую часть истории проходит в школе или академии, герои — ученики. Если школа только вступление или упоминание, тега нет.",
    ),
    flag(
        "slice_of_life",
        "Повседневность",
        "Сюжет — быт и небольшие события, без большой угрозы и глобальной цели.",
    ),
    flag(
        "cozy_healing",
        "Уют и исцеление",
        "Тёплая, успокаивающая атмосфера, истории про отдых и душевное восстановление.",
    ),
    flag(
        "sports",
        "Спорт",
        "Соревнования и тренировки — суть сюжета.",
    ),
    flag(
        "music_arts",
        "Музыка и искусство",
        "Музыка, театр, рисование, творчество в центре.",
    ),
    flag(
        "tournament_battles",
        "Турниры и дуэли",
        "Структура сюжета — турниры, дуэли, рейтинги бойцов.",
    ),
    // --- рисовка (одна из)
    flag(
        "art_modern_glossy",
        "Рисовка: современная глянцевая",
        "Яркая, чистая, детальная цифровая картинка последних лет.",
    ),
    flag(
        "art_classic",
        "Рисовка: классическая",
        "Привычная телевизионная рисовка 2000-х и 2010-х без выраженного стиля.",
    ),
    flag(
        "art_retro",
        "Рисовка: ретро",
        "Старая рисовка (90-е, начало 2000-х) с плёночной стилистикой.",
    ),
    flag(
        "art_stylized",
        "Рисовка: необычная",
        "Узнаваемый авторский стиль, нестандартная палитра или анимация.",
    ),
    // --- уровни 0–3
    level(
        "fanservice",
        "Фансервис",
        "Откровенные сцены и кадры ради зрителя (этти): купальники, обнажёнка, двусмысленные ситуации. Хентай не рассматриваем.",
        [
            "нет",
            "эпизодически",
            "регулярно, заметная часть",
            "центральный элемент",
        ],
    ),
    level(
        "violence",
        "Насилие и кровь",
        "Жестокость и кровь на экране.",
        ["почти нет", "умеренно", "много", "очень жёстко, чернуха"],
    ),
    level(
        "comedy",
        "Юмор",
        "Доля комедии в тоне и сюжете.",
        [
            "почти нет",
            "эпизодически",
            "заметная часть",
            "основа тайтла",
        ],
    ),
    level(
        "romance",
        "Романтика",
        "Вес любовной линии в сюжете.",
        ["нет", "фоном", "важная линия", "главное"],
    ),
    level(
        "tension",
        "Напряжение",
        "Психологическое давление, ощущение угрозы и неопределённости.",
        ["спокойно", "изредка", "часто", "постоянно"],
    ),
    level(
        "pace",
        "Темп",
        "Скорость развития событий.",
        ["неспешный", "средний", "динамичный", "стремительный"],
    ),
    level(
        "darkness",
        "Мрачность",
        "Тон истории: от светлого к мрачному.",
        ["светлый", "нейтральный", "заметно мрачный", "беспросветный"],
    ),
    level(
        "complexity",
        "Сложность сюжета",
        "Насколько запутан сюжет и сколько нужно держать в голове.",
        ["очень простой", "простой", "средний", "сложный"],
    ),
];

/// Каноничное имя версии словаря (`'static`), если такая версия есть.
pub fn known(version: &str) -> Option<&'static str> {
    [VOCAB_VERSION, super::vocab_v3::VOCAB_V3]
        .into_iter()
        .find(|v| *v == version)
}

/// Теги словаря заданной версии; `None` — такой версии нет.
pub fn tags_of(version: &str) -> Option<&'static [Tag]> {
    match version {
        VOCAB_VERSION => Some(TAGS),
        super::vocab_v3::VOCAB_V3 => Some(super::vocab_v3::TAGS_V3),
        _ => None,
    }
}

/// Тег по ключу в словаре заданной версии: вид тега (флаг или уровень) у одного ключа в разных версиях может различаться (`fanservice`).
pub fn find_in(version: &str, key: &str) -> Option<&'static Tag> {
    tags_of(version)?.iter().find(|t| t.key == key)
}

/// Тег по ключу для показа (название): сначала боевой словарь, затем `v3`, если ключ только в нём. Для разбора ответа модели и вида тега — `find_in`.
pub fn find(key: &str) -> Option<&'static Tag> {
    find_in(VOCAB_VERSION, key).or_else(|| find_in(super::vocab_v3::VOCAB_V3, key))
}

/// Признак тега для вкуса и метрик: флаг — его ключ, уровень — ключ с корзиной «low» (0–1) или «high» (2–3), как и в фильтрах подбора. Точные значения 0–3
/// слишком редки, чтобы по ним учиться; две корзины видны и в фильтре, и в профиле.
pub fn feature_key(tag: &str, level: Option<i16>) -> String {
    match level {
        None => tag.to_string(),
        Some(l) => format!("{tag}:{}", if l >= 2 { "high" } else { "low" }),
    }
}

/// Обратно: ключ тега и корзина уровня (`low`/`high`), если это признак-уровень.
pub fn split_feature(feature: &str) -> (&str, Option<&str>) {
    match feature.split_once(':') {
        Some((tag, bucket)) => (tag, Some(bucket)),
        None => (feature, None),
    }
}

/// Порядковый признак уровня для сходства: точный уровень 0–3 (`darkness#2`). Соседние уровни ближе далёких, чего две корзины `low`/`high` не дают.
pub fn level_feature(tag: &str, level: i16) -> String {
    format!("{tag}#{level}")
}

/// Обратно: ключ тега и точный уровень, если это порядковый признак.
pub fn split_level_feature(feature: &str) -> Option<(&str, i16)> {
    let (tag, level) = feature.split_once('#')?;
    Some((tag, level.parse().ok().filter(|l| (0..=3).contains(l))?))
}

/// Признак — корзина уровня (`darkness:high`): в сходстве её заменяют порядковые признаки, в профиле, объяснениях и фильтрах она остаётся.
pub fn is_level_bucket(feature: &str) -> bool {
    matches!(split_feature(feature), (_, Some("low" | "high")))
}

/// Семья связанных признаков: они ходят вместе, и в сходстве вносят вклад как один (иначе «исекай + игровой мир + гарем» считались бы трижды). Семьи заданы
/// вручную по словарю и жанрам, сведённым к тегам (`similar::canonical_genre`); признак — ключ тега, корзина или порядковый уровень.
pub fn family(feature: &str) -> Option<&'static str> {
    family_in(VOCAB_VERSION, feature)
}

/// Семья признака в словаре заданной версии: связи у версий разные (в `v3` нет уровней, но есть свои группы).
pub fn family_in(version: &str, feature: &str) -> Option<&'static str> {
    if version == super::vocab_v3::VOCAB_V3 {
        return super::vocab_v3::family(feature);
    }
    let key = feature
        .split_once([':', '#'])
        .map_or(feature, |(tag, _)| tag);
    Some(match key {
        "isekai" | "game_world" => "other_world",
        "weak_to_strong" | "overpowered_hero" | "tournament_battles" => "power_fantasy",
        "harem" | "reverse_harem" | "fanservice" => "harem_fanservice",
        "romance_main" | "slow_burn" | "romance" => "romance",
        "dark_fantasy" | "horror" | "survival" | "post_apocalypse" | "darkness" | "violence" => {
            "dark"
        }
        "politics_intrigue" | "military" | "crime" | "mystery" | "tension" => "intrigue",
        "slice_of_life" | "cozy_healing" | "comedy" => "cozy",
        "ensemble_cast" | "found_family" => "ensemble",
        "art_modern_glossy" | "art_classic" | "art_retro" | "art_stylized" => "art",
        _ => return None,
    })
}

/// Текст словаря для системного промпта: определения флагов и ступени уровней.
pub fn vocabulary_text() -> String {
    vocabulary_text_of(VOCAB_VERSION)
}

/// Текст словаря заданной версии для системного промпта.
pub fn vocabulary_text_of(version: &str) -> String {
    if version == super::vocab_v3::VOCAB_V3 {
        return super::vocab_v3::vocabulary_text();
    }
    let mut out = String::from("ФЛАГИ (ставь, только если тег явно подходит):\n");
    for t in TAGS.iter().filter(|t| t.kind == Kind::Flag) {
        out.push_str(&format!("- {}: {}\n", t.key, t.help));
    }
    out.push_str("\nУРОВНИ (для каждого тега-уровня укажи число 0–3, если данных достаточно):\n");
    for t in TAGS.iter().filter(|t| t.kind == Kind::Level) {
        out.push_str(&format!(
            "- {}: {} 0 = {}; 1 = {}; 2 = {}; 3 = {}.\n",
            t.key, t.help, t.levels[0], t.levels[1], t.levels[2], t.levels[3]
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_becomes_a_low_or_high_feature_and_back() {
        assert_eq!(feature_key("isekai", None), "isekai");
        assert_eq!(feature_key("fanservice", Some(1)), "fanservice:low");
        assert_eq!(feature_key("fanservice", Some(2)), "fanservice:high");
        assert_eq!(
            split_feature("fanservice:high"),
            ("fanservice", Some("high"))
        );
        assert_eq!(split_feature("isekai"), ("isekai", None));
    }

    #[test]
    fn ordinal_level_features_round_trip_and_buckets_are_recognised() {
        assert_eq!(level_feature("darkness", 2), "darkness#2");
        assert_eq!(split_level_feature("darkness#2"), Some(("darkness", 2)));
        assert_eq!(split_level_feature("darkness#7"), None);
        assert_eq!(split_level_feature("darkness:high"), None);
        assert!(
            is_level_bucket("darkness:low")
                && !is_level_bucket("darkness#1")
                && !is_level_bucket("isekai")
        );
    }

    #[test]
    fn families_group_related_features_whatever_their_form() {
        assert_eq!(family("isekai"), family("game_world"));
        assert_eq!(family("fanservice:high"), family("harem"));
        assert_eq!(family("darkness#3"), family("violence"));
        assert_eq!(family("sports"), None);
        // семьи собраны только из ключей словаря
        for (a, b) in [
            ("isekai", "game_world"),
            ("harem", "fanservice"),
            ("darkness", "violence"),
            ("tension", "crime"),
        ] {
            assert!(find(a).is_some() && find(b).is_some());
        }
    }

    #[test]
    fn keys_are_unique_snake_case_and_levels_have_four_steps() {
        let mut seen = std::collections::BTreeSet::new();
        for t in TAGS {
            assert!(seen.insert(t.key), "повтор {}", t.key);
            assert!(
                t.key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
                "{}",
                t.key
            );
            assert!(!t.help.is_empty() && !t.ru.is_empty());
            if t.kind == Kind::Level {
                assert!(t.levels.iter().all(|l| !l.is_empty()), "{}", t.key);
            }
        }
    }

    #[test]
    fn the_prompt_lists_every_tag_once() {
        let text = vocabulary_text();
        for t in TAGS {
            assert_eq!(
                text.matches(&format!("- {}:", t.key)).count(),
                1,
                "{}",
                t.key
            );
        }
    }
}
