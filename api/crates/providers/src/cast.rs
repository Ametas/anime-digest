//! Состав тайтла: кто кого озвучил именно в нём. Источник состава и источник персонажей разные, общих номеров у них нет, поэтому сверяем по именам.

/// Строка состава.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastMember {
    /// По-японски, как и имя человека.
    pub character: String,
    pub person: String,
    pub person_en: Option<String>,
}

/// Сэйю, которого мы знаем у персонажа.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownVoice {
    pub id: i64,
    /// Имя латиницей.
    pub name: String,
    pub name_ja: Option<String>,
}

/// Имя без пробелов, точек и регистра: «志摩 リン» и «志摩リン», «ゴン=フリークス» и «ゴン・フリークス» — одно и то же.
fn key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Латиницей у источников разный порядок слов и разная запись долгих гласных: «Kaji, Yuuki» и «Yuki Kaji».
fn latin_key(name: &str) -> String {
    let name = name
        .to_lowercase()
        .replace("ou", "o")
        .replace("oo", "o")
        .replace("uu", "u");
    let mut words: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    words.sort_unstable();
    words.join(" ")
}

fn same_person(member: &CastMember, voice: &KnownVoice) -> bool {
    let japanese = voice.name_ja.as_deref().map(key);
    if japanese.is_some_and(|n| !n.is_empty() && n == key(&member.person)) {
        return true;
    }
    member
        .person_en
        .as_deref()
        .map(latin_key)
        .is_some_and(|n| !n.is_empty() && n == latin_key(&voice.name))
}

/// Имя в составе бывает короче полного («アーニャ» и «アーニャ・フォージャー»).
fn same_character(member: &CastMember, name: &str) -> bool {
    let (a, b) = (key(&member.character), key(name));
    let long = |s: &str| s.chars().count() >= 2;
    a == b && !a.is_empty() || long(&a) && long(&b) && (a.contains(&b) || b.contains(&a))
}

/// Кто из известных голосов персонажа озвучил его в этом составе. Сначала смотрим строки самого персонажа; его имя записано иначе — любую роль
/// в этом тайтле. Пусто — состав не помог, и судить по нему нельзя.
pub fn voices_in(cast: &[CastMember], character: Option<&str>, known: &[KnownVoice]) -> Vec<i64> {
    let among = |rows: &[&CastMember]| -> Vec<i64> {
        known
            .iter()
            .filter(|v| rows.iter().any(|m| same_person(m, v)))
            .map(|v| v.id)
            .collect()
    };
    let own: Vec<&CastMember> = cast
        .iter()
        .filter(|m| character.is_some_and(|name| same_character(m, name)))
        .collect();
    let found = among(&own);
    if !found.is_empty() {
        return found;
    }
    among(&cast.iter().collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(character: &str, person: &str, en: &str) -> CastMember {
        CastMember {
            character: character.into(),
            person: person.into(),
            person_en: (!en.is_empty()).then(|| en.into()),
        }
    }

    fn voice(id: i64, name: &str, ja: &str) -> KnownVoice {
        KnownVoice {
            id,
            name: name.into(),
            name_ja: (!ja.is_empty()).then(|| ja.into()),
        }
    }

    #[test]
    fn a_remake_keeps_only_its_own_voice() {
        let cast = [
            member("ゴン=フリークス", "潘めぐみ", "Han, Megumi"),
            member("キルア=ゾルディック", "伊瀬茉莉也", "Ise, Mariya"),
            // голос Курапики из старой версии здесь озвучил другого
            member("ゲンスルー", "甲斐田ゆき", ""),
            member("クラピカ", "沢城みゆき", ""),
        ];
        let gon = [
            voice(1, "Junko Takeuchi", "竹内 順子"),
            voice(2, "Megumi Han", "潘 めぐみ"),
        ];
        assert_eq!(voices_in(&cast, Some("ゴン＝フリークス"), &gon), [2]);
        let kurapika = [
            voice(3, "Yuki Kaida", "甲斐田 ゆき"),
            voice(4, "Miyuki Sawashiro", "沢城 みゆき"),
        ];
        assert_eq!(voices_in(&cast, Some("クラピカ"), &kurapika), [4]);
        // имя персонажа записано иначе: остаются все, кто вообще есть в составе
        assert_eq!(voices_in(&cast, Some("Kurapika"), &kurapika), [3, 4]);
        assert_eq!(voices_in(&cast, None, &gon), [2]);
    }

    #[test]
    fn a_person_is_recognised_by_the_latin_name_too() {
        // 髙 и 高 — разные знаки одной фамилии
        let cast = [member("レン", "髙橋 李依", "Takahashi, Rie")];
        let known = [
            voice(1, "Rie Takahashi", "高橋 李依"),
            voice(2, "Other One", ""),
        ];
        assert_eq!(voices_in(&cast, Some("レン"), &known), [1]);
        let long = [member("レン", "?", "Kaji, Yuki")];
        assert_eq!(
            voices_in(&long, Some("レン"), &[voice(5, "Yuuki Kaji", "梶 裕貴")]),
            [5]
        );
    }

    #[test]
    fn an_unhelpful_cast_says_nothing() {
        let known = [voice(1, "Yuuki Kaji", "梶 裕貴"), voice(2, "No Name", "")];
        assert!(voices_in(&[], Some("エレン"), &known).is_empty());
        assert!(voices_in(&[member("エレン", "別人", "")], Some("エレン"), &known).is_empty());
    }
}
