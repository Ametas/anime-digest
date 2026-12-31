//! Материал для «Особенностей тайтлов» и «Под микроскопом»: находим статью, выписываем факты с цитатами и складываем в запас тем.
//! Работает в фоне заранее, поэтому выпуск не ждёт Википедию и не срывается из-за статьи без фактов.
use super::ChannelRules;
use super::{
    facts::{self, EditorialFact},
    pitch::{self, Pitch},
    search::{EditorialSearchStep, EditorialSearchTrouble, Progress},
    topics::{self, Claim},
    wikipedia::Wikipedia,
    *,
};
use crate::services::{
    channel_voice,
    providers::{Call, MediaType, Registry},
};

/// Меньше фактов на пост не хватит.
const MIN_FACTS: usize = 3;
/// Сколько тайтлов проверяем за проход: у многих статьи нет, и модель на них не тратится.
const TRIES: usize = 25;
/// Сколько статей за проход читает модель: это уже стоит денег.
const READS: usize = 12;
/// Какой оценки редактора достаточно. Объяснению приёма не нужно быть байкой, а подробность о тайтле должна зацепить и того, кто его не смотрел.
const STORY: i32 = 4;
const EXPLANATION: i32 = 3;
/// Сколько ждём каждую модель: поиск идёт в фоне, и выпуски от него не зависят.
pub(super) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(150);

/// Внешние источники, из которых редакция собирает факты.
pub struct Research {
    wiki: Wikipedia,
    sources: Registry,
}

impl Research {
    pub fn new(wiki: Wikipedia, sources: Registry) -> Self {
        Self { wiki, sources }
    }

    pub(super) fn sources(&self) -> &Registry {
        &self.sources
    }
}

const DETAILS: &str = "Нужны факты о том, как это аниме создавали: замысел, решения режиссёра и сценаристов, дизайн, анимация, музыка, озвучка, трудности и сроки. \
Статья длинная, прочти её целиком. Если о создании мало, подойдёт то, чем тайтл известен помимо сюжета: влияние, необычный показ, традиции зрителей. \
Важны причины и последствия: почему так решили и что вышло. Не выписывай титры и справку, если за ними нет истории: кто исполняет песни и озвучивает, какая студия, \
кто лицензировал, даты и каналы показа, число серий, выпуски на дисках. Лучше вернуть пустой список, чем такие факты. Имена людей и студий пиши по-русски, если уверен в написании, иначе латиницей, как в источнике.";
const SCOPE: &str = "Нужны факты, которые объясняют явление: откуда взялось, как устроено, почему так делают, чем отличается от похожего. Выбирай конкретные и неожиданные. \
Имена и термины пиши по-русски, если уверен в написании, иначе латиницей, как в источнике.";

#[derive(Deserialize)]
struct Idea {
    /// Название статьи английской Википедии.
    article: String,
    question: String,
    angle: String,
}

const IDEAS: &str = "Ты — редактор телеграм-канала об аниме. Предложи темы для рубрики «Аниме под микроскопом»: короткое объяснение, как устроено аниме и почему. \
Подходят приёмы анимации и режиссуры, жанры и поджанры, форматы выпуска, профессии, термины индустрии, сюжетные и визуальные штампы. Не подходят отдельные тайтлы, \
люди, студии, 18+. Для каждой темы укажи существующую статью английской Википедии, где она разобрана: точное название, без адреса. Вопрос — заголовок поста по-русски до \
ста знаков, угол — одно предложение, что именно объяснить. Ответь только массивом JSON без пояснений: \
[{\"article\":\"…\",\"question\":\"…\",\"angle\":\"…\"}].";

/// Готовый материал темы.
struct Material {
    question: String,
    angle: String,
    source: String,
    title: Option<i64>,
    /// Пустой список — статья не подошла.
    facts: Vec<EditorialFact>,
}

/// Темы «Под микроскопом»: предлагает модель, но до владельца доходят только подтверждённые статьёй.
pub(super) async fn microscope(
    db: &PgPool,
    rubric: EditorialRubric,
    claim: &Claim,
    r: &Research,
    progress: &mut Progress<'_>,
) -> anyhow::Result<()> {
    let known = topics::known(db, rubric).await?;
    let mut text = "Нужно тем: 4.".to_owned();
    if !known.is_empty() {
        text.push_str(&format!(
            "\nЭти темы уже были, не повторяй ни их, ни похожие:\n— {}",
            known.join("\n— ")
        ));
    }
    let ideas = rubric.channel().pick(IDEAS, manga_tasks::IDEAS);
    let system = vec![ideas.into(), claim.prompt.clone()];
    let answer = channel_voice::ask_within(PATIENCE, &claim.llm, &claim.model, system, text)
        .await
        .map_err(|s| EditorialSearchStep::Ideas.trouble(s))?;
    let mut missing = claim.want;
    for idea in facts::json_items::<Idea>(&answer).into_iter().take(4) {
        if missing <= 0 {
            break;
        }
        let ok = topics::plain_line(&idea.question, 10, 200)
            && topics::plain_line(&idea.angle, 5, 400)
            && topics::plain_line(&idea.article, 2, 200);
        if !ok || topics::repeated(&mut *db.acquire().await?, rubric, &idea.question).await? {
            continue;
        }
        progress.check(&idea.question).await?;
        let article = r.wiki.article("en", &idea.article).await?;
        if let Some(a) = &article
            && topics::read_before(db, rubric, &a.url).await?
        {
            progress.verdict(EditorialSearchVerdict::Known).await?;
            continue;
        }
        let text = article.as_ref().and_then(|a| a.full());
        let subject = format!("{} {}", idea.question, idea.angle);
        let (found, verdict) = match learn(claim, rubric, SCOPE, &subject, EXPLANATION, text).await
        {
            Ok(read) => read,
            Err(trouble) => {
                progress.stumble(trouble).await?;
                continue;
            }
        };
        // угол темы видит и одобряет владелец, поэтому его не меняем
        let found = found.map(|p| p.facts).unwrap_or_default();
        missing -= i64::from(!found.is_empty());
        let material = Material {
            question: idea.question,
            angle: idea.angle,
            source: article.map_or(idea.article, |a| a.url),
            title: None,
            facts: found,
        };
        store(db, rubric, claim.auto, material).await?;
        progress.verdict(verdict).await?;
    }
    Ok(())
}

/// Тайтлы «Особенностей» выбирает система: заметные, хорошо оценённые, начало истории. Одобряется сразу готовый пост.
pub(super) async fn details(
    db: &PgPool,
    rubric: EditorialRubric,
    claim: &Claim,
    r: &Research,
    progress: &mut Progress<'_>,
) -> anyhow::Result<()> {
    let Some(provider) = r.sources.get("shikimori") else {
        return Ok(());
    };
    let channel = rubric.channel();
    let media = channel.pick(MediaType::Anime, MediaType::Manga);
    let focus = channel.pick(DETAILS, manga_tasks::DETAILS);
    let mut missing = claim.want;
    let mut reads = 0;
    for (id, name, external) in candidates(db, rubric).await? {
        if missing <= 0 || reads >= READS {
            break;
        }
        progress.check(&name).await?;
        let links = provider.articles(media, Call::worker(), &external).await?;
        // английские статьи о производстве подробнее, русская — запасная
        let mut links: Vec<_> = links.into_iter().filter(|l| !l.contains("//ja.")).collect();
        links.sort_by_key(|l| !l.contains("//en."));
        let (mut source, mut text) = (String::new(), None);
        for link in links {
            if let Some(article) = r.wiki.by_url(&link).await? {
                (source, text) = (article.url.clone(), article.full());
            }
            if text.is_some() {
                break;
            }
        }
        reads += usize::from(text.is_some());
        let (found, verdict) = match learn(claim, rubric, focus, &name, STORY, text).await {
            Ok(read) => read,
            Err(trouble) => {
                progress.stumble(trouble).await?;
                continue;
            }
        };
        missing -= i64::from(found.is_some());
        let (facts, angle) = found.map(|p| (p.facts, p.hook)).unwrap_or_default();
        let material = Material {
            question: name,
            angle,
            source,
            title: Some(id),
            facts,
        };
        store(db, rubric, claim.auto, material).await?;
        progress.verdict(verdict).await?;
    }
    Ok(())
}

// Дешёвые условия и перемешивание — заранее: франшизу проверяем только у первых подошедших, а не у всего каталога.
async fn candidates(
    db: &PgPool,
    rubric: EditorialRubric,
) -> Result<Vec<(i64, String, String)>, sqlx::Error> {
    sqlx::query_as(concat!(
        "with ranked as (
      select t.id,percent_rank() over (order by t.members) as popularity from catalog.titles t
      where t.media_type=$2 and t.members>0 and ",
        visible_any!("t"),
        "), known as materialized (
      select title_id,lower(question) as name from hub.editorial_topics where rubric=$3),
      fit as materialized (
      select t.id,coalesce(nullif(t.name_ru,''),t.name_orig) as name,x.external_id
      from ranked r join catalog.titles t on t.id=r.id
      join catalog.title_external_ids x on x.title_id=t.id and x.provider='shikimori' and x.media_type=$2
      where r.popularity>=0.8 and t.score>=7 and (t.kind in ('tv','movie','ona','ova') and t.release_status='released'
        or t.kind in ('manga','manhwa','manhua') and t.release_status<>'anons')),
      mixed as materialized (select * from fit order by random())
      select t.id,m.name,m.external_id from mixed m join catalog.titles t on t.id=m.id
      where not exists(select from known k where k.title_id=t.id or k.name=lower(m.name)) and not ",
        anime_api::sequel!(),
        " limit $1"
    ))
    .bind(TRIES as i64)
    .bind(rubric.channel())
    .bind(rubric)
    .fetch_all(db)
    .await
}

/// Читает статью и ищет в фактах историю. Пусто — поста не выйдет, причина в вердикте. Ошибка — модель не ответила: статью ещё прочитаем, помечать её рано.
async fn learn(
    claim: &Claim,
    rubric: EditorialRubric,
    focus: &str,
    subject: &str,
    least: i32,
    text: Option<String>,
) -> Result<(Option<Pitch>, EditorialSearchVerdict), EditorialSearchTrouble> {
    let Some(text) = text else {
        return Ok((None, EditorialSearchVerdict::NoText));
    };
    let found = facts::extract(
        &claim.llm,
        &claim.reader,
        rubric.channel(),
        focus,
        &text,
        PATIENCE,
    )
    .await
    .map_err(|s| EditorialSearchStep::Reading.trouble(s))?;
    if found.len() < MIN_FACTS {
        return Ok((None, EditorialSearchVerdict::FewFacts));
    }
    let story = pitch::choose(claim, rubric.channel(), subject, &found, least, PATIENCE)
        .await
        .map_err(|s| EditorialSearchStep::Choosing.trouble(s))?;
    let verdict = if story.is_some() {
        EditorialSearchVerdict::Found
    } else {
        EditorialSearchVerdict::Dull
    };
    Ok((story, verdict))
}

async fn store(
    db: &PgPool,
    rubric: EditorialRubric,
    auto: bool,
    m: Material,
) -> anyhow::Result<()> {
    let state = match rubric {
        _ if m.facts.is_empty() => "empty",
        // тайтлы «Особенностей» одобрять нечего: решают по готовому посту
        r if r.is(EditorialRubric::Details) => "approved",
        _ if auto => "approved",
        _ => "proposed",
    };
    tracing::info!(rubric = rubric.code(), state, facts = m.facts.len(), source = %m.source, "editorial research");
    let topic = topics::NewTopic {
        rubric,
        question: m.question,
        angle: m.angle,
        options: vec![],
        state,
        facts: m.facts,
        source: Some(m.source).filter(|s| !s.is_empty()),
        title_id: m.title,
    };
    let mut tx = db.begin().await?;
    topics::insert(&mut tx, topic).await?;
    tx.commit().await?;
    Ok(())
}
