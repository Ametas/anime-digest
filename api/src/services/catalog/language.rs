//! Каталог на языке человека (`docs/i18n-design.md`): названия, описания и жанры. По-русски данные лежат в самих тайтлах, на других языках — в
//! `catalog.title_texts` и `catalog.title_names`. Текста на нужном языке нет — русский вместо него не подставляем: у названия остаётся оригинал
//! латиницей, у описания — пусто.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::brief::TitleBrief;

pub const RUSSIAN: &str = "ru";

/// Язык открытых страниц.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ru,
    En,
}

impl Lang {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ru => RUSSIAN,
            Self::En => "en",
        }
    }

    /// «Никто» с этим языком: им подписаны запросы открытых страниц, поэтому карточки, поиск и расписание для них строит тот же код, что и для
    /// вошедших. Таких номеров в `hub.users` нет: там они положительные.
    pub fn guest(self) -> i64 {
        match self {
            Self::Ru => 0,
            Self::En => -1,
        }
    }

    /// Язык человека, которого нет в базе.
    pub fn of_guest(user_id: i64) -> Self {
        if user_id == Self::En.guest() {
            Self::En
        } else {
            Self::Ru
        }
    }

    /// Язык по коду профиля: всё, кроме русского, читает английские тексты открытых ручек.
    pub fn of_code(code: &str) -> Self {
        if code == RUSSIAN { Self::Ru } else { Self::En }
    }
}

/// Язык профиля, а у гостя — язык страницы.
pub async fn of_user(db: &PgPool, user_id: i64) -> Result<String, sqlx::Error> {
    let found: Option<String> = sqlx::query_scalar("select language from hub.users where id = $1")
        .bind(user_id)
        .fetch_optional(db)
        .await?;
    Ok(found.unwrap_or_else(|| Lang::of_guest(user_id).as_str().into()))
}

/// Тексты тайтла на языке, кроме русского.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Texts {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    /// Чей текст описания.
    pub credit: Option<String>,
}

/// Тексты тайтлов; для русского пусто — он уже в самих тайтлах.
pub async fn texts(
    db: &PgPool,
    lang: &str,
    ids: &[i64],
) -> Result<HashMap<i64, Texts>, sqlx::Error> {
    if lang == RUSSIAN || ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<Texts> = sqlx::query_as(concat!(
        "select t.id, ",
        title_name!("t", "$2"),
        " as name, d.description, d.credit
         from catalog.titles t left join catalog.title_texts d on d.title_id = t.id and d.lang = $2
         where t.id = any($1)"
    ))
    .bind(ids)
    .bind(lang)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|t| (t.id, t)).collect())
}

/// Названия кратких карточек.
pub async fn briefs(
    db: &PgPool,
    lang: &str,
    items: Vec<&mut TitleBrief>,
) -> Result<(), sqlx::Error> {
    let ids: Vec<i64> = items.iter().map(|b| b.id).collect();
    let known = texts(db, lang, &ids).await?;
    for b in items {
        if let Some(t) = known.get(&b.id) {
            b.name.clone_from(&t.name);
        }
    }
    Ok(())
}

/// То же по языку профиля: для списков, где выбор источника данных не применяется.
pub async fn briefs_for(
    db: &PgPool,
    user_id: i64,
    items: Vec<&mut TitleBrief>,
) -> Result<(), sqlx::Error> {
    if items.is_empty() {
        return Ok(());
    }
    let lang = of_user(db, user_id).await?;
    briefs(db, &lang, items).await
}

/// Жанры по русскому названию: так они приходят из запросов. Перевода в базе нет — берём английский код (`slice_of_life` → «Slice of life»).
pub async fn genres(db: &PgPool, lang: &str, names: Vec<&mut String>) -> Result<(), sqlx::Error> {
    if lang == RUSSIAN || names.is_empty() {
        return Ok(());
    }
    let asked: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
    let rows: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "select name_ru, nullif(name_en, ''), code from catalog.genres where name_ru = any($1)",
    )
    .bind(&asked)
    .fetch_all(db)
    .await?;
    let known: HashMap<String, String> = rows
        .into_iter()
        .filter_map(|(ru, en, code)| Some((ru, en.or_else(|| code.map(|c| from_code(&c)))?)))
        .collect();
    for n in names {
        if let Some(name) = known.get(n.as_str()) {
            n.clone_from(name);
        }
    }
    Ok(())
}

/// Названия тайтлов, которые пришли строкой, без номера («похоже на …» у советов): ищем по русскому.
pub async fn title_names(
    db: &PgPool,
    lang: &str,
    names: Vec<&mut String>,
) -> Result<(), sqlx::Error> {
    if lang == RUSSIAN || names.is_empty() {
        return Ok(());
    }
    let asked: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
    let known: HashMap<String, String> = sqlx::query_as::<_, (String, String)>(concat!(
        "select t.name_ru, ",
        title_name!("t", "$2"),
        " from catalog.titles t where t.name_ru = any($1)"
    ))
    .bind(&asked)
    .bind(lang)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    for n in names {
        if let Some(name) = known.get(n.as_str()) {
            n.clone_from(name);
        }
    }
    Ok(())
}

fn from_code(code: &str) -> String {
    let words = code.replace(['_', '-'], " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_genre_code_becomes_words() {
        assert_eq!(from_code("slice_of_life"), "Slice of life");
        assert_eq!(from_code("isekai"), "Isekai");
        assert_eq!(from_code(""), "");
    }
}
