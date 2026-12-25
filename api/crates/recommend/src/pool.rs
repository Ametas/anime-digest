//! Пул кандидатов подбора: выборка из каталога по жёстким фильтрам и счёт тайтлов, выпавших из-за отсутствия разметки. Условия «кто кандидат» живут в одном месте
//! (`base_filters!`), чтобы выборка и счёт не расходились.

use sqlx::PgPool;

use super::{
    filters::{Filters, MAX_CANDIDATES},
    order::Candidate,
    tag_filters,
};
use anime_core::{error::ApiError, vocab::VOCAB_VERSION};
use anime_providers::MediaType;

/// У манги вместо франшизы — слаг истории (`series_key`, у аниме пуст): из начатой истории остаются только соседние части
/// (продолжение и приквел, решает `rules`), а спин-оффы и ранобэ того же сюжета уходят.
/// Условия кандидата, общие у выборки и у счёта неразмеченных (тайтл — `t`; параметры `$1`–`$5`): видимость, ещё не смотрел, не скрыт кнопкой «Не интересно» (ни он, ни его франшиза), год, вид, жанры.
macro_rules! base_filters {
    ($media:literal) => {
        concat!(
            visible_media!("t", $media),
            "
           and not exists (select 1 from diary.entries e where e.user_id = $1 and e.title_id = t.id and e.status <> 'planned')
           and not exists (select 1 from diary.recommendation_dismissals d where d.user_id = $1 and (d.title_id = t.id or exists (
                select 1 from catalog.franchise_titles a join catalog.franchise_titles b on b.franchise_id = a.franchise_id
                where a.title_id = d.title_id and b.title_id = t.id)
                or exists (select 1 from catalog.titles x where x.id = d.title_id and x.series_key = t.series_key)))
           and (t.series_key is null or not exists (select 1 from diary.entries e join catalog.titles x on x.id = e.title_id
                where e.user_id = $1 and x.series_key = t.series_key and x.id <> t.id and e.status <> 'planned')
                or exists (select 1 from catalog.v_manga_sequels l join diary.entries e on e.title_id = l.title_id
                           where l.next_id = t.id and e.user_id = $1 and e.status <> 'planned')
                or exists (select 1 from catalog.v_manga_sequels l join diary.entries e on e.title_id = l.next_id
                           where l.title_id = t.id and e.user_id = $1 and e.status <> 'planned'))
           and ($2::int is null or extract(year from t.aired_on) >= $2)
           and ($3::int is null or extract(year from t.aired_on) <= $3)
           and (cardinality($4::text[]) = 0 or t.kind = any($4))
           and (cardinality($5::bigint[]) = 0 or
                (select count(distinct x.genre_id) from catalog.title_genres x where x.title_id = t.id and x.genre_id = any($5)) = cardinality($5))"
        )
    };
}

/// Колонки кандидата и таблицы под них, до `where` (тайтл — `t`); `$vocab` — номер параметра с версией словаря тегов. Общие у пула и у скрытых тайтлов.
macro_rules! candidate_select {
    ($vocab:literal) => {
        concat!(
            "select t.id, t.score::float8 as score, t.members,
                coalesce(array_agg(g.id order by g.id) filter (where g.id is not null), '{}') as genre_ids,
                coalesce(array_agg(g.name_ru order by g.id) filter (where g.id is not null), '{}') as genre_names,
                coalesce((select array_agg(c.tag order by c.tag) from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = ", $vocab, "), '{}') as tag_keys,
                coalesce((select array_agg(c.level order by c.tag) from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = ", $vocab, "), '{}') as tag_levels,
                ", story_of!("t"), " as franchise
         from catalog.titles t
         left join catalog.title_genres tg on tg.title_id = t.id
         left join catalog.genres g on g.id = tg.genre_id and not g.is_adult
         where "
        )
    };
}

pub async fn candidates(
    db: &PgPool,
    user_id: i64,
    f: &Filters,
) -> Result<Vec<Candidate>, ApiError> {
    let (level_tags, level_min, level_max) = f.tags.level_arrays();
    Ok(sqlx::query_as(concat!(
        candidate_select!("$12"),
        base_filters!("$13"),
        tag_filters::tag_sql!(),
        "
         group by t.id
         order by case when t.media_type = 'manga' then t.members end desc nulls last, t.score desc nulls last, t.members desc, t.id
         limit $6"
    ))
    .bind(user_id)
    .bind(f.year_from)
    .bind(f.year_to)
    .bind(&f.kinds)
    .bind(&f.genres)
    .bind(MAX_CANDIDATES + 1)
    .bind(&f.tags.with)
    .bind(&f.tags.without)
    .bind(&level_tags)
    .bind(&level_min)
    .bind(&level_max)
    .bind(VOCAB_VERSION)
    .bind(f.media.as_str())
    .fetch_all(db)
    .await?)
}

/// Сколько тайтлов подошло бы под остальные фильтры, но не показано, потому что без тегов фильтр по ним не применить.
pub async fn untagged_hidden(db: &PgPool, user_id: i64, f: &Filters) -> Result<i64, ApiError> {
    Ok(sqlx::query_scalar(concat!(
        "select count(*) from catalog.titles t where ",
        base_filters!("$7"),
        " and not exists (select 1 from catalog.current_title_tags c where c.title_id = t.id and c.vocab_version = $6)"
    ))
    .bind(user_id)
    .bind(f.year_from)
    .bind(f.year_to)
    .bind(&f.kinds)
    .bind(&f.genres)
    .bind(VOCAB_VERSION)
    .bind(f.media.as_str())
    .fetch_one(db)
    .await?)
}

/// Тайтлы раздела, скрытые пользователем кнопкой «Не интересно»: их признаки нужны, чтобы похожее опускалось в выдаче.
pub async fn dismissed(
    db: &PgPool,
    user_id: i64,
    media: MediaType,
) -> Result<Vec<Candidate>, ApiError> {
    Ok(sqlx::query_as(concat!(
        candidate_select!("$2"),
        "t.media_type = $3 and t.id in (select title_id from diary.recommendation_dismissals where user_id = $1) group by t.id"
    ))
    .bind(user_id)
    .bind(VOCAB_VERSION)
    .bind(media.as_str())
    .fetch_all(db)
    .await?)
}

/// Кандидаты для офлайн-оценки: видимые тайтлы каталога, по франшизе — только голова (самый ранний по дате выхода, затем по id); тайтл без франшизы — сам себе голова.
/// Кандидаты с тегами словаря заданной версии; `only_tagged_in` оставляет только тайтлы, размеченные боевым прогоном этой версии (сравнение словарей на одной выборке).
pub async fn catalog_heads(
    db: &PgPool,
    vocab: &str,
    only_tagged_in: Option<&str>,
) -> Result<Vec<Candidate>, ApiError> {
    Ok(sqlx::query_as(concat!(
        candidate_select!("$1"),
        visible!("t"),
        " and ",
        franchise_head!("t"),
        " and ($2::text is null or ",
        tagged_in!("t", "$2"),
        ")
          group by t.id"
    ))
    .bind(vocab)
    .bind(only_tagged_in)
    .fetch_all(db)
    .await?)
}

/// Распределение числа участников по видимому каталогу раздела: из него берётся перцентиль популярности тайтла (`Candidate::popularity`).
pub struct Popularity {
    sorted: Vec<i32>,
}

impl Popularity {
    pub async fn load(db: &PgPool, media: MediaType) -> Result<Self, ApiError> {
        let sorted: Vec<i32> = sqlx::query_scalar(concat!(
            "select t.members from catalog.titles t where ",
            visible_media!("t", "$1"),
            " order by t.members"
        ))
        .bind(media.as_str())
        .fetch_all(db)
        .await?;
        Ok(Popularity { sorted })
    }

    /// Перцентиль 0…1: доля каталога с меньшим числом участников, у равных — середина (пустой каталог — 0,5).
    pub fn percentile(&self, members: i32) -> f64 {
        let n = self.sorted.len();
        if n == 0 {
            return 0.5;
        }
        let less = self.sorted.partition_point(|m| *m < members);
        let at_most = self.sorted.partition_point(|m| *m <= members);
        (less + at_most) as f64 / 2.0 / n as f64
    }

    pub fn apply(&self, candidates: &mut [Candidate]) {
        for c in candidates {
            c.popularity = self.percentile(c.members);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popularity_percentile_is_the_share_of_the_catalog_with_fewer_members() {
        let p = Popularity {
            sorted: vec![10, 20, 20, 40],
        };
        assert_eq!(p.percentile(5), 0.0);
        assert!((p.percentile(10) - 0.125).abs() < 1e-9);
        assert!(
            (p.percentile(20) - 0.5).abs() < 1e-9,
            "равные делят середину"
        );
        assert!(p.percentile(40) > p.percentile(20));
        assert!(p.percentile(1000) <= 1.0);
        assert_eq!(Popularity { sorted: vec![] }.percentile(7), 0.5);
    }
}
