//! Карусель поста: после обложки — слайд на каждый тайтл с кадром, названием, годом и оценкой. Кадр выбирают две модели (`services::shots`), не выбрали
//! или кадров нет — на слайде постер. Без слайдов пост остаётся прежним, поэтому сбой здесь выпуск не задерживает.
//!
//! Слайды есть у рубрик аниме со списком тайтлов и только у постов с превью: спойлер модель не узнает, а отсев неприличного не
//! проверен, поэтому кадры до канала должен увидеть человек. «Сразу в канал» выходит без превью и с одной обложкой.
use std::collections::HashMap;

use tokio::task::JoinSet;

use super::{
    posters::framed,
    preparation::Job,
    titles::{Facts, Title},
    *,
};
use crate::services::{
    arena::{frames::picker_models, settings::effort_of},
    channel_runtime, images,
    providers::{Call, Registry, Screenshot},
    shots::{self, MIN_FRAMES, PATIENCE, Picked, Shot},
};

/// Действие модератора: оставить пост и заменить кадры.
pub(super) const REFRAME: &str = "reframe";

pub(super) fn wanted(job: &Job) -> bool {
    job.reviewed && illustrated(job.rubric)
}

/// Рубрики со списком тайтлов аниме. У манги кадров нет, карусель из одних постеров ей не нужна.
fn illustrated(rubric: EditorialRubric) -> bool {
    use EditorialRubric::{Binge, Focus, Hidden, Weekend};
    matches!(rubric, Binge | Focus | Hidden | Weekend)
}

#[derive(Default)]
pub(super) struct Slides {
    pub images: Vec<Vec<u8>>,
    /// Справка модератору: кто выбрал кадры.
    pub note: Option<String>,
}

/// Обложка поста становится первым слайдом карусели.
pub(super) fn carousel(markdown: &str, slides: usize) -> String {
    const COVER: &str = "![](tg://photo?id=cover)";
    if slides == 0 {
        return markdown.to_owned();
    }
    let rest: String = (1..=slides)
        .map(|n| format!("![](tg://photo?id=slide{n})\n"))
        .collect();
    markdown.replacen(
        COVER,
        &format!("<tg-slideshow>\n\n{COVER}\n{rest}\n</tg-slideshow>"),
        1,
    )
}

/// Кто выбирает: модель с её усилием.
type Judge = (ModelSpec, Option<String>);

/// Кадр тайтла по ответам обеих моделей; они отвечают одновременно.
async fn pick(
    llm: Llm,
    judges: [Option<Judge>; 2],
    title: String,
    shots: Vec<Shot>,
    base: Option<String>,
) -> Option<(Shot, Picked)> {
    if shots.len() < MIN_FRAMES || judges.iter().all(Option::is_none) {
        return None;
    }
    let frames = shots::pictures(&shots, base.as_deref()).await;
    if frames.len() < MIN_FRAMES {
        return None;
    }
    let ask = async |judge: &Option<Judge>| {
        let (model, effort) = judge.as_ref()?;
        match shots::choose(&llm, model, effort.clone(), &title, frames.clone()).await {
            Ok(choice) => Some(choice),
            Err(err) => {
                tracing::warn!(model = model.id, title, err, "slide frame is not chosen");
                None
            }
        }
    };
    let (main, second) = tokio::join!(ask(&judges[0]), ask(&judges[1]));
    let (id, by) = shots::decide(main.as_ref(), second.as_ref())?;
    shots.into_iter().find(|s| s.id == id).map(|s| (s, by))
}

/// Кадры, которых в этом посте ещё не было; кончились — снова все.
fn fresh(all: &[Screenshot], shown: &[String]) -> Vec<Shot> {
    let left: Vec<Screenshot> = all
        .iter()
        .filter(|s| !shown.contains(&s.id))
        .cloned()
        .collect();
    shots::spread(if left.len() < MIN_FRAMES { all } else { &left })
}

/// Кадры источника по id тайтла каталога.
async fn screenshots(
    db: &PgPool,
    sources: &Registry,
    titles: &[Title],
) -> anyhow::Result<HashMap<i64, Vec<Screenshot>>> {
    let links: Vec<(i64, String)> = sqlx::query_as(
        "select distinct on (title_id) title_id, external_id from catalog.title_external_ids
         where provider=$1 and media_type='anime' and title_id=any($2) order by title_id, id",
    )
    .bind(shots::SOURCE)
    .bind(titles.iter().map(|t| t.id).collect::<Vec<_>>())
    .fetch_all(db)
    .await?;
    let Some(source) = sources.get(shots::SOURCE) else {
        return Ok(HashMap::new());
    };
    let ids: Vec<String> = links.iter().map(|l| l.1.clone()).collect();
    let mut found = source.screenshots(Call::worker(), &ids).await?;
    Ok(links
        .into_iter()
        .filter_map(|(title, external)| Some((title, found.remove(&external)?)))
        .collect())
}

/// Подпись под названием и оценка. У премьеры и финала важна дата, а не год с оценкой.
fn caption(title: &Title) -> (String, String) {
    if let Some(event) = title.event.label() {
        return (event, String::new());
    }
    let year = title.year.map(|y| y.to_string()).unwrap_or_default();
    (year, title.score_text().unwrap_or_default())
}

/// Слайд с кадром или постером; `None` — картинка не открылась.
async fn render(
    bin: &str,
    author: &str,
    title: &Title,
    kind: &str,
    data: Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    let (label, score) = caption(title);
    let args = ["--slide", kind, author, &title.name, &label, &score];
    channel_runtime::cover(bin, &args, &framed(&data?))
        .await
        .ok()
}

fn note(judges: &[Option<Judge>; 2], by: &[Option<Picked>]) -> String {
    let name = |i: usize| {
        judges[i]
            .as_ref()
            .map_or("—", |j: &Judge| j.0.model.as_str())
    };
    let count = |p: Option<Picked>| by.iter().filter(|b| **b == p).count();
    let mut parts: Vec<String> = [
        (count(Some(Picked::Both)), "выбрали обе модели".to_owned()),
        (count(Some(Picked::Main)), format!("выбрала {}", name(0))),
        (count(Some(Picked::Second)), format!("выбрала {}", name(1))),
        (count(None), "постер вместо кадра".to_owned()),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, what)| format!("{n} — {what}"))
    .collect();
    if judges.iter().all(Option::is_none) {
        parts
            .push("модели для кадров не выбраны (админка, «Модели» → «Проверка на кадрах»)".into());
    }
    format!("🎞 Слайды: {}.", parts.join(", "))
}

pub(super) async fn make(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    sources: &Registry,
    job: &Job,
) -> anyhow::Result<Slides> {
    let titles = Facts::read(&job.facts)?.titles;
    let sqlx::types::Json(mut shown): sqlx::types::Json<HashMap<i64, Vec<String>>> =
        sqlx::query_scalar("select shown_frames from hub.editorial_posts where id=$1")
            .bind(job.id)
            .fetch_one(db)
            .await?;
    let llm = registry::load(db, llm)
        .await?
        .tagged("channel")
        .within(PATIENCE);
    let mut judges: [Option<Judge>; 2] = [None, None];
    for (judge, model) in judges.iter_mut().zip(picker_models(db, &llm).await?) {
        if let Some(model) = model {
            let effort = effort_of(db, &model.id).await?;
            *judge = Some((model, effort));
        }
    }
    let mut found = screenshots(db, sources, &titles)
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(id=job.id,error=%err,"no screenshots for the slides");
            HashMap::new()
        });
    let base = shots::base(sources.config());
    let mut asks = JoinSet::new();
    for (i, t) in titles.iter().enumerate() {
        let all = found.remove(&t.id).unwrap_or_default();
        let shots = fresh(&all, shown.get(&t.id).map_or(&[], Vec::as_slice));
        let choice = pick(
            llm.clone(),
            judges.clone(),
            t.name.clone(),
            shots,
            base.clone(),
        );
        asks.spawn(async move { (i, choice.await) });
    }
    let mut chosen = vec![None; titles.len()];
    while let Some(done) = asks.join_next().await {
        let (i, choice) = done?;
        chosen[i] = choice;
    }
    let client = images::client(std::time::Duration::from_secs(20))?;
    let (mut slides, mut by) = (Vec::new(), Vec::new());
    for (t, choice) in titles.iter().zip(chosen) {
        let mut slide = None;
        if let Some((shot, picked)) = choice {
            let data = images::fetch_from(client.clone(), shot.url, base.as_deref()).await;
            slide = render(bin, &job.author, t, "frame", data).await;
            if slide.is_some() {
                shown.entry(t.id).or_default().push(shot.id);
                by.push(Some(picked));
            }
        }
        if slide.is_none() {
            let src = t.poster.clone().unwrap_or_default();
            let data = images::fetch_from(client.clone(), src, base.as_deref()).await;
            slide = render(bin, &job.author, t, "poster", data).await;
            if slide.is_some() {
                by.push(None);
            }
        }
        slides.extend(slide);
    }
    sqlx::query("update hub.editorial_posts set shown_frames=$2 where id=$1")
        .bind(job.id)
        .bind(sqlx::types::Json(shown))
        .execute(db)
        .await?;
    Ok(Slides {
        note: Some(note(&judges, &by)),
        images: slides,
    })
}

/// «Другие кадры»: новая версия с тем же текстом, автором и обложкой. Готовый текст в очереди — знак, что собрать надо только слайды.
pub(super) async fn reframe(
    conn: &mut PgConnection,
    id: i64,
    revision: i32,
) -> Result<(), sqlx::Error> {
    recovery::pin(conn, id, revision, false).await?;
    // порядок важен: незаменённая версия у выпуска одна, а обложку копируем из прежней
    for query in [
        "update hub.editorial_versions set state='superseded' where id=$1 and revision=$2",
        // человек вмешался: новую версию сам пост без него уже не выпустит
        "update hub.editorial_posts set auto=false where id=$1 and $2>0",
        "insert into hub.editorial_versions(id,revision,author,model,prompt,note,cover,caption,markdown,remark,generated,echo,reaction,reaction_verdict,pose)
         select id,revision+1,author,model,prompt,note,cover,caption,markdown,remark,generated,echo,reaction,reaction_verdict,pose
         from hub.editorial_versions where id=$1 and revision=$2",
        "update hub.editorial_versions set cover=null,slides='{}' where id=$1 and revision=$2",
    ] {
        sqlx::query(query)
            .bind(id)
            .bind(revision)
            .execute(&mut *conn)
            .await?;
    }
    wake(conn).await
}

#[cfg(test)]
mod tests {
    use super::{
        super::titles::{Event, tests::title},
        *,
    };

    #[test]
    fn only_anime_lists_are_illustrated() {
        let with: Vec<_> = EditorialRubric::ALL
            .iter()
            .filter(|r| illustrated(**r))
            .map(|r| r.code())
            .collect();
        assert_eq!(with, ["binge", "focus", "hidden", "weekend"]);
    }

    #[test]
    fn a_dated_event_replaces_the_year_and_the_score() {
        let mut t = title("Тайна");
        (t.year, t.score) = (Some(2011), Some(9.07));
        assert_eq!(caption(&t), ("2011".to_owned(), "9.1".to_owned()));
        t.event = Event {
            day: chrono::NaiveDate::from_ymd_opt(2026, 12, 31),
            premiere: true,
        };
        let (label, score) = caption(&t);
        assert_eq!(label, "Премьера в четверг, 31 декабря");
        assert_eq!(score, "");
    }

    #[test]
    fn the_cover_becomes_the_first_slide() {
        let post = "![](tg://photo?id=cover)\n\n**Заголовок**";
        assert_eq!(carousel(post, 0), post);
        assert_eq!(
            carousel(post, 2),
            "<tg-slideshow>\n\n![](tg://photo?id=cover)\n![](tg://photo?id=slide1)\n![](tg://photo?id=slide2)\n\n</tg-slideshow>\n\n**Заголовок**"
        );
    }

    #[test]
    fn shown_frames_are_skipped_until_too_few_are_left() {
        let all: Vec<Screenshot> = (0..8)
            .map(|i| Screenshot {
                id: i.to_string(),
                url: String::new(),
                preview: String::new(),
            })
            .collect();
        let shown = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let ids = |list: Vec<Shot>| list.into_iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(
            ids(fresh(&all, &shown(&["2", "5"]))),
            ["0", "1", "3", "4", "6", "7"]
        );
        assert_eq!(fresh(&all, &shown(&["1", "2", "3"])).len(), 8);
        assert!(fresh(&[], &[]).is_empty());
    }
}
