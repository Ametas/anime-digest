//! Системный контекст арены: образ маскота (`persona`), общие правила и профиль владельца по его дневнику. Модели оцениваются на тайтлах, которые владелец видел,
//! поэтому в контексте его оценки: по ним он сам проверит, попали ли рекомендации. Текст детерминирован (сортировка без случайности):
//! один и тот же префикс кэшируется у поставщика, а в БД сохраняется как есть.

use sqlx::{FromRow, PgPool};

use crate::{
    error::ApiError,
    services::{
        catalog::language::{self, RUSSIAN},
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

/// Слова профиля зрителя: по-русски для арены и русского сайта, по-английски для остальных.
struct Words {
    /// Просмотрено, смотрит, отложено, брошено.
    statuses: [&'static str; 4],
    rating: &'static str,
    head: &'static str,
    loved: &'static str,
    disliked: &'static str,
    scale: &'static str,
    seen: &'static str,
    /// Сколько записей не поместилось: `{n}`.
    more: &'static str,
    planned: &'static str,
    tail: &'static str,
}

const RU: Words = Words {
    statuses: ["просмотрено", "смотрит сейчас", "отложено", "брошено"],
    rating: "оценка",
    head: "Профиль зрителя (из его дневника).",
    loved: "Любимые жанры, судя по оценкам",
    disliked: "Жанры, которые не заходят",
    scale: "Шкала оценок своя: «хорошо» здесь — верхняя часть собственных оценок зрителя, а не абстрактные 7 из 10.",
    seen: "Уже смотрел или бросил (не предлагай):",
    more: "…и ещё {n} записей с самыми низкими оценками или без них.",
    planned: "В планах (ещё не смотрел):",
    tail: "Дневник может быть неполным: в нём то, что удалось вспомнить. Если сомневаешься, знакомо ли зрителю какое-то аниме, лучше спроси.",
};

const EN: Words = Words {
    statuses: ["completed", "watching now", "on hold", "dropped"],
    rating: "rated",
    head: "The viewer's profile (from their diary).",
    loved: "Favorite genres, judging by the ratings",
    disliked: "Genres that don't work for them",
    scale: "The rating scale is personal: \"good\" here means the upper part of the viewer's own ratings, not an abstract 7 out of 10.",
    seen: "Already watched or dropped (don't recommend):",
    more: "...and {n} more entries with the lowest ratings or none.",
    planned: "In their plans (not watched yet):",
    tail: "The diary may be incomplete: it holds what they managed to remember. If you doubt whether they know some anime, ask.",
};

impl Words {
    fn line(&self, s: &Seen) -> String {
        let year = s.year.map(|y| format!(" ({y})")).unwrap_or_default();
        let rating = s
            .rating
            .map(|r| format!(", {} {r}/10", self.rating))
            .unwrap_or_default();
        // «в планах» сюда не попадает: у него свой список
        let status = match s.status.as_str() {
            "completed" => 0,
            "watching" => 1,
            "on_hold" => 2,
            _ => 3,
        };
        format!("- {}{year} — {}{rating}", s.name, self.statuses[status])
    }

    /// Профиль вкуса словами: любимые и нелюбимые жанры по оценкам.
    fn taste(&self, profile: &TasteProfile, loved: &[String], disliked: &[String]) -> String {
        let mut out = String::new();
        for (title, names) in [(self.loved, loved), (self.disliked, disliked)] {
            if !names.is_empty() {
                out.push_str(&format!("{title}: {}.\n", names.join(", ")));
            }
        }
        if profile.scale.is_relative() {
            out.push_str(self.scale);
            out.push('\n');
        }
        out
    }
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
    let names = |v: Vec<&taste::GenreWeight>| -> Vec<String> {
        v.into_iter().map(|g| g.name.clone()).collect()
    };
    let mut loved = names(profile.loved_genres(GENRES));
    let mut disliked = names(profile.disliked_genres(GENRES / 2));
    language::genres(db, lang, loved.iter_mut().chain(&mut disliked).collect()).await?;
    let words = if lang == RUSSIAN { &RU } else { &EN };
    let mut profile_text = format!(
        "{}\n{}\n{}\n",
        words.head,
        words.taste(&profile, &loved, &disliked),
        words.seen
    );
    for s in &seen {
        profile_text.push_str(&words.line(s));
        profile_text.push('\n');
    }
    if total > seen.len() as i64 {
        let more = (total - seen.len() as i64).to_string();
        profile_text.push_str(&words.more.replace("{n}", &more));
        profile_text.push('\n');
    }
    if !planned.is_empty() {
        profile_text.push_str(&format!("\n{}\n", words.planned));
        for p in &planned {
            profile_text.push_str(&format!("- {p}\n"));
        }
    }
    profile_text.push_str(&format!("\n{}", words.tail));
    let (block, rules, cue) = if lang == RUSSIAN {
        (chat::block(persona), chat::rules(), chat::cue(persona))
    } else {
        use chat::english;
        (
            english::block(persona),
            english::rules(),
            english::cue(persona),
        )
    };
    Ok(vec![block, rules, profile_text, cue])
}
