//! Кто озвучил героя именно в этом аниме (`docs/characters.md`). Спрашиваем Annict только о тайтлах, где у главного героя известно несколько голосов:
//! остальным уточнять нечего. Annict выключен или тайтла не знает — на экране остаются все голоса героя.

use sqlx::{Postgres, Transaction};

use super::*;
use crate::services::providers::cast::{CastMember, KnownVoice, voices_in};

const SOURCE: &str = "annict";
/// На тайтл до двух поисков и до трёх страниц состава, а лимит воркера у источника — 30 запросов в минуту.
const TITLES: i64 = 3;
/// Работ в ответе поиска: сезоны одной франшизы называются похоже, нужный узнаём по номеру MyAnimeList.
const FOUND: u32 = 50;

#[derive(sqlx::FromRow)]
struct Due {
    id: i64,
    /// Номер MyAnimeList: у аниме Shikimori он тот же.
    mal: String,
    annict: Option<String>,
    /// Как тайтл может называться у источника, вероятное первым.
    names: Vec<String>,
}

/// Голос героя тайтла.
#[derive(sqlx::FromRow)]
struct VoiceOf {
    hero: i64,
    hero_ja: Option<String>,
    id: i64,
    name: String,
    name_ja: Option<String>,
}

/// Один прогон; результат — сколько тайтлов проверено.
pub async fn sync_cast(db: &PgPool, reg: &Registry) -> Result<usize> {
    let Some(provider) = reg.get(SOURCE).filter(|_| reg.is_enabled(SOURCE)) else {
        return Ok(0);
    };
    let due: Vec<Due> = sqlx::query_as(concat!(
        "select t.id, x.external_id as mal, a.external_id as annict, array_remove(array[ja.name, t.name_orig], null) as names
         from catalog.titles t
         join catalog.title_external_ids x on x.title_id = t.id and x.provider = 'shikimori' and x.media_type = 'anime'
         left join lateral (
            select e.external_id from catalog.title_external_ids e
            where e.title_id = t.id and e.provider = $1 and e.media_type = 'anime' order by e.external_id limit 1
         ) a on true
         left join lateral (
            select n.name from catalog.title_names n
            where n.title_id = t.id and (n.lang = 'ja' or n.name ~ '[ぁ-ゖァ-ヺ一-龯]') and n.name <> t.name_orig
            order by n.lang = 'ja' desc nulls last, n.id limit 1
         ) ja on true
         left join catalog.title_cast_state s on s.title_id = t.id
         where ",
        visible!("t"),
        " and (s.title_id is null or s.checked_at < now() - case
                when t.release_status = 'released' then interval '180 days'
                else interval '7 days' end)
           and exists (
            select 1 from catalog.title_characters tc join catalog.character_voices cv on cv.character_id = tc.character_id
            where tc.title_id = t.id group by tc.character_id having count(*) > 1)
         order by s.title_id is null desc, t.members desc nulls last, t.id limit $2"
    ))
    .bind(SOURCE)
    .bind(TITLES)
    .fetch_all(db)
    .await?;
    let mut done = 0;
    for title in due {
        let cast = match cast_of(provider.as_ref(), &title).await {
            Ok(cast) => cast,
            // ответ не разобрать: помним, что спрашивали, иначе тайтл занимал бы начало очереди
            Err(err @ (ProviderError::NotFound | ProviderError::BadResponse(_))) => {
                tracing::warn!(title = title.id, error = %err, "no cast of a title");
                Vec::new()
            }
            Err(err) => {
                stop(SOURCE, "cast", &err);
                break;
            }
        };
        save(db, title.id, &cast).await?;
        done += 1;
    }
    Ok(done)
}

/// Состав тайтла; источник его не знает — пусто.
async fn cast_of(provider: &dyn Provider, title: &Due) -> Result<Vec<CastMember>, ProviderError> {
    if let Some(id) = &title.annict {
        return provider.cast(Call::worker(), id).await;
    }
    for name in &title.names {
        let found = provider.search_page(Call::worker(), name, 1, FOUND).await?;
        let work = found
            .items
            .iter()
            .find(|w| w.cross_id("mal") == Some(title.mal.as_str()));
        if let Some(work) = work {
            return provider.cast(Call::worker(), &work.external_id).await;
        }
    }
    Ok(Vec::new())
}

/// Пустой состав прежнего не стирает.
async fn save(db: &PgPool, title: i64, cast: &[CastMember]) -> Result<()> {
    let mut tx = db.begin().await?;
    if !cast.is_empty() {
        sqlx::query("delete from catalog.title_cast where title_id = $1")
            .bind(title)
            .execute(&mut *tx)
            .await?;
        let column = |f: fn(&CastMember) -> Option<&str>| -> Vec<Option<&str>> {
            cast.iter().map(f).collect()
        };
        sqlx::query(
            "insert into catalog.title_cast (title_id, rank, character_name, person_name, person_name_en)
             select $1, (c.n - 1)::smallint, c.hero, c.person, c.person_en
             from unnest($2::text[], $3::text[], $4::text[]) with ordinality as c(hero, person, person_en, n)",
        )
        .bind(title)
        .bind(column(|m| Some(&m.character)))
        .bind(column(|m| Some(&m.person)))
        .bind(column(|m| m.person_en.as_deref()))
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "insert into catalog.title_cast_state (title_id) values ($1)
         on conflict (title_id) do update set checked_at = now()",
    )
    .bind(title)
    .execute(&mut *tx)
    .await?;
    confirm(&mut tx, title).await?;
    Ok(tx.commit().await?)
}

/// Пересчитывает подтверждённую озвучку тайтла по сохранённому составу. Нужна после каждой смены состава, героев тайтла или голосов героя.
pub(super) async fn confirm(tx: &mut Transaction<'_, Postgres>, title: i64) -> Result<()> {
    let cast: Vec<CastMember> = sqlx::query_as::<_, (String, String, Option<String>)>(
        "select character_name, person_name, person_name_en from catalog.title_cast where title_id = $1 order by rank",
    )
    .bind(title)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .map(|(character, person, person_en)| CastMember {
        character,
        person,
        person_en,
    })
    .collect();
    let rows: Vec<VoiceOf> = sqlx::query_as(
        "select c.id as hero, c.name_ja as hero_ja, p.id, p.name, p.name_ja
         from catalog.title_characters tc
         join catalog.characters c on c.id = tc.character_id
         join catalog.character_voices cv on cv.character_id = c.id
         join catalog.people p on p.id = cv.person_id
         where tc.title_id = $1 order by c.id, cv.rank",
    )
    .bind(title)
    .fetch_all(&mut **tx)
    .await?;
    let (mut heroes, mut people) = (Vec::new(), Vec::new());
    for hero in rows.chunk_by(|a, b| a.hero == b.hero) {
        let known: Vec<KnownVoice> = hero
            .iter()
            .map(|v| KnownVoice {
                id: v.id,
                name: v.name.clone(),
                name_ja: v.name_ja.clone(),
            })
            .collect();
        for person in voices_in(&cast, hero[0].hero_ja.as_deref(), &known) {
            heroes.push(hero[0].hero);
            people.push(person);
        }
    }
    sqlx::query("delete from catalog.title_voices where title_id = $1")
        .bind(title)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "insert into catalog.title_voices (title_id, character_id, person_id)
         select $1, v.hero, v.person from unnest($2::bigint[], $3::bigint[]) as v(hero, person)",
    )
    .bind(title)
    .bind(&heroes)
    .bind(&people)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
