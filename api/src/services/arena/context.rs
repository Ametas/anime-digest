//! Системный контекст арены: образ маскота (`persona`), общие правила и профиль владельца по его дневнику. Модели оцениваются на тайтлах, которые владелец видел,
//! поэтому в контексте его оценки: по ним он сам проверит, попали ли рекомендации. Текст детерминирован (сортировка без случайности):
//! один и тот же префикс кэшируется у поставщика, а в БД сохраняется как есть.

use sqlx::{FromRow, PgPool};

use crate::{
    error::ApiError,
    services::{
        catalog::language::RUSSIAN,
        recommend::taste::{self, TasteProfile},
    },
};
use anime_mascots::{Mascot, chat};

/// Сколько записей дневника с оценкой или статусом «смотрел» кладём в контекст (остальное — счётчиком).
const SEEN_LIMIT: i64 = 250;
/// Сколько названий из «в планах».
const PLANNED_LIMIT: i64 = 60;
const GENRES: usize = 8;

/// Разделитель блоков системной части в сохранённом тексте: блоки кэшируются у поставщика по отдельности.
pub const BLOCK_SEPARATOR: &str = "\n\n=====\n\n";

#[derive(FromRow)]
struct Seen {
    name: String,
    year: Option<i32>,
    status: String,
    rating: Option<i16>,
}

fn status_ru(status: &str) -> &'static str {
    match status {
        "completed" => "просмотрено",
        "watching" => "смотрит сейчас",
        "on_hold" => "отложено",
        "dropped" => "брошено",
        _ => "в планах",
    }
}

fn line(s: &Seen) -> String {
    let year = s.year.map(|y| format!(" ({y})")).unwrap_or_default();
    let rating = s
        .rating
        .map(|r| format!(", оценка {r}/10"))
        .unwrap_or_default();
    format!("- {}{year} — {}{rating}", s.name, status_ru(&s.status))
}

/// Профиль вкуса словами: любимые и нелюбимые жанры по его оценкам.
fn taste_text(profile: &TasteProfile) -> String {
    let names = |v: Vec<&taste::GenreWeight>| {
        v.iter()
            .map(|g| g.name.clone())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let loved = names(profile.loved_genres(GENRES));
    let disliked = names(profile.disliked_genres(GENRES / 2));
    let mut out = String::new();
    if !loved.is_empty() {
        out.push_str(&format!("Любимые жанры, судя по оценкам: {loved}.\n"));
    }
    if !disliked.is_empty() {
        out.push_str(&format!("Жанры, которые не заходят: {disliked}.\n"));
    }
    if profile.scale.is_relative() {
        out.push_str("Шкала оценок своя: «хорошо» здесь — верхняя часть собственных оценок зрителя, а не абстрактные 7 из 10.\n");
    }
    out
}

/// Блоки системной части: образ, общие правила, профиль владельца и напоминание о роли. Точка кэша стоит на последнем блоке.
/// `lang` — на каком языке названия и ответ: у арены русский, у чата язык сайта.
pub async fn build(
    db: &PgPool,
    owner_id: i64,
    persona: Mascot,
    lang: &str,
) -> Result<Vec<String>, ApiError> {
    let profile = taste::load(db, owner_id).await?;
    let seen: Vec<Seen> = sqlx::query_as(concat!(
        "select ",
        title_name!("t", "$3"),
        " as name, extract(year from t.aired_on)::int as year, e.status, e.rating
         from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.status <> 'planned' and ",
        visible!("t"),
        " order by e.rating desc nulls last, (e.status = 'completed') desc, e.status, e.title_id
         limit $2"
    ))
    .bind(owner_id)
    .bind(SEEN_LIMIT)
    .bind(lang)
    .fetch_all(db)
    .await?;
    let total: i64 = sqlx::query_scalar(concat!(
        "select count(*) from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.status <> 'planned' and ",
        visible!("t")
    ))
    .bind(owner_id)
    .fetch_one(db)
    .await?;
    let planned: Vec<String> = sqlx::query_scalar(concat!(
        "select ",
        title_name!("t", "$3"),
        " from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.status = 'planned' and ",
        visible!("t"),
        " order by e.title_id limit $2"
    ))
    .bind(owner_id)
    .bind(PLANNED_LIMIT)
    .bind(lang)
    .fetch_all(db)
    .await?;
    let mut profile_text = String::from("Профиль зрителя (из его дневника).\n");
    profile_text.push_str(&taste_text(&profile));
    profile_text.push_str("\nУже смотрел или бросил (не предлагай):\n");
    for s in &seen {
        profile_text.push_str(&line(s));
        profile_text.push('\n');
    }
    if total > seen.len() as i64 {
        profile_text.push_str(&format!(
            "…и ещё {} записей с самыми низкими оценками или без них.\n",
            total - seen.len() as i64
        ));
    }
    if !planned.is_empty() {
        profile_text.push_str("\nВ планах (ещё не смотрел):\n");
        for p in &planned {
            profile_text.push_str(&format!("- {p}\n"));
        }
    }
    profile_text.push_str("\nДневник может быть неполным: в нём то, что удалось вспомнить. Если сомневаешься, знакомо ли зрителю какое-то аниме, лучше спроси.");
    let cue = if lang == RUSSIAN {
        chat::cue(persona)
    } else {
        format!("{}\n\n{}", chat::cue(persona), chat::in_english(persona))
    };
    Ok(vec![chat::block(persona), chat::rules(), profile_text, cue])
}
