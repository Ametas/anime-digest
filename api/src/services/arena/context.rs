//! Системный контекст арены: роль «друга-знатока» и профиль владельца по его дневнику. Модели оцениваются на тайтлах, которые владелец видел,
//! поэтому в контексте его оценки: по ним он сам проверит, попали ли рекомендации. Текст детерминирован (сортировка без случайности):
//! один и тот же префикс кэшируется у поставщика, а в БД сохраняется как есть.

use sqlx::{FromRow, PgPool};

use crate::{
    error::ApiError,
    services::recommend::taste::{self, TasteProfile},
};

/// Сколько записей дневника с оценкой или статусом «смотрел» кладём в контекст (остальное — счётчиком).
const SEEN_LIMIT: i64 = 250;
/// Сколько названий из «в планах».
const PLANNED_LIMIT: i64 = 60;
const GENRES: usize = 8;

/// Разделитель блоков системной части в сохранённом тексте: блоки кэшируются у поставщика по отдельности.
pub const BLOCK_SEPARATOR: &str = "\n\n=====\n\n";

const PERSONA: &str = "Ты — друг-знаток аниме. Тебя просят посоветовать, что посмотреть. Отвечай по-русски, живо и по делу, как человек, \
который сам всё это смотрел: говори про рисовку, атмосферу, темп, а не только про жанр. Опирайся на профиль зрителя ниже: его оценки по его \
личной шкале важнее общих рейтингов. Никогда не советуй то, что есть в его списке «уже смотрел» или «брошено»; «в планах» можно, с пометкой. \
Не выдумывай тайтлы: если не уверен, что аниме существует или чем оно кончается, так и скажи. Если подходящее закончилось, скажи об этом честно, \
не растягивай список. Формат ответа без разметки markdown, только обычный текст: первая строка — коротко, что ты понял из запроса; дальше \
нумерованный список (1., 2., …), у каждого пункта: название и в скобках оригинальное название и год; одно-два предложения о сюжете без спойлеров; \
абзац «Почему подходит:», где честно сказано, что совпало с запросом и чем тайтл отличается от него. Первым ставь самое точное совпадение.";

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
        out.push_str(&format!(
            "Жанры, которые ему нравятся по его оценкам: {loved}.\n"
        ));
    }
    if !disliked.is_empty() {
        out.push_str(&format!("Жанры, которые ему не заходят: {disliked}.\n"));
    }
    if profile.scale.is_relative() {
        out.push_str("Оценки он ставит по своей шкале: «хорошо» у него — верхняя часть его собственных оценок, а не абстрактные 7 из 10.\n");
    }
    out
}

/// Блоки системной части: роль и профиль владельца.
pub async fn build(db: &PgPool, owner_id: i64) -> Result<Vec<String>, ApiError> {
    let profile = taste::load(db, owner_id).await?;
    let seen: Vec<Seen> = sqlx::query_as(
        "select coalesce(t.name_ru, t.name_orig) as name, extract(year from t.aired_on)::int as year, e.status, e.rating
         from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.status <> 'planned'
         order by e.rating desc nulls last, (e.status = 'completed') desc, e.status, e.title_id
         limit $2",
    )
    .bind(owner_id)
    .bind(SEEN_LIMIT)
    .fetch_all(db)
    .await?;
    let total: i64 = sqlx::query_scalar(
        "select count(*) from diary.entries where user_id = $1 and status <> 'planned'",
    )
    .bind(owner_id)
    .fetch_one(db)
    .await?;
    let planned: Vec<String> = sqlx::query_scalar(
        "select coalesce(t.name_ru, t.name_orig) from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and e.status = 'planned' order by e.title_id limit $2",
    )
    .bind(owner_id)
    .bind(PLANNED_LIMIT)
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
    profile_text.push_str("\nДневник может быть неполным: он добавляет в него то, что вспомнил. Если сомневаешься, смотрел ли он тайтл, лучше спроси.");
    Ok(vec![PERSONA.to_string(), profile_text])
}
