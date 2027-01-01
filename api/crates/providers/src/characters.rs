//! Персонажи тайтла и те, кто их озвучил. Источник отдаёт всех исполнителей персонажа подряд, без языка дубляжа, поэтому японскую озвучку
//! отбираем по написанию имени ([`original_voices`]).

/// Персонаж в списке героев тайтла.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Character {
    pub external_id: String,
    /// Имя латиницей.
    pub name: String,
    pub name_ru: Option<String>,
    pub name_ja: Option<String>,
    pub poster_url: Option<String>,
}

/// То, что источник отдаёт только по одному персонажу.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterDetails {
    /// По-русски, без разметки. Часто раскрывает сюжет.
    pub description: Option<String>,
    /// Номера исполнителей на всех языках, в порядке источника.
    pub voices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub external_id: String,
    pub name: String,
    pub name_ru: Option<String>,
    pub name_ja: Option<String>,
    pub poster_url: Option<String>,
}

/// Насколько имя похоже на японское.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Japanese,
    /// Фамилия из одного иероглифа: бывает и японской («関 俊彦»), и китайской («林 沛笭»).
    Unclear,
    Foreign,
}

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '々')
}

fn origin(name_ja: Option<&str>) -> Origin {
    let Some(name) = name_ja.map(str::trim) else {
        return Origin::Foreign;
    };
    if name.contains(|c| matches!(c, '\u{3041}'..='\u{309f}')) {
        return Origin::Japanese;
    }
    let family = name.split_whitespace().next().unwrap_or_default();
    match family.chars().filter(|c| is_kanji(*c)).count() {
        // иностранца записывают катаканой по частям («ブライス・パーペンブルック»), одним словом — псевдоним («ケン»)
        0 if family == name
            && !name.is_empty()
            && name
                .chars()
                .all(|c| matches!(c, '\u{30a1}'..='\u{30fa}' | 'ー')) =>
        {
            Origin::Japanese
        }
        0 => Origin::Foreign,
        1 => Origin::Unclear,
        _ => Origin::Japanese,
    }
}

/// Имя читается по-японски: в личном имени три слога и больше, а сочетаний, которых в японском нет, нет и в фамилии. Китайские имена обычно короче
/// («Suwan», «Ming»), у остальных их выдаёт запись («Yikai Zhao»).
fn sounds_japanese(name: &str) -> bool {
    let name = name.to_lowercase();
    let given = name.split_whitespace().next().unwrap_or_default();
    let vowels = given
        .chars()
        .filter(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u'));
    vowels.count() >= 3
        && !name.contains(['l', 'q', 'v', 'x'])
        && ![
            "hua", "gua", "iao", "ian", "zh", "hs", "she", "yi", "we", "wu",
        ]
        .iter()
        .any(|s| name.contains(s))
        && !name.split_whitespace().any(|word| word.ends_with("ng"))
}

/// Японские исполнители из общего списка. Их бывает несколько: героя в детстве часто озвучивает другой человек. Японцы у источника стоят первыми,
/// поэтому неясное имя берём, если за ним есть явно японское, если оно звучит по-японски или если японских имён нет вовсе.
pub fn original_voices(people: Vec<Person>) -> Vec<Person> {
    let origins: Vec<Origin> = people
        .iter()
        .map(|p| origin(p.name_ja.as_deref()))
        .collect();
    let last_sure = origins.iter().rposition(|o| *o == Origin::Japanese);
    let first_unclear = origins.iter().position(|o| *o == Origin::Unclear);
    people
        .into_iter()
        .enumerate()
        .filter(|(i, p)| match origins[*i] {
            Origin::Japanese => true,
            Origin::Foreign => false,
            Origin::Unclear => {
                last_sure.map_or(first_unclear == Some(*i), |last| *i < last)
                    || sounds_japanese(&p.name)
            }
        })
        .map(|(_, p)| p)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Имена и порядок — из ответов Shikimori.
    fn chosen(people: &[(&str, &str)]) -> Vec<String> {
        let people = people
            .iter()
            .map(|(name, ja)| Person {
                external_id: (*name).into(),
                name: (*name).into(),
                name_ru: None,
                name_ja: (!ja.is_empty()).then(|| (*ja).into()),
                poster_url: None,
            })
            .collect();
        original_voices(people)
            .into_iter()
            .map(|p| p.name)
            .collect()
    }

    #[test]
    fn dubs_in_other_languages_are_left_out() {
        assert_eq!(
            chosen(&[
                ("Yuuki Kaji", "梶 裕貴"),
                ("Bryce Papenbrook", "ブライス・パーペンブルック"),
                ("Alessandro Campaiola", ""),
                ("Yeong Seon Kim", "김 영선"),
            ]),
            ["Yuuki Kaji"]
        );
        assert_eq!(
            chosen(&[
                ("Yui Ishikawa", "石川 由依"),
                ("Trina Nishimura", "トリーナ 西村")
            ]),
            ["Yui Ishikawa"]
        );
        // китайский дубляж записан иероглифами, как и японский
        assert_eq!(
            chosen(&[
                ("Kana Ichinose", "市ノ瀬 加那"),
                ("Pei-ling Lin", "林 沛笭"),
                ("Suwan Wan", "万 苏婉"),
            ]),
            ["Kana Ichinose"]
        );
        assert!(chosen(&[("John Novak", "ジョン・ノヴァク"), ("Mohad Sanou", "")]).is_empty());
    }

    #[test]
    fn a_hero_may_have_several_voices() {
        assert_eq!(
            chosen(&[
                ("Arisa Kiyoto", "清都 ありさ"),
                ("Chiaki Kobayashi", "小林 千晃"),
                ("Chuan Jin", "金 船"),
                ("Jordan Dash Cruz", "ジョーダン・ダッシュ・クルーズ"),
            ]),
            ["Arisa Kiyoto", "Chiaki Kobayashi"]
        );
    }

    #[test]
    fn a_short_family_name_does_not_hide_a_japanese_voice() {
        // единственный, между японскими и после них
        assert_eq!(
            chosen(&[("Romi Park", "朴 璐美"), ("Danny Ho", "何 志威")]),
            ["Romi Park"]
        );
        assert_eq!(
            chosen(&[("Jun Mori", "森 順"), ("Megumi Hayashibara", "林原 めぐみ")]),
            ["Jun Mori", "Megumi Hayashibara"]
        );
        assert_eq!(
            chosen(&[
                ("Junko Takeuchi", "竹内 順子"),
                ("Toshihiko Seki", "関 俊彦"),
                ("Xiaoning Chen", "陳 筱寧"),
            ]),
            ["Junko Takeuchi", "Toshihiko Seki"]
        );
        // длинное китайское имя выдаёт запись латиницей
        assert_eq!(
            chosen(&[("Rumi Hiiragi", "柊 瑠美"), ("Maggie Hsu", "許 淑嬪")]),
            ["Rumi Hiiragi"]
        );
        assert_eq!(
            chosen(&[
                ("Natsuki Hanae", "花江 夏樹"),
                ("Satomi Satou", "佐藤 聡美"),
                ("Yikai Zhao", "赵 益楷"),
                ("Dawei Shen", "沈 达威"),
            ]),
            ["Natsuki Hanae", "Satomi Satou"]
        );
        assert_eq!(chosen(&[("KENN", "ケン")]), ["KENN"]);
        assert_eq!(
            chosen(&[("Fairouz Ai", "ファイルーズあい")]),
            ["Fairouz Ai"]
        );
    }
}
