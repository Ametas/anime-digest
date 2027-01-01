use super::*;

/// Счётчики записей пользователя по статусам (только видимые тайтлы). Тот же счёт видит друг на вкладках дневника.
pub async fn status_counts(
    db: &PgPool,
    user_id: i64,
    media: MediaType,
) -> Result<StatusCounts, ApiError> {
    let rows: Vec<(Status, i64)> = sqlx::query_as(concat!(
        "select e.status, count(*) from diary.entries e join catalog.titles t on t.id = e.title_id
         where e.user_id = $1 and ",
        visible_media!("t", "$2"),
        " group by e.status"
    ))
    .bind(user_id)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let count = |s: Status| rows.iter().find(|(st, _)| *st == s).map_or(0, |(_, n)| *n);
    Ok(StatusCounts {
        planned: count(Status::Planned),
        watching: count(Status::Watching),
        completed: count(Status::Completed),
        on_hold: count(Status::OnHold),
        dropped: count(Status::Dropped),
    })
}

/// Счётчики и лимит раздела.
pub async fn summary(db: &PgPool, user_id: i64, media: MediaType) -> Result<Summary, ApiError> {
    let counts = status_counts(db, user_id, media).await?;
    // строки списка по франшизам: у франшизы свой идентификатор группы, у записи вне франшизы — отрицательный id тайтла
    let grouped_rows: Vec<(Status, i64)> = sqlx::query_as(concat!(
        "select e.status, count(distinct coalesce(ft.franchise_id, -e.title_id))
         from diary.entries e join catalog.titles t on t.id = e.title_id
         left join catalog.franchise_titles ft on ft.title_id = e.title_id
         where e.user_id = $1 and ",
        visible_media!("t", "$2"),
        " group by e.status"
    ))
    .bind(user_id)
    .bind(media.as_str())
    .fetch_all(db)
    .await?;
    let grouped_total: i64 = sqlx::query_scalar(concat!(
        "select count(distinct coalesce(ft.franchise_id, -e.title_id))
         from diary.entries e join catalog.titles t on t.id = e.title_id
         left join catalog.franchise_titles ft on ft.title_id = e.title_id
         where e.user_id = $1 and ",
        visible_media!("t", "$2")
    ))
    .bind(user_id)
    .bind(media.as_str())
    .fetch_one(db)
    .await?;
    let gcount = |s: Status| {
        grouped_rows
            .iter()
            .find(|(st, _)| *st == s)
            .map_or(0, |(_, n)| *n)
    };
    let grouped = StatusCounts {
        planned: gcount(Status::Planned),
        watching: gcount(Status::Watching),
        completed: gcount(Status::Completed),
        on_hold: gcount(Status::OnHold),
        dropped: gcount(Status::Dropped),
    };
    let feature = entitlements::feature(db, user_id, entries_feature(media)).await?;
    let (limit, used) = match feature {
        Some(f) if f.enabled => (f.limit, f.used.unwrap_or(0)),
        _ => (Some(0), 0),
    };
    Ok(Summary {
        total: counts.total(),
        grouped,
        grouped_total,
        counts,
        limit,
        used,
        remaining: limit.map(|l| (l - used).max(0)),
    })
}

/// Записи пользователя по списку тайтлов (видимые), в порядке `title_ids`. Для группированного списка.
pub(in super::super) async fn entries_by_titles(
    db: &PgPool,
    user_id: i64,
    title_ids: &[i64],
) -> Result<Vec<Entry>, ApiError> {
    let rows: Vec<EntryRow> = sqlx::query_as(concat!(
        entry_select!(""),
        " where e.user_id = $1 and e.title_id = any($2) and ",
        visible_any!("t")
    ))
    .bind(user_id)
    .bind(title_ids)
    .fetch_all(db)
    .await?;
    let mut entries: Vec<Entry> = rows.into_iter().map(|r| r.into_entry(false)).collect();
    sign(&mut *db.acquire().await?, user_id, &mut entries).await?;
    entries.sort_by_key(|e| {
        title_ids
            .iter()
            .position(|id| *id == e.title.id)
            .unwrap_or(usize::MAX)
    });
    Ok(entries)
}

/// Соседи записи по франшизе (в порядке выхода). Тайтл без франшизы или единственная запись во франшизе — без соседей.
pub async fn neighbors(
    db: &PgPool,
    user_id: i64,
    title_id: i64,
) -> Result<EntryNeighbors, ApiError> {
    let ids: Vec<i64> = sqlx::query_scalar(concat!(
        "select t.id from diary.entries e
         join catalog.titles t on t.id = e.title_id
         join catalog.franchise_titles ft on ft.title_id = t.id
         where e.user_id = $1 and ft.franchise_id = (select franchise_id from catalog.franchise_titles where title_id = $2) and ",
        visible!("t"),
        " order by t.aired_on nulls last, t.id"
    ))
    .bind(user_id)
    .bind(title_id)
    .fetch_all(db)
    .await?;
    let pos = ids.iter().position(|id| *id == title_id);
    let none = EntryNeighbors {
        prev_title_id: None,
        next_title_id: None,
        index: 0,
        total: 0,
        title_ids: Vec::new(),
    };
    Ok(match pos {
        Some(i) if ids.len() > 1 => EntryNeighbors {
            prev_title_id: i.checked_sub(1).map(|p| ids[p]),
            next_title_id: ids.get(i + 1).copied(),
            index: i as i32 + 1,
            total: ids.len() as i32,
            title_ids: ids,
        },
        _ => none,
    })
}

/// Все видимые записи пользователя по тайтлам одной франшизы в порядке выхода (по дате, затем по id тайтла).
pub(in super::super) async fn franchise_entries(
    db: &PgPool,
    user_id: i64,
    franchise_id: i64,
) -> Result<Vec<Entry>, ApiError> {
    let rows: Vec<EntryRow> = sqlx::query_as(concat!(
        entry_select!(""),
        " join catalog.franchise_titles ft on ft.title_id = t.id
          where e.user_id = $1 and ft.franchise_id = $2 and ",
        visible!("t"),
        " order by t.aired_on nulls last, t.id"
    ))
    .bind(user_id)
    .bind(franchise_id)
    .fetch_all(db)
    .await?;
    let mut entries: Vec<Entry> = rows.into_iter().map(|r| r.into_entry(false)).collect();
    sign(&mut *db.acquire().await?, user_id, &mut entries).await?;
    Ok(entries)
}

/// Ключ сортировки по названию: то же название на языке профиля (`$10`), что видит человек.
macro_rules! name_key {
    () => {
        concat!("lower(", title_name!("t", "$10"), ")")
    };
}

pub async fn list(
    db: &PgPool,
    user_id: i64,
    filter: ListFilter,
    sort: Sort,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> Result<EntryPage, ApiError> {
    filter.validate()?;
    let (status, genre, rating, tracked) =
        (filter.status, filter.genre, filter.rating, filter.tracked);
    let limit = limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(ApiError::invalid(format!("limit must be 1..{MAX_PAGE}")));
    }
    let cur = cursor.map(Cursor::decode).transpose()?;
    let rows: Vec<ListRow> = match sort {
        Sort::Recent => {
            let ts: Option<DateTime<Utc>> = match &cur {
                Some(c) => Some(
                    DateTime::parse_from_rfc3339(&c.k)
                        .map_err(|_| ApiError::invalid("invalid cursor"))?
                        .with_timezone(&Utc),
                ),
                None => None,
            };
            sqlx::query_as(concat!(
                entry_select!(", to_char(e.updated_at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') as sort_key"),
                " where e.user_id = $1 and ",
                visible_media!("t", "$9"),
                " and ($2::text is null or e.status = $2)
                  and ($6::bigint is null or exists (select 1 from catalog.title_genres tg where tg.title_id = t.id and tg.genre_id = $6))
                  and ($7::smallint is null or e.rating = $7)
                  and ", tracked_cond!("e.user_id", "t.id", "$8"), "
                  and ($3::timestamptz is null or (e.updated_at, e.title_id) < ($3, $4))
                order by e.updated_at desc, e.title_id desc limit $5"
            ))
            .bind(user_id)
            .bind(status)
            .bind(ts)
            .bind(cur.as_ref().map(|c| c.id))
            .bind(limit + 1)
            .bind(genre)
            .bind(rating)
            .bind(tracked)
            .bind(filter.media.as_str())
            .fetch_all(db)
            .await?
        }
        Sort::Name => sqlx::query_as(concat!(
            entry_select!(concat!(", ", name_key!(), " as sort_key")),
            " where e.user_id = $1 and ",
            visible_media!("t", "$9"),
            " and ($2::text is null or e.status = $2)
              and ($6::bigint is null or exists (select 1 from catalog.title_genres tg where tg.title_id = t.id and tg.genre_id = $6))
              and ($7::smallint is null or e.rating = $7)
              and ", tracked_cond!("e.user_id", "t.id", "$8"), "
              and ($3::text is null or (", name_key!(), ", e.title_id) > ($3, $4))
            order by ", name_key!(), ", e.title_id limit $5"
        ))
        .bind(user_id)
        .bind(status)
        .bind(cur.as_ref().map(|c| c.k.clone()))
        .bind(cur.as_ref().map(|c| c.id))
        .bind(limit + 1)
        .bind(genre)
        .bind(rating)
        .bind(tracked)
        .bind(filter.media.as_str())
        .bind(language::of_user(db, user_id).await?)
        .fetch_all(db)
        .await?,
    };
    let more = rows.len() as i64 > limit;
    let page: Vec<ListRow> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if more {
        page.last().map(|r| {
            let k = match sort {
                Sort::Recent => r
                    .row
                    .updated_at
                    .to_rfc3339_opts(SecondsFormat::Micros, true),
                Sort::Name => r.sort_key.clone(),
            };
            Cursor {
                k,
                id: r.row.title.t_id,
            }
            .encode()
        })
    } else {
        None
    };
    let mut items: Vec<Entry> = page.into_iter().map(|r| r.row.into_entry(false)).collect();
    sign(&mut *db.acquire().await?, user_id, &mut items).await?;
    Ok(EntryPage { items, next_cursor })
}
