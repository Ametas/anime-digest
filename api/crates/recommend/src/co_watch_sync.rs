//! Загрузка списков «с этим смотрят» из Shikimori. Воркер понемногу грузит списки всего каталога, тайтлы дневников первыми ([`refresh`]), админка может загрузить
//! их сразу для своего дневника ([`start`]). Тайтлы франшиз дневника берутся целиком: у разных сезонов разные списки. Списки свежее `REFRESH_DAYS`
//! не перезапрашиваются; запрос идёт классом воркера через общий лимитер источника. Хранятся только тайтлы, которые есть в нашем каталоге,
//! с исходным местом в списке Shikimori.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use anime_core::error::ApiError;
use anime_providers::{Call, MediaType, Provider, ProviderError, Registry};

/// Через сколько дней список считается устаревшим и запрашивается заново.
const REFRESH_DAYS: i32 = 30;

/// Сколько раз повторяем тайтл при временном сбое (лимитер занят, источник ответил 429 или 5xx), прежде чем пропустить его до следующего запуска.
const ATTEMPTS: u32 = 3;
/// После стольких тайтлов подряд с ошибкой загрузка останавливается: источник отказывает (например, 403 защиты от ботов), и продолжать — только
/// нагружать его и размыкать выключатель, от которого зависят поиск и синхронизация каталога.
const MAX_FAILS_IN_ROW: i64 = 5;
/// Пауза перед повтором, если источник не сказал, сколько ждать.
const PAUSE: Duration = Duration::from_secs(10);

/// Идёт ли загрузка: одна на процесс, второй запуск получает конфликт.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Ход текущей (или последней) загрузки в этом процессе: сколько в очереди, сколько обработано, ошибок и текст последней.
#[derive(Debug, Default, Clone)]
struct Progress {
    queued: i64,
    processed: i64,
    failed: i64,
    last_error: Option<String>,
    stopped: bool,
}

static PROGRESS: Mutex<Progress> = Mutex::new(Progress {
    queued: 0,
    processed: 0,
    failed: 0,
    last_error: None,
    stopped: false,
});

fn progress() -> Progress {
    PROGRESS.lock().map(|p| p.clone()).unwrap_or_default()
}

fn update(f: impl FnOnce(&mut Progress)) {
    if let Ok(mut p) = PROGRESS.lock() {
        f(&mut p);
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CoWatchStatus {
    /// Тайтлов в дневнике и франшизах дневника, у которых есть id Shikimori.
    pub titles: i64,
    /// Из них списки загружены (не старше 30 дней).
    pub fetched: i64,
    /// Из загруженных — с непустым списком.
    pub with_list: i64,
    /// Связей «тайтл → похожий тайтл каталога» у тайтлов дневника.
    pub links: i64,
    /// Идёт ли загрузка сейчас.
    pub running: bool,
    /// Текущая или последняя загрузка (с запуска API): тайтлов в очереди, обработано (с ошибкой или без) и ошибок; текст последней ошибки.
    pub queued: i64,
    pub processed: i64,
    pub failed: i64,
    pub last_error: Option<String>,
    /// Загрузка остановлена раньше времени: несколько тайтлов подряд закончились ошибкой (источник отказывает).
    pub stopped: bool,
}

/// Тайтлы дневников (условие на записи `e` — `$who`: один пользователь или все) и все тайтлы франшиз из них с id Shikimori; видимые (18+ не трогаем).
macro_rules! scope_sql {
    ($who:literal) => {
        concat!(
            "select t.id, x.external_id from catalog.titles t
             join catalog.title_external_ids x on x.title_id = t.id and x.provider = 'shikimori' and x.media_type = 'anime'
             where ",
            visible!("t"),
            " and (t.id in (select e.title_id from diary.entries e where ",
            $who,
            ")
                   or t.id in (select m.title_id from diary.entries e
                               join catalog.franchise_titles f on f.title_id = e.title_id
                               join catalog.franchise_titles m on m.franchise_id = f.franchise_id
                               where ",
            $who,
            "))"
        )
    };
}

/// Тайтлы дневника одного пользователя `$1`.
macro_rules! owner_scope {
    () => {
        scope_sql!("e.user_id = $1")
    };
}

pub async fn status(db: &PgPool, owner: i64) -> Result<CoWatchStatus, ApiError> {
    let (titles, fetched, with_list, links): (i64, i64, i64, i64) = sqlx::query_as(concat!(
        "with scope as (",
        owner_scope!(),
        ")
         select (select count(*) from scope),
                (select count(*) from scope s join catalog.title_similar_state st on st.title_id = s.id
                  where st.fetched_at > now() - make_interval(days => $2)),
                (select count(*) from scope s join catalog.title_similar_state st on st.title_id = s.id
                  where st.fetched_at > now() - make_interval(days => $2) and st.resolved > 0),
                (select count(*) from scope s join catalog.title_similar l on l.title_id = s.id)"
    ))
    .bind(owner)
    .bind(REFRESH_DAYS)
    .fetch_one(db)
    .await?;
    let p = progress();
    Ok(CoWatchStatus {
        titles,
        fetched,
        with_list,
        links,
        running: RUNNING.load(Ordering::SeqCst),
        queued: p.queued,
        processed: p.processed,
        failed: p.failed,
        last_error: p.last_error,
        stopped: p.stopped,
    })
}

/// Запускает загрузку в фоне и сразу отдаёт состояние. Без Shikimori — 409.
pub async fn start(db: &PgPool, reg: &Registry, owner: i64) -> Result<CoWatchStatus, ApiError> {
    let Some(shiki) = reg.get("shikimori") else {
        return Err(ApiError::Conflict("shikimori is not enabled".into()));
    };
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err(ApiError::Conflict(
            "co-watch lists are already loading".into(),
        ));
    }
    let pending: Vec<(i64, String)> = match sqlx::query_as(concat!(
        "with scope as (",
        owner_scope!(),
        ")
         select s.id, s.external_id from scope s
         where not exists (select 1 from catalog.title_similar_state st
                           where st.title_id = s.id and st.fetched_at > now() - make_interval(days => $2))
         order by s.id"
    ))
    .bind(owner)
    .bind(REFRESH_DAYS)
    .fetch_all(db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            RUNNING.store(false, Ordering::SeqCst);
            return Err(e.into());
        }
    };
    update(|p| {
        *p = Progress {
            queued: i64::try_from(pending.len()).unwrap_or(i64::MAX),
            ..Progress::default()
        }
    });
    let db2 = db.clone();
    tokio::spawn(async move {
        let done = fetch_all(&db2, shiki.as_ref(), MediaType::Anime, pending, |r| {
            update(|p| {
                p.processed += 1;
                if let Err(e) = r {
                    p.failed += 1;
                    p.last_error = Some(e.error.clone());
                    p.stopped = e.stop;
                }
            })
        })
        .await;
        tracing::info!(titles = done, "co-watch lists loaded");
        RUNNING.store(false, Ordering::SeqCst);
    });
    status(db, owner).await
}

/// Один прогон воркера: до `limit` тайтлов без свежего списка. Сначала тайтлы всех дневников (никогда не загруженные, затем самые старые; среди равных —
/// в случайном порядке, чтобы тайтл, на котором источник ошибается, не занимал прогон за прогоном), на них держится подбор. Оставшееся место — остальной
/// каталог, самые известные первыми: его списки видны гостям на страницах тайтлов. Он ждёт, пока каталог наполнится: в списке остаётся только то, что уже есть
/// в каталоге. Возвращает, сколько списков сохранено. Без Shikimori — ничего.
pub async fn refresh(db: &PgPool, reg: &Registry, limit: i64) -> Result<usize, ApiError> {
    let Some(shiki) = reg.get("shikimori").filter(|_| reg.is_enabled("shikimori")) else {
        return Ok(0);
    };
    let limit = limit.clamp(1, 500);
    let mut due: Vec<(i64, String)> = sqlx::query_as(concat!(
        "with scope as (",
        scope_sql!("true"),
        ")
         select s.id, s.external_id from scope s
         left join catalog.title_similar_state st on st.title_id = s.id
         where st.fetched_at is null or st.fetched_at <= now() - make_interval(days => $1)
         order by st.fetched_at nulls first, random()
         limit $2"
    ))
    .bind(REFRESH_DAYS)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let room = limit - i64::try_from(due.len()).unwrap_or(limit);
    if room > 0 {
        let taken: Vec<i64> = due.iter().map(|(id, _)| *id).collect();
        due.extend(due_in_catalog(db, MediaType::Anime, room, &taken).await?);
    }
    Ok(fetch_all(db, shiki.as_ref(), MediaType::Anime, due, |_| {}).await)
}

/// То же для манги (пока она включена), но для всей манги каталога, самой известной первой: новичку подбирают по спискам первоисточников его аниме, а каких —
/// заранее не известно (`docs/manga/recommendations.md`). Пока каталог не наполнен, ждём: в списке остаётся только то, что уже есть в каталоге.
pub async fn refresh_manga(db: &PgPool, reg: &Registry, limit: i64) -> Result<usize, ApiError> {
    let Some(shiki) = reg.get("shikimori").filter(|_| reg.is_enabled("shikimori")) else {
        return Ok(0);
    };
    if !reg.config().manga.get() {
        return Ok(0);
    }
    let due = due_in_catalog(db, MediaType::Manga, limit.clamp(1, 500), &[]).await?;
    Ok(fetch_all(db, shiki.as_ref(), MediaType::Manga, due, |_| {}).await)
}

/// Тайтлы всего каталога без свежего списка, кроме `taken`: никогда не загруженные первыми, среди них самые известные. Пока каталог раздела не наполнен — пусто.
async fn due_in_catalog(
    db: &PgPool,
    media: MediaType,
    limit: i64,
    taken: &[i64],
) -> Result<Vec<(i64, String)>, ApiError> {
    // ключи ставит обход популярного (`jobs::catalog::popular_key`)
    let filled = match media {
        MediaType::Anime => "popular_page:filled",
        MediaType::Manga => "shikimori:popular_manga_page:filled",
    };
    Ok(sqlx::query_as(concat!(
        "select t.id, x.external_id from catalog.titles t
         join catalog.title_external_ids x on x.title_id = t.id and x.provider = 'shikimori' and x.media_type = $3
         left join catalog.title_similar_state st on st.title_id = t.id
         where t.media_type = $3 and ",
        visible_any!("t"),
        " and exists (select 1 from catalog.sync_state where key = $4)
          and (st.fetched_at is null or st.fetched_at <= now() - make_interval(days => $1))
          and t.id <> all($5)
         order by st.fetched_at is not null, t.members desc, t.id
         limit $2"
    ))
    .bind(REFRESH_DAYS)
    .bind(limit)
    .bind(media.as_str())
    .bind(filled)
    .bind(taken)
    .fetch_all(db)
    .await?)
}

/// Загружает списки по очереди и сообщает `report` о каждом тайтле; временный сбой (лимитер занят, 429, 5xx) повторяется до `ATTEMPTS` раз, остальные ошибки пишутся в ход загрузки и журнал
/// и не останавливают её. Возвращает число сохранённых.
async fn fetch_all(
    db: &PgPool,
    shiki: &dyn Provider,
    media: MediaType,
    titles: Vec<(i64, String)>,
    mut report: impl FnMut(Result<(), &Failure>),
) -> usize {
    let mut done = 0;
    let mut in_row = 0;
    for (title_id, external) in titles {
        let result = match fetch_one(shiki, media, &external).await {
            Ok(ids) => store(db, title_id, &ids).await.map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match result {
            Ok(()) => {
                done += 1;
                in_row = 0;
                report(Ok(()));
            }
            Err(error) => {
                tracing::warn!(title = title_id, error = %error, "co-watch list not loaded");
                in_row += 1;
                let stop = in_row >= MAX_FAILS_IN_ROW;
                report(Err(&Failure { error, stop }));
                if stop {
                    tracing::warn!(
                        failures = in_row,
                        "co-watch loading stopped: the source keeps failing"
                    );
                    break;
                }
            }
        }
    }
    done
}

/// Тайтл не загрузился: текст ошибки и остановлена ли из-за неё загрузка (несколько ошибок подряд).
struct Failure {
    error: String,
    stop: bool,
}

/// Список одного тайтла с повтором временных сбоев; тайтла нет у источника — пустой список.
async fn fetch_one(
    shiki: &dyn Provider,
    media: MediaType,
    external: &str,
) -> Result<Vec<String>, ProviderError> {
    let mut attempt = 0;
    loop {
        match shiki.similar(media, Call::worker(), external).await {
            Ok(ids) => return Ok(ids),
            Err(ProviderError::NotFound) => return Ok(Vec::new()),
            Err(e) if e.is_transient() && attempt + 1 < ATTEMPTS => {
                let pause = match &e {
                    ProviderError::RateLimited(d) | ProviderError::BreakerOpen(d) => {
                        (*d).min(Duration::from_secs(120))
                    }
                    // занятый лимитер уже ждал слот: повторяем сразу
                    ProviderError::Busy(_) => Duration::ZERO,
                    _ => PAUSE,
                };
                tokio::time::sleep(pause).await;
                attempt += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

/// Сохраняет список: внешние id переводятся в тайтлы каталога с исходным местом, прежний список заменяется целиком.
pub async fn store(db: &PgPool, title_id: i64, external_ids: &[String]) -> Result<(), ApiError> {
    let mut tx = db.begin().await?;
    sqlx::query("delete from catalog.title_similar where title_id = $1")
        .bind(title_id)
        .execute(&mut *tx)
        .await?;
    let resolved = sqlx::query(
        "insert into catalog.title_similar (title_id, similar_id, rank)
         select $1, x.title_id, min(l.ord - 1)::smallint
         from unnest($2::text[]) with ordinality as l(external_id, ord)
         join catalog.title_external_ids x on x.provider = 'shikimori' and x.external_id = l.external_id
              and x.media_type = (select t.media_type from catalog.titles t where t.id = $1)
         where x.title_id <> $1 and l.ord <= 32000
         group by x.title_id
         on conflict do nothing",
    )
    .bind(title_id)
    .bind(external_ids)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    sqlx::query(
        "insert into catalog.title_similar_state (title_id, fetched_at, total, resolved) values ($1, now(), $2, $3)
         on conflict (title_id) do update set fetched_at = now(), total = excluded.total, resolved = excluded.resolved",
    )
    .bind(title_id)
    .bind(i32::try_from(external_ids.len()).unwrap_or(i32::MAX))
    .bind(i32::try_from(resolved).unwrap_or(i32::MAX))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
