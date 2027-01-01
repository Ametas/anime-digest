//! Команды дневника (`docs/voice-commands.md`): фраза → намерения и тайтлы. Здесь разбор грамматикой (`anime_commands`) встречается с каталогом.
//! Ничего не записывает: ни записей, ни событий, ни самой фразы в журналах.

pub mod choose;
pub mod find;
mod seasons;

use anime_commands::{Lang, Mention, Name, Parsed, Span, parse};
use sqlx::PgPool;

use crate::error::ApiError;
use find::{Finder, Target};

/// Разобранная фраза с найденными тайтлами.
#[derive(Debug)]
pub struct Understood {
    /// Упоминания, отмены и непонятые фрагменты. `targets` идут в порядке `parsed.mentions`.
    pub parsed: Parsed,
    pub targets: Vec<Targets>,
}

/// Тайтлы одного упоминания.
#[derive(Debug)]
pub enum Targets {
    /// Название не сказано: намерение относится к активной строке.
    Unnamed,
    Found(Vec<Target>),
    /// Кончился запас поисков: просим разбить команду.
    TooMany,
}

/// Понять фразу. Если команда забрала часть известного названия («Второй сезон любви»), фраза разбирается второй раз уже с ним.
pub async fn understand(
    db: &PgPool,
    user_id: i64,
    text: &str,
    lang: Lang,
) -> Result<Understood, ApiError> {
    let mut finder = Finder::new(db, user_id).await?;
    let first = parse(text, lang, &[]);
    let targets = targets(&mut finder, &first.mentions).await?;
    let titles = swallowed(&mut finder, &first).await?;
    if titles.is_empty() {
        return Ok(Understood {
            parsed: first,
            targets,
        });
    }
    let parsed = parse(text, lang, &titles);
    let targets = self::targets(&mut finder, &parsed.mentions).await?;
    Ok(Understood { parsed, targets })
}

async fn targets(finder: &mut Finder<'_>, mentions: &[Mention]) -> Result<Vec<Targets>, ApiError> {
    let mut out = Vec::with_capacity(mentions.len());
    for mention in mentions {
        out.push(finder.mention(mention).await?);
    }
    Ok(out)
}

fn overlap(a: Span, b: Span) -> bool {
    a.start < b.end && b.start < a.end
}

/// Полные названия, внутри которых разбор нашёл слова команды. Самые длинные, без пересечений.
async fn swallowed(finder: &mut Finder<'_>, parsed: &Parsed) -> Result<Vec<Span>, ApiError> {
    let mut wider: Vec<&Name> = parsed.wider.iter().collect();
    wider.sort_by_key(|n| std::cmp::Reverse(n.span.end - n.span.start));
    let mut found: Vec<Span> = Vec::new();
    for name in wider {
        if found.iter().any(|s| overlap(*s, name.span)) {
            continue;
        }
        // непонятый кусок ещё не искали: «Read or Die» целиком принят за чтение манги
        if parsed.unparsed.iter().any(|u| overlap(u.span, name.span)) {
            finder.look(&name.text).await?;
        }
        if finder.knows(&name.text) {
            found.push(name.span);
        }
    }
    Ok(found)
}
