//! Главные герои аниме и их сэйю (`docs/characters.md`). За прогон — один пакет тайтлов и несколько персонажей, популярные первыми: экран берёт всё из базы
//! и от источника не зависит. Пропавшее у источника не стираем.

use sqlx::{Postgres, Transaction};

use super::*;
use crate::services::providers::characters::{Character, Person, original_voices};

const SOURCE: &str = "shikimori";
/// Ответ несёт и второстепенных персонажей, у длинных сериалов их больше тысячи, поэтому пакет небольшой.
const TITLES: i64 = 10;
/// Описание и озвучка — отдельный запрос на персонажа.
const CHARACTERS: i64 = 5;

/// Один прогон; результат — сколько тайтлов и персонажей обновлено. Источник выключен или обновлять нечего — ноль.
pub async fn sync_characters(db: &PgPool, reg: &Registry) -> Result<usize> {
    let Some(provider) = reg.get(SOURCE).filter(|_| reg.is_enabled(SOURCE)) else {
        return Ok(0);
    };
    let provider = provider.as_ref();
    Ok(titles(db, provider).await? + details(db, provider).await?)
}

async fn titles(db: &PgPool, provider: &dyn Provider) -> Result<usize> {
    let due: Vec<(i64, String)> = sqlx::query_as(concat!(
        "select t.id, x.external_id
         from catalog.titles t
         join catalog.title_external_ids x on x.title_id = t.id and x.provider = $1 and x.media_type = 'anime'
         left join catalog.title_characters_state s on s.title_id = t.id
         where ",
        visible!("t"),
        " and (s.title_id is null or s.checked_at < now() - case
                when t.release_status = 'released' then interval '180 days'
                else interval '7 days' end)
         order by s.title_id is null desc, t.members desc nulls last, t.id limit $2"
    ))
    .bind(SOURCE)
    .bind(TITLES)
    .fetch_all(db)
    .await?;
    if due.is_empty() {
        return Ok(0);
    }
    let ids: Vec<String> = due.iter().map(|(_, id)| id.clone()).collect();
    let found = match provider.main_characters(Call::worker(), &ids).await {
        Ok(found) => found,
        Err(err) => {
            stop(SOURCE, "characters", &err);
            return Ok(0);
        }
    };
    for (title, external_id) in &due {
        let heroes = found.get(external_id).map_or(&[][..], Vec::as_slice);
        save_heroes(db, *title, heroes).await?;
    }
    Ok(due.len())
}

async fn save_heroes(db: &PgPool, title: i64, heroes: &[Character]) -> Result<()> {
    let mut tx = db.begin().await?;
    if !heroes.is_empty() {
        let mut ids = Vec::with_capacity(heroes.len());
        for h in heroes {
            ids.push(save_character(&mut tx, h).await?);
        }
        sqlx::query("delete from catalog.title_characters where title_id = $1")
            .bind(title)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "insert into catalog.title_characters (title_id, character_id, rank)
             select $1, c.id, (c.n - 1)::smallint from unnest($2::bigint[]) with ordinality as c(id, n)
             on conflict do nothing",
        )
        .bind(title)
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
        cast::confirm(&mut tx, title).await?;
    }
    sqlx::query(
        "insert into catalog.title_characters_state (title_id) values ($1)
         on conflict (title_id) do update set checked_at = now()",
    )
    .bind(title)
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

async fn save_character(tx: &mut Transaction<'_, Postgres>, c: &Character) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into catalog.characters (provider, external_id, name, name_ru, name_ja, poster_url) values ($1, $2, $3, $4, $5, $6)
         on conflict (provider, external_id) do update set
            name = excluded.name,
            name_ru = coalesce(excluded.name_ru, characters.name_ru),
            name_ja = coalesce(excluded.name_ja, characters.name_ja),
            poster_url = coalesce(excluded.poster_url, characters.poster_url)
         returning id",
    )
    .bind(SOURCE)
    .bind(&c.external_id)
    .bind(&c.name)
    .bind(&c.name_ru)
    .bind(&c.name_ja)
    .bind(&c.poster_url)
    .fetch_one(&mut **tx)
    .await?)
}

async fn details(db: &PgPool, provider: &dyn Provider) -> Result<usize> {
    let due: Vec<(i64, String)> = sqlx::query_as(concat!(
        "select c.id, c.external_id
         from catalog.characters c
         join lateral (
            select max(t.members) as members from catalog.title_characters tc join catalog.titles t on t.id = tc.title_id
            where tc.character_id = c.id and ",
        visible!("t"),
        " having count(*) > 0
         ) m on true
         where c.provider = $1 and (c.checked_at is null or c.checked_at < now() - interval '180 days')
         order by c.checked_at is null desc, m.members desc nulls last, c.id limit $2"
    ))
    .bind(SOURCE)
    .bind(CHARACTERS)
    .fetch_all(db)
    .await?;
    let mut done = 0;
    for (id, external_id) in due {
        match one(provider, &external_id).await {
            Ok((description, voices)) => save_details(db, id, description, &voices).await?,
            // персонажа удалили или ответ не разобрать: помним, что спрашивали, иначе он занимал бы начало очереди; данные остаются
            Err(err @ (ProviderError::NotFound | ProviderError::BadResponse(_))) => {
                tracing::warn!(character = external_id, error = %err, "no details of a character");
                save_details(db, id, None, &[]).await?;
            }
            Err(err) => {
                stop(SOURCE, "characters", &err);
                break;
            }
        }
        done += 1;
    }
    Ok(done)
}

async fn one(
    provider: &dyn Provider,
    external_id: &str,
) -> Result<(Option<String>, Vec<Person>), ProviderError> {
    let found = provider.character(Call::worker(), external_id).await?;
    let people = match found.voices.as_slice() {
        [] => Vec::new(),
        ids => provider.people(Call::worker(), ids).await?,
    };
    Ok((found.description, original_voices(people)))
}

async fn save_details(
    db: &PgPool,
    character: i64,
    description: Option<String>,
    voices: &[Person],
) -> Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query(
        "update catalog.characters set description = coalesce($2, description), checked_at = now() where id = $1",
    )
    .bind(character)
    .bind(description)
    .execute(&mut *tx)
    .await?;
    if !voices.is_empty() {
        sqlx::query("delete from catalog.character_voices where character_id = $1")
            .bind(character)
            .execute(&mut *tx)
            .await?;
    }
    for (rank, p) in (0i16..).zip(voices) {
        let person: i64 = sqlx::query_scalar(
            "insert into catalog.people (provider, external_id, name, name_ru, name_ja, poster_url) values ($1, $2, $3, $4, $5, $6)
             on conflict (provider, external_id) do update set
                name = excluded.name,
                name_ru = coalesce(excluded.name_ru, people.name_ru),
                name_ja = coalesce(excluded.name_ja, people.name_ja),
                poster_url = coalesce(excluded.poster_url, people.poster_url)
             returning id",
        )
        .bind(SOURCE)
        .bind(&p.external_id)
        .bind(&p.name)
        .bind(&p.name_ru)
        .bind(&p.name_ja)
        .bind(&p.poster_url)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query(
            "insert into catalog.character_voices (character_id, person_id, rank) values ($1, $2, $3) on conflict do nothing",
        )
        .bind(character)
        .bind(person)
        .bind(rank)
        .execute(&mut *tx)
        .await?;
    }
    // состав тайтла могли узнать раньше, чем голоса героя
    let known: Vec<i64> = sqlx::query_scalar(
        "select tc.title_id from catalog.title_characters tc
         where tc.character_id = $1 and exists (select 1 from catalog.title_cast c where c.title_id = tc.title_id)",
    )
    .bind(character)
    .fetch_all(&mut *tx)
    .await?;
    for title in known {
        cast::confirm(&mut tx, title).await?;
    }
    Ok(tx.commit().await?)
}
