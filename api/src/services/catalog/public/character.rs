//! Страница персонажа (`/character/{id}-{слово}`, `docs/characters.md`): кто это, в каких аниме и кто озвучил. HTML для поисковиков собирается так же, как
//! у тайтла (`page`). Описание закрыто и на странице, и для превью ссылок: в нём часто раскрывают сюжет.

use std::fmt::Write;

use sqlx::PgPool;

use super::{
    super::{
        characters::{CharacterBrief, CharacterCard, CharacterVoice},
        language::Lang,
        slug::slug,
    },
    listed::Listed,
    page::{self, PAGE_SPLIT, esc, links, social},
    pages, schema,
    site::Site,
};
use crate::services::providers::MediaType;

/// Поиску открыты герои стольких самых популярных аниме: о персонаже малоизвестного тайтла странице сказать нечего.
const TOP: i64 = 1_000;

/// Адрес страницы (как `characterPath` на сайте).
pub fn path(id: i64, slug: &str) -> String {
    if slug.is_empty() {
        format!("/character/{id}")
    } else {
        format!("/character/{id}-{slug}")
    }
}

/// Страницы, которые стоит отдавать поисковикам: герой популярного аниме с известной озвучкой. `only` — проверить одного персонажа.
pub async fn list(db: &PgPool, only: Option<i64>) -> Result<Vec<Listed>, sqlx::Error> {
    let floor = pages::floor(db, MediaType::Anime, TOP).await?;
    let rows: Vec<(i64, String, String)> = sqlx::query_as(concat!(
        "select c.id, c.name, md5(concat_ws('|', c.name, c.name_ru, c.name_ja, c.poster_url, c.description,
                (select string_agg(cv.person_id::text, ',' order by cv.rank, cv.person_id) from catalog.character_voices cv where cv.character_id = c.id),
                (select string_agg(concat(tv.title_id, ':', tv.person_id), ',' order by tv.title_id, tv.person_id)
                 from catalog.title_voices tv where tv.character_id = c.id)))
         from catalog.characters c
         join catalog.title_characters tc on tc.character_id = c.id join catalog.titles t on t.id = tc.title_id
         where ($1::bigint is null or c.id = $1) and t.members >= $2
           and exists (select 1 from catalog.character_voices cv where cv.character_id = c.id) and ",
        visible!("t"),
        " group by c.id order by max(t.members) desc, c.id"
    ))
    .bind(only)
    .bind(floor)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, fingerprint)| Listed::both(path(id, &slug(&name)), fingerprint))
        .collect())
}

struct Words {
    cast: &'static str,
    voice: &'static str,
    titles: &'static str,
    about: &'static str,
}

fn words(lang: Lang) -> Words {
    match lang {
        Lang::Ru => Words {
            cast: "Главные герои",
            voice: "Озвучка на японском",
            titles: "Аниме с этим персонажем",
            about: "Описание, возможны спойлеры",
        },
        Lang::En => Words {
            cast: "Main characters",
            voice: "Japanese voice",
            titles: "Anime with this character",
            about: "Description, may contain spoilers",
        },
    }
}

/// Голоса персонажа в его главном аниме: фраза говорит именно о нём. Кто там звучал, не знаем — все.
fn names(c: &CharacterCard) -> String {
    let main = c.titles.first().map(|t| t.id);
    let here = |v: &&CharacterVoice| main.is_some_and(|id| v.title_ids.contains(&id));
    let known = c.voices.iter().any(|v| here(&v));
    let names: Vec<&str> = c
        .voices
        .iter()
        .filter(|v| !known || here(v))
        .map(|v| v.name.as_str())
        .collect();
    names.join(", ")
}

/// Главное одной фразой: из какого аниме и кто озвучил. Спойлеров здесь быть не может.
fn summary(c: &CharacterCard, lang: Lang) -> String {
    let voices = names(c);
    let mut text = match (lang, c.titles.first()) {
        (Lang::Ru, Some(t)) => format!("Главный персонаж аниме «{}».", t.name),
        (Lang::En, Some(t)) => format!("A main character of {}.", t.name),
        (_, None) => String::new(),
    };
    if !voices.is_empty() {
        let _ = match lang {
            Lang::Ru => write!(text, " Озвучка на японском: {voices}."),
            Lang::En => write!(text, " Voiced in Japanese by {voices}."),
        };
    }
    text
}

/// Главные герои на странице тайтла: имя ведёт на страницу персонажа. Героев не знаем — блока нет.
pub(super) fn cast(out: &mut String, site: Site, heroes: &[CharacterBrief]) {
    if heroes.is_empty() {
        return;
    }
    let w = words(site.lang);
    let _ = write!(out, r#"<nav aria-label="{0}"><h2>{0}</h2><ul>"#, w.cast);
    for h in heroes {
        let _ = write!(
            out,
            r#"<li><a href="{}">{}</a>"#,
            esc(&site.href(&path(h.id, &h.slug))),
            esc(&h.name)
        );
        if !h.voices.is_empty() {
            let voices: Vec<&str> = h.voices.iter().map(|v| v.name.as_str()).collect();
            let _ = write!(out, ". {}: {}", w.voice, esc(&voices.join(", ")));
        }
        out.push_str("</li>");
    }
    out.push_str("</ul></nav>");
}

fn head(c: &CharacterCard, site: Site, indexed: bool) -> String {
    let title = match (site.lang, c.titles.first()) {
        (Lang::Ru, Some(t)) => format!("{} из аниме «{}»: кто озвучивает", c.name, t.name),
        (Lang::En, Some(t)) => format!("{} from {}: voice actor and roles", c.name, t.name),
        (_, None) => c.name.clone(),
    };
    let description = format!("{}. {}", c.name, summary(c, site.lang));
    let mut h = social(
        site,
        &title,
        &description,
        &path(c.id, &c.slug),
        "profile",
        indexed,
    );
    if !indexed {
        h.push_str(r#"<meta name="robots" content="noindex, follow">"#);
    }
    if let Some(image) = c.image_url.as_deref().filter(|p| p.starts_with("https://")) {
        let _ = write!(
            h,
            r#"<meta property="og:image" content="{}"><meta name="twitter:card" content="summary">"#,
            esc(image)
        );
    }
    h
}

fn body(c: &CharacterCard, site: Site) -> String {
    let w = words(site.lang);
    let mut b = format!("<article data-prerender><h1>{}</h1>", esc(&c.name));
    if c.name_orig != c.name {
        let _ = write!(b, "<p>{}</p>", esc(&c.name_orig));
    }
    if let Some(ja) = &c.name_ja {
        let _ = write!(b, r#"<p lang="ja">{}</p>"#, esc(ja));
    }
    let _ = write!(b, "<p>{}</p>", esc(&summary(c, site.lang)));
    if let Some(d) = &c.description {
        let _ = write!(
            b,
            "<details><summary>{}</summary><p>{}</p></details>",
            w.about,
            esc(d)
        );
    }
    let titles = c.titles.iter();
    links(
        &mut b,
        site,
        MediaType::Anime,
        w.titles,
        titles.map(|t| (t.id, t.slug.clone(), t.name.clone())),
    );
    for v in &c.voices {
        let label = match site.lang {
            Lang::Ru => format!("Другие главные роли: {}", v.name),
            Lang::En => format!("Other main roles of {}", v.name),
        };
        let roles = v.roles.iter();
        links(
            &mut b,
            site,
            MediaType::Anime,
            &label,
            roles.map(|r| {
                let t = &r.title;
                (t.id, t.slug.clone(), format!("{}, {}", r.name, t.name))
            }),
        );
    }
    let _ = write!(
        b,
        "<p>{}: Shikimori</p></article>",
        site.words().catalog_data
    );
    b
}

/// Все части страницы через `PAGE_SPLIT`. `indexed` — страница есть в `list`.
pub fn render(c: &CharacterCard, site: Site, indexed: bool) -> String {
    let mut crumbs = vec![(site.words().anime.to_owned(), "/anime".to_owned())];
    if let Some(t) = c.titles.first() {
        crumbs.push((t.name.clone(), page::path(MediaType::Anime, t.id, &t.slug)));
    }
    crumbs.push((c.name.clone(), path(c.id, &c.slug)));
    format!(
        "{}{PAGE_SPLIT}{}{PAGE_SPLIT}{}",
        head(c, site, indexed),
        body(c, site),
        schema::breadcrumbs(site, &crumbs)
    )
}
