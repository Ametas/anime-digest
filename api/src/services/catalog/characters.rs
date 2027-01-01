//! Главные герои аниме и их сэйю (`docs/characters.md`): ряд на странице тайтла и карточка персонажа. Только база, данные собирает воркер
//! (`jobs::catalog::sync_characters`). Персонаж виден, пока виден хотя бы один его тайтл.

use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;

use super::{
    brief::{TitleBrief, TitleBriefRow},
    language::Lang,
    personal,
    slug::slug,
};
use crate::{
    error::ApiError,
    services::providers::{ProvidersConfig, config::ImagePolicy},
};

const SOURCE: &str = "shikimori";
/// Сколько других ролей показываем у одного сэйю.
const ROLES: i64 = 12;
/// Сколько аниме с персонажем показываем: у героев длинных франшиз их десятки.
const TITLES: i64 = 12;

/// Имя на языке читателя: русское — только русскому, остальным латиница.
macro_rules! name {
    ($t:literal, $lang:literal) => {
        concat!(
            "(case when ",
            $lang,
            " = 'ru' then coalesce(",
            $t,
            ".name_ru, ",
            $t,
            ".name) else ",
            $t,
            ".name end)"
        )
    };
}

/// Озвучивал ли человек `$v` (строка `character_voices`) героя в тайтле `$t`. Кто именно там звучал, знаем не всегда: тогда подходит любой голос героя.
macro_rules! voiced {
    ($t:literal, $v:literal) => {
        concat!(
            "not exists (select 1 from catalog.title_voices tv where tv.title_id = ",
            $t,
            " and tv.character_id = ",
            $v,
            ".character_id having count(*) > 0 and count(*) filter (where tv.person_id = ",
            $v,
            ".person_id) = 0)"
        )
    };
}

/// Сэйю рядом с героем.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct VoiceBrief {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CharacterBrief {
    pub id: i64,
    pub name: String,
    /// Слово для адреса страницы `/character/{id}-{slug}`; пусто — адрес из одного номера.
    pub slug: String,
    pub image_url: Option<String>,
    /// Японская озвучка этого аниме; состава аниме не знаем — все голоса героя. Пусто — не знаем никого.
    pub voices: Vec<VoiceBrief>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TitleCharacters {
    /// Главные герои в порядке источника.
    pub items: Vec<CharacterBrief>,
}

/// Роль сэйю в другом аниме каталога.
#[derive(Debug, Serialize, ToSchema)]
pub struct VoiceRole {
    pub character_id: i64,
    pub name: String,
    pub image_url: Option<String>,
    /// Самый популярный тайтл с этим персонажем.
    pub title: TitleBrief,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CharacterVoice {
    pub id: i64,
    pub name: String,
    pub name_ja: Option<String>,
    pub image_url: Option<String>,
    /// В каких аниме из `titles` персонажа звучит именно этот голос. Пусто — не знаем или голос у персонажа один.
    pub title_ids: Vec<i64>,
    /// Другие главные роли, популярные первыми.
    pub roles: Vec<VoiceRole>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CharacterCard {
    pub id: i64,
    pub name: String,
    /// Имя латиницей.
    pub name_orig: String,
    /// Слово для адреса страницы `/character/{id}-{slug}`; пусто — адрес из одного номера.
    pub slug: String,
    pub name_ja: Option<String>,
    pub image_url: Option<String>,
    /// Часто раскрывает сюжет: показываем только по нажатию. Есть только по-русски.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Аниме, где это главный герой, популярные первыми. Хотя бы одно есть всегда.
    pub titles: Vec<TitleBrief>,
    pub voices: Vec<CharacterVoice>,
}

#[derive(FromRow)]
struct BriefRow {
    id: i64,
    name: String,
    name_orig: String,
    image_url: Option<String>,
    voice_ids: Vec<i64>,
    voice_names: Vec<String>,
}

#[derive(FromRow)]
struct CardRow {
    id: i64,
    name: String,
    name_orig: String,
    name_ja: Option<String>,
    image_url: Option<String>,
    description: Option<String>,
}

#[derive(FromRow)]
struct VoiceRow {
    id: i64,
    name: String,
    name_ja: Option<String>,
    image_url: Option<String>,
    title_ids: Vec<i64>,
}

#[derive(FromRow)]
struct RoleRow {
    person_id: i64,
    character_id: i64,
    character_name: String,
    image_url: Option<String>,
    #[sqlx(flatten)]
    title: TitleBriefRow,
}

/// Картинки отдаём, только если политика источника это разрешает.
fn images(cfg: &ProvidersConfig) -> bool {
    cfg.settings(SOURCE)
        .is_some_and(|s| s.images == ImagePolicy::Hotlink)
}

/// Герои тайтла; тайтл скрыт или ещё не загружен — пусто.
pub async fn of_title(
    db: &PgPool,
    cfg: &ProvidersConfig,
    title_id: i64,
    lang: Lang,
) -> Result<TitleCharacters, ApiError> {
    let rows: Vec<BriefRow> = sqlx::query_as(concat!(
        "select c.id, ",
        name!("c", "$2"),
        " as name, c.name as name_orig, c.poster_url as image_url,
                coalesce(v.ids, '{}') as voice_ids, coalesce(v.names, '{}') as voice_names
         from catalog.title_characters tc
         join catalog.titles t on t.id = tc.title_id
         join catalog.characters c on c.id = tc.character_id
         left join lateral (
            select array_agg(p.id order by cv.rank) as ids, array_agg(",
        name!("p", "$2"),
        " order by cv.rank) as names
            from catalog.character_voices cv join catalog.people p on p.id = cv.person_id
            where cv.character_id = c.id and ",
        voiced!("tc.title_id", "cv"),
        "
         ) v on true
         where tc.title_id = $1 and ",
        visible!("t"),
        " order by tc.rank"
    ))
    .bind(title_id)
    .bind(lang.as_str())
    .fetch_all(db)
    .await?;
    let images = images(cfg);
    Ok(TitleCharacters {
        items: rows
            .into_iter()
            .map(|r| CharacterBrief {
                id: r.id,
                name: r.name,
                slug: slug(&r.name_orig),
                image_url: r.image_url.filter(|_| images),
                voices: r
                    .voice_ids
                    .into_iter()
                    .zip(r.voice_names)
                    .map(|(id, name)| VoiceBrief { id, name })
                    .collect(),
            })
            .collect(),
    })
}

/// Карточка персонажа.
pub async fn card(
    db: &PgPool,
    cfg: &ProvidersConfig,
    id: i64,
    lang: Lang,
) -> Result<CharacterCard, ApiError> {
    let c: CardRow = sqlx::query_as(concat!(
        "select c.id, ",
        name!("c", "$2"),
        " as name, c.name as name_orig, c.name_ja, c.poster_url as image_url,
                case when $2 = 'ru' then c.description end as description
         from catalog.characters c
         where c.id = $1 and exists (
            select 1 from catalog.title_characters tc join catalog.titles t on t.id = tc.title_id
            where tc.character_id = c.id and ",
        visible!("t"),
        ")"
    ))
    .bind(id)
    .bind(lang.as_str())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| ApiError::NotFound("character not found".into()))?;
    let images = images(cfg);
    let titles = titles(db, cfg, id, lang).await?;
    let voices = voices(db, cfg, id, &titles, lang).await?;
    Ok(CharacterCard {
        id: c.id,
        name: c.name,
        slug: slug(&c.name_orig),
        name_orig: c.name_orig,
        name_ja: c.name_ja,
        image_url: c.image_url.filter(|_| images),
        description: c.description,
        titles,
        voices,
    })
}

async fn titles(
    db: &PgPool,
    cfg: &ProvidersConfig,
    character: i64,
    lang: Lang,
) -> Result<Vec<TitleBrief>, ApiError> {
    let rows: Vec<TitleBriefRow> = sqlx::query_as(concat!(
        "select ",
        title_brief_cols!("t"),
        " from catalog.title_characters tc join catalog.titles t on t.id = tc.title_id
         where tc.character_id = $1 and ",
        visible!("t"),
        " order by t.members desc nulls last, t.id limit $2"
    ))
    .bind(character)
    .bind(TITLES)
    .fetch_all(db)
    .await?;
    let mut titles: Vec<TitleBrief> = rows.into_iter().map(TitleBrief::from).collect();
    personal::decorate_briefs(db, cfg, lang.guest(), titles.iter_mut().collect()).await?;
    Ok(titles)
}

async fn voices(
    db: &PgPool,
    cfg: &ProvidersConfig,
    character: i64,
    titles: &[TitleBrief],
    lang: Lang,
) -> Result<Vec<CharacterVoice>, ApiError> {
    let people: Vec<VoiceRow> = sqlx::query_as(concat!(
        "select p.id, ",
        name!("p", "$2"),
        " as name, p.name_ja, p.poster_url as image_url,
                array(select tv.title_id from catalog.title_voices tv
                      where tv.character_id = $1 and tv.person_id = p.id and tv.title_id = any($3)
                      order by array_position($3, tv.title_id)) as title_ids
         from catalog.character_voices cv join catalog.people p on p.id = cv.person_id
         where cv.character_id = $1 order by cv.rank"
    ))
    .bind(character)
    .bind(lang.as_str())
    .bind(titles.iter().map(|t| t.id).collect::<Vec<i64>>())
    .fetch_all(db)
    .await?;
    let images = images(cfg);
    let several = people.len() > 1;
    let mut roles = roles(db, cfg, character, &people, lang).await?;
    Ok(people
        .into_iter()
        .map(|p| CharacterVoice {
            roles: roles
                .extract_if(.., |(person, _)| *person == p.id)
                .map(|(_, role)| role)
                .collect(),
            id: p.id,
            name: p.name,
            name_ja: p.name_ja,
            image_url: p.image_url.filter(|_| images),
            title_ids: if several { p.title_ids } else { Vec::new() },
        })
        .collect())
}

/// Другие роли этих людей: по одному тайтлу на персонажа, иначе все места занял бы один герой длинной франшизы.
async fn roles(
    db: &PgPool,
    cfg: &ProvidersConfig,
    character: i64,
    people: &[VoiceRow],
    lang: Lang,
) -> Result<Vec<(i64, VoiceRole)>, ApiError> {
    let ids: Vec<i64> = people.iter().map(|p| p.id).collect();
    let rows: Vec<RoleRow> = sqlx::query_as(concat!(
        "with best as (
            select distinct on (cv.person_id, cv.character_id) cv.person_id, cv.character_id, t.id as title_id, t.members
            from catalog.character_voices cv
            join catalog.title_characters tc on tc.character_id = cv.character_id
            join catalog.titles t on t.id = tc.title_id
            where cv.person_id = any($1) and cv.character_id <> $2 and ",
        voiced!("t.id", "cv"),
        " and ",
        visible!("t"),
        " order by cv.person_id, cv.character_id, t.members desc nulls last, t.id
         ), ranked as (
            select *, row_number() over (partition by person_id order by members desc nulls last, character_id) as place from best
         )
         select r.person_id, c.id as character_id, ",
        name!("c", "$3"),
        " as character_name, c.poster_url as image_url, ",
        title_brief_cols!("t"),
        " from ranked r join catalog.characters c on c.id = r.character_id join catalog.titles t on t.id = r.title_id
         where r.place <= $4 order by r.person_id, r.place"
    ))
    .bind(&ids)
    .bind(character)
    .bind(lang.as_str())
    .bind(ROLES)
    .fetch_all(db)
    .await?;
    let images = images(cfg);
    let mut roles: Vec<(i64, VoiceRole)> = rows
        .into_iter()
        .map(|r| {
            let role = VoiceRole {
                character_id: r.character_id,
                name: r.character_name,
                image_url: r.image_url.filter(|_| images),
                title: TitleBrief::from(r.title),
            };
            (r.person_id, role)
        })
        .collect();
    let titles = roles.iter_mut().map(|(_, r)| &mut r.title).collect();
    personal::decorate_briefs(db, cfg, lang.guest(), titles).await?;
    Ok(roles)
}
