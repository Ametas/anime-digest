//! Посты на проверенных фактах: «Новости», «Особенности тайтлов» и «Под микроскопом». Маскот пересказывает факты в своём характере.
//! Источник в посте не указываем (решение владельца 22.12.2026): ссылка и цитаты приходят модератору отдельным сообщением.
use super::ChannelRules;
use super::{
    card::{DIVIDER, Site},
    facts::{self, EditorialFact},
    preparation::{Edition, Job},
    rubric::Snapshot,
    thoughts::{NoVoice, compose},
    titles::{Title, editorial_title_cols},
    topics, *,
};
use crate::services::{
    catalog::excerpt,
    channel_role,
    channel_voice::{self, escape, signature},
};

/// Снимок выпуска. Тайтл лежит в `titles`, как у остальных рубрик.
#[derive(Serialize, Deserialize)]
struct Story {
    /// О чём пост: название темы, тайтла или заголовок новости.
    subject: String,
    #[serde(default)]
    angle: String,
    #[serde(default)]
    titles: Vec<Title>,
    /// У новости появляются при первой подготовке, у остальных готовы заранее.
    #[serde(default)]
    facts: Vec<EditorialFact>,
    source: Option<String>,
    /// Исходный текст новости, за ней — недавние новости о той же истории.
    text: Option<String>,
    /// Справка из каталога: её собрал код, цитат к ней нет.
    #[serde(default)]
    background: Vec<String>,
}

pub(super) const FORM: &str = "Используй только факты из сообщения: ничего не добавляй о создании, датах, людях, наградах и сюжете, не меняй числа и имена, \
предположение оставляй предположением. Чувства, сравнения, шутки и мелочи из своего быта можно, выдуманные события вокруг аниме нельзя. \
Не здоровайся, не подписывайся, не упоминай источник. Без спойлеров, ссылок, хэштегов, эмодзи и разметки.";

/// Правила ответа: заголовок, затем части, которые перечисляет задание рубрики.
fn form() -> String {
    format!(
        "Первая строка — заголовок поста до восьмидесяти знаков, без точки в конце и без меток. {}{FORM}",
        prose::MARKS
    )
}
const NEWS: &str = "Ты пишешь новость в телеграм-канал об аниме в своём характере, по-русски. Читатель должен узнать всё, что известно, и не искать подробности сам. \
Части поста по порядку. Главная мысль: что объявили, одной фразой. Список из двух-шести пунктов, только сухие факты, с подписями только из этого набора: \
«Премьера», «Показ», «Студия», «Режиссёр», «Сценарий», «Музыка», «Дизайн персонажей», «В ролях», «Серий», «Анонс»; например «- Премьера: 4 июня, японские кинотеатры». \
Подписи-вопросы вроде «Где» и «Когда» не используй, пункт без факта пропускай. Подзаголовок и абзац до трёхсот знаков: что показали, какую часть истории возьмут, что стало известно раньше. Подзаголовок и абзац до \
трёхсот знаков для тех, кто не следит: о чём эта история и что уже выходило, это есть в справке; список частей подряд не переписывай. Последняя фраза: что ты об этом думаешь, просто и по-своему, без вывода для всех. \
Одно и то же дважды не говори: подробностей для части нет — пропусти её. ";
pub(super) const DETAILS: &str = "Ты пишешь пост в рубрику «Особенности тайтлов» телеграм-канала об аниме: одну историю о том, как делали этот тайтл или чем он прославился. \
Факты уже отобраны под неё, в сообщении сказано, в чём соль. Рассказывай по-русски, в своём характере, а не перечисляй. \
Пиши так, чтобы зацепило и того, кто тайтл не смотрел. \
Части поста по порядку. Главная мысль: самое неожиданное, одной фразой. Два подзаголовка, под каждым абзац до трёхсот знаков: сначала что задумали или что случилось, \
потом почему и чем обернулось. Последняя фраза: что ты об этом думаешь, просто и по-своему, без вывода для всех. Не больше двух имён на весь пост, остальных называй по роли: режиссёр, композитор. \
Латиницей имена не пиши. Абзац вида «песню исполняет такой-то, снято на такой-то студии» — провал. ";
pub(super) const MICROSCOPE: &str = "Ты пишешь пост в рубрику «Аниме под микроскопом» телеграм-канала об аниме: просто объясни, как что-то устроено и почему. \
Расскажи по-русски, в своём характере, понятно для новичка. \
Части поста по порядку. Главная мысль: прямой ответ на вопрос заголовка одной фразой, без терминов. Два подзаголовка, под каждым абзац до трёхсот знаков: сначала как это \
устроено и зачем, потом живой пример. Последняя фраза: что ты об этом думаешь, просто и по-своему, без вывода для всех. Термин объясняй сразу, простыми словами. Веди одну мысль от причины к следствию, не перечисляй факты списком и не старайся вместить все. Не больше двух имён на весь пост. ";
const NEWS_FOCUS: &str = "Нужны все факты новости, ничего существенного не пропускай: что объявлено и для какого тайтла, дата или сезон, где покажут, студия, режиссёр, \
сценарист, композитор, актёры и их роли, где об этом объявили, что показали в тизере или на постере, какую часть первоисточника экранизируют, сколько серий. \
После основной новости могут идти прежние с датой: из них бери только то, чего нет в основной. Если они расходятся, верь более поздней. Названия пиши так, как в источнике.";

/// Новости, о которых пишем: событие, а не очередной трейлер или постер.
const TAGS: &[&str] = &[
    "анонс",
    "продолжение",
    "премьера",
    "дата_показа",
    "месяц_показа",
    "адаптация",
    "фильм",
    "перезапуск",
];
/// Какую новость берём.
struct Wanted {
    tags: &'static [&'static str],
    /// Столько дней новость ещё новость: окно накрывает промежуток между выпусками.
    days: i32,
    /// Место тайтла по известности от 0 до 1.
    fame: f64,
}

fn wanted(channel: EditorialChannel) -> Wanted {
    let anime = Wanted {
        tags: TAGS,
        days: 4,
        fame: 0.6,
    };
    // новостей о манге около двух в неделю, а в каталоге и так только известная
    let manga = Wanted {
        tags: manga_tasks::NEWS_TAGS,
        days: 7,
        fame: 0.3,
    };
    channel.pick(anime, manga)
}

/// Самая заметная новость за последние дни. Популярность берём по франшизе: у только что анонсированного сезона зрителей ещё нет.
pub(super) async fn collect_news(
    conn: &mut PgConnection,
    channel: EditorialChannel,
    day: NaiveDate,
) -> Result<Option<Snapshot>, sqlx::Error> {
    #[derive(FromRow)]
    struct Row {
        #[sqlx(flatten)]
        title: Title,
        provider: String,
        news_id: i64,
        news_title: String,
        body: String,
        url: String,
    }
    let wanted = wanted(channel);
    let row: Option<Row> = sqlx::query_as(concat!(
        "with ranked as (
      select t.id,percent_rank() over (order by t.members) as popularity from catalog.titles t
      where t.media_type=$4 and ",
        visible_any!("t"),
        "), fresh as (
      select n.*,x.title_id,greatest(
          (select popularity from ranked where id=x.title_id),
          (select max(r.popularity) from catalog.franchise_titles own join catalog.franchise_titles o using(franchise_id)
           join ranked r on r.id=o.title_id where own.title_id=x.title_id)) as fame
      from hub.editorial_news n
      join catalog.title_external_ids x on x.provider=n.provider and x.media_type=n.media_type and x.external_id=n.anime_id
      where n.media_type=$4 and n.post_id is null and n.tags && $2 and char_length(n.body) between 60 and 4000
      and n.published_at>=($1::date-$3::int)::timestamp at time zone 'Europe/Moscow'
      and n.published_at<($1::date+1)::timestamp at time zone 'Europe/Moscow'
      and not exists(select from hub.editorial_news used join hub.editorial_posts p on p.id=used.post_id
          where used.provider=n.provider and used.media_type=n.media_type and used.anime_id=n.anime_id and p.day>$1::date-14))
      select ",
        editorial_title_cols!(),
        ",n.provider,n.id as news_id,n.title as news_title,n.body,n.url
      from fresh n join catalog.titles t on t.id=n.title_id
      where (n.fame>=$5 or n.comments>=25) and ",
        visible_any!("t"),
        " order by n.fame desc nulls last,n.comments desc,n.id desc limit 1"
    ))
    .bind(day)
    .bind(wanted.tags)
    .bind(wanted.days)
    .bind(channel)
    .bind(wanted.fame)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(mut r) = row else { return Ok(None) };
    let background = background::of(conn, r.title.id).await?;
    let earlier =
        background::earlier(conn, channel, r.title.id, &r.provider, r.news_id, day).await?;
    r.title.about = None;
    let text = [vec![r.body], earlier].concat().join("\n\n");
    Ok(Some(Snapshot {
        news: Some((r.provider, r.news_id)),
        ..Snapshot::new(
            vec![],
            serde_json::json!(Story {
                subject: r.news_title,
                angle: String::new(),
                titles: vec![r.title],
                facts: vec![],
                source: Some(r.url),
                text: Some(text),
                background,
            }),
        )
    }))
}

/// «Особенности» и «Под микроскопом»: следующая тема из запаса.
pub(super) async fn collect(
    conn: &mut PgConnection,
    rubric: EditorialRubric,
    target: Target,
) -> Result<Option<Snapshot>, sqlx::Error> {
    let test = !target.live();
    let Some(topic) = topics::next(conn, rubric, test).await? else {
        return Ok(None);
    };
    let mut titles: Vec<Title> = sqlx::query_as(concat!(
        "select ",
        editorial_title_cols!(),
        " from catalog.titles t where t.id=$1 and ",
        visible_any!("t")
    ))
    .bind(topic.title_id)
    .fetch_all(conn)
    .await?;
    titles.iter_mut().for_each(|t| t.about = None);
    Ok(Some(Snapshot {
        topic: Some(topic.id),
        ..Snapshot::new(
            vec![],
            serde_json::json!(Story {
                subject: topic.question,
                angle: topic.angle,
                titles,
                facts: topic.facts,
                source: topic.source,
                text: None,
                background: vec![],
            }),
        )
    }))
}

/// Цитаты для модератора, если рубрика построена на фактах.
pub(super) fn evidence(rubric: EditorialRubric, raw: &serde_json::Value) -> Option<String> {
    use EditorialRubric::*;
    if !matches!(rubric.twin(), Some(News | Details | Microscope)) {
        return None;
    }
    let story = Story::deserialize(raw).ok()?;
    let mut text = facts::evidence(&story.facts, story.source.as_deref());
    if !story.background.is_empty() {
        // описание есть на странице тайтла, модератору хватит начала
        let lines: Vec<_> = story
            .background
            .iter()
            .map(|l| excerpt::cut(l, 250))
            .collect();
        text.push_str(&format!("\n\nИз нашего каталога:\n{}", lines.join("\n")));
    }
    Some(text)
}

pub(super) async fn prepare(
    db: &PgPool,
    llm: &Llm,
    bin: &str,
    site: Option<Site<'_>>,
    job: &Job,
) -> anyhow::Result<Edition> {
    let mut story = Story::deserialize(&job.facts)?;
    let mut saved = None;
    let channel = job.rubric.channel();
    if let Some(text) = story.text.as_ref().filter(|_| story.facts.is_empty()) {
        let (llm, model) = job.reader(db, llm).await.ok_or(NoVoice)?;
        let source = format!("{}\n{text}", story.subject);
        story.facts = facts::extract(
            &llm,
            &model,
            channel,
            channel.pick(NEWS_FOCUS, manga_tasks::NEWS_FOCUS),
            &source,
            channel_voice::TIMEOUT,
        )
        .await
        .unwrap_or_default();
        // факты сохраняем в снимок: правка и смена автора работают по ним же, и модератор видит цитаты
        saved = Some(serde_json::json!(story));
    }
    if story.facts.is_empty() {
        return Err(NoVoice.into());
    }
    let (task, headline) = match job.rubric.twin() {
        Some(EditorialRubric::News) => (channel.pick(NEWS, manga_tasks::NEWS), NoteSection::News),
        Some(EditorialRubric::Microscope) => (MICROSCOPE, NoteSection::Microscope),
        _ => (DETAILS, NoteSection::Details),
    };
    let text = compose(
        db,
        llm,
        job,
        &format!("{}{task}{}", channel_role::tells(job.mascot()?), form()),
        story.brief(),
        None,
        |t| split(t).is_some(),
    )
    .await?;
    let (title, body) = split(&text).ok_or(NoVoice)?;
    let author = job.mascot()?;
    let cover = titles::cover(bin, job, headline.cover(channel), title, &story.titles).await?;
    let (plain, rich) = render(title, body, story.titles.first(), author, site);
    Ok(Edition {
        cover: Some(cover),
        plain,
        rich,
        generated: true,
        remark: None,
        essay: Some(body.to_owned()),
        facts: saved,
    })
}

impl Story {
    fn brief(&self) -> String {
        let mut text = format!("Тема: {}\n", self.subject);
        if !self.angle.is_empty() {
            text.push_str(&format!("В чём соль: {}\n", self.angle));
        }
        if let Some(t) = self.titles.first() {
            text.push_str(&format!("Тайтл: «{}»\n", t.name));
        }
        text.push_str(&format!("Факты:\n{}", facts::brief(&self.facts)));
        if !self.background.is_empty() {
            text.push_str(&format!("\n\nСправка:\n{}", self.background.join("\n")));
        }
        text
    }
}

/// Заголовок и текст ответа модели.
fn split(text: &str) -> Option<(&str, &str)> {
    let (title, body) = text.split_once("\n\n")?;
    let title = title.trim().trim_end_matches('.');
    ((5..=100).contains(&title.chars().count()) && body.chars().count() >= 80)
        .then_some((title, body))
}

fn render(
    title: &str,
    body: &str,
    about: Option<&Title>,
    author: Mascot,
    site: Option<Site<'_>>,
) -> (String, String) {
    let (text, marked) = prose::render(body);
    let mut plain = format!("{title}\n\n{text}");
    let mut rich = format!(
        "![](tg://photo?id=cover)\n\n**{}**\n\n{marked}",
        escape(title)
    );
    // единственная ссылка поста ведёт на страницу тайтла нашего сайта
    if let Some(t) = about {
        let (p, r) = t.card(site, true);
        plain.push_str(&format!("\n\n{p}"));
        rich.push_str(&format!("{DIVIDER}{r}"));
    }
    let (sign, table) = signature(author);
    (format!("{plain}\n\n{sign}"), format!("{rich}\n\n{table}"))
}

#[cfg(test)]
mod tests {
    use super::{super::titles::tests::title, *};

    #[test]
    fn the_answer_needs_a_headline_and_a_body() {
        let body = "Абзац текста, который достаточно длинный, чтобы считаться постом, а не обрывком. Ещё немного слов.";
        assert_eq!(
            split(&format!("Заголовок.\n\n{body}")),
            Some(("Заголовок", body))
        );
        assert_eq!(split(body), None);
        assert_eq!(split("Заголовок\n\nКоротко"), None);
        assert_eq!(split(&format!("{}\n\n{body}", "а".repeat(101))), None);
    }

    #[test]
    fn the_post_has_one_link_and_no_source() {
        let t = title("Союз");
        let story = Story {
            subject: "Анонс".into(),
            angle: String::new(),
            titles: vec![t.clone()],
            facts: vec![EditorialFact {
                fact: "Премьера в июле.".into(),
                quote: "Премьера запланирована на июль".into(),
            }],
            source: Some("https://source.example/1".into()),
            text: None,
            background: vec!["Уже выходило: «Союз» (2002).".into()],
        };
        let raw = serde_json::json!(story);
        let proof = evidence(EditorialRubric::News, &raw).unwrap();
        assert!(proof.contains("https://source.example/1") && proof.contains("запланирована"));
        assert!(proof.ends_with("Из нашего каталога:\nУже выходило: «Союз» (2002)."));
        assert!(
            story
                .brief()
                .ends_with("Справка:\nУже выходило: «Союз» (2002).")
        );
        assert_eq!(evidence(EditorialRubric::Binge, &raw), None);
        assert!(!story.brief().contains("запланирована") && !story.brief().contains("source"));
        let (_, rich) = render(
            "Заголовок",
            "Раз *два*.\n\nТри.",
            Some(&t),
            Mascot::Kai,
            Some(Site {
                base: "https://site.example",
                app: None,
                rubric: "news",
            }),
        );
        assert_eq!(rich.matches("https://").count(), 1);
        assert!(rich.contains("Раз \\*два\\*.\n\nТри.\n\n---"), "{rich}");
    }
}
