//! Частоты признаков каталога из базы.

use super::*;

/// Сколько видимых тайтлов каталога несёт каждый признак и сколько видимых тайтлов всего. Жанр и тег об одном понятии (см. `canonical_genre`) считаются одним
/// признаком; число берётся наибольшее из двух (точное объединение неизвестно).
pub async fn load_df(db: &PgPool) -> Result<(HashMap<String, i64>, i64), ApiError> {
    load_df_in(db, MediaType::Anime, VOCAB_VERSION, None).await
}

/// То же для словаря заданной версии; `only_tagged_in` сужает каталог до тайтлов, размеченных боевым прогоном этой версии (пилот на выборке: частоты считаются по ней,
/// иначе редкость признаков завышена).
pub async fn load_df_in(
    db: &PgPool,
    media: MediaType,
    vocab: &str,
    only_tagged_in: Option<&str>,
) -> Result<(HashMap<String, i64>, i64), ApiError> {
    let total: i64 = sqlx::query_scalar(concat!(
        "select count(*) from catalog.titles t where ",
        visible_media!("t", "$2"),
        " and ($1::text is null or ",
        tagged_in!("t", "$1"),
        ")"
    ))
    .bind(only_tagged_in)
    .bind(media.as_str())
    .fetch_one(db)
    .await?;
    let genres: Vec<(i64, String, i64)> = sqlx::query_as(concat!(
        "select tg.genre_id, g.name_ru, count(*) from catalog.title_genres tg join catalog.genres g on g.id = tg.genre_id and not g.is_adult
         join catalog.titles t on t.id = tg.title_id where ",
        visible_media!("t", "$2"),
        " and ($1::text is null or ",
        tagged_in!("t", "$1"),
        ") group by tg.genre_id, g.name_ru"
    ))
    .bind(only_tagged_in)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let tags: Vec<(String, Option<i16>, i64)> = sqlx::query_as(concat!(
        "select c.tag, c.level, count(*) from catalog.current_title_tags c join catalog.titles t on t.id = c.title_id
         where c.vocab_version = $1 and ",
        visible_media!("t", "$3"),
        " and ($2::text is null or ",
        tagged_in!("t", "$2"),
        ") group by c.tag, c.level"
    ))
    .bind(vocab)
    .bind(only_tagged_in)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let mut df: HashMap<String, i64> = HashMap::new();
    for (id, name, n) in genres {
        let slot = df.entry(genre_feature(id, &name)).or_default();
        *slot = (*slot).max(n);
    }
    for (tag, level, n) in tags {
        let slot = df.entry(feature_key(&tag, level)).or_default();
        *slot = (*slot).max(n);
        // порядковый признак: сколько тайтлов с этим точным уровнем (по нему считается редкость уровня в векторе сходства)
        if let Some(l) = level {
            *df.entry(vocab::level_feature(&tag, l)).or_default() += n;
        }
    }
    Ok((df, total))
}

/// Пространство признаков по текущему каталогу раздела.
pub async fn load_space(db: &PgPool, media: MediaType) -> Result<Space, ApiError> {
    let (df, total) = load_df_in(db, media, VOCAB_VERSION, None).await?;
    Ok(Space::from_df(df, total))
}

/// Пространство признаков для словаря заданной версии (см. [`load_df_in`]).
pub async fn load_space_in(
    db: &PgPool,
    vocab: &'static str,
    only_tagged_in: Option<&str>,
) -> Result<Space, ApiError> {
    let (df, total) = load_df_in(db, MediaType::Anime, vocab, only_tagged_in).await?;
    Ok(Space::from_df(df, total).with_vocab(vocab))
}
