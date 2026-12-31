//! Реакции коллег под постами и экран памяти маскотов.
use super::{
    channel_memory::{PLAIN, TEASE, digest, morning, published},
    editorial::{CHANNEL, poll, req, send},
    editorial_rubrics::{model, reply},
};
use crate::common::{COVER, mock::Mock};
use anime_mascots::Mascot;
use anime_publisher::services::{channel_digest, channel_memory, channel_posts, editorial::*};
use sqlx::PgPool;

async fn reactions(db: &PgPool, mode: &str) {
    sqlx::query("update hub.digest_settings set reactions=$1")
        .bind(mode)
        .execute(db)
        .await
        .unwrap();
}
/// Выпуск «Мыслей вслух» от лица Рэй: первый ответ модели — пост, следующие — реакция.
pub async fn edition(
    db: &PgPool,
    answers: &[&str],
    mode: &str,
    live: bool,
) -> (EditorialTask, Mock) {
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        answers.iter().map(|a| reply(a)).collect(),
    );
    let llm = model(db, &mock, "thoughts").await;
    reactions(db, mode).await;
    sqlx::query("update hub.editorial_rubrics set author='Рэй' where code='thoughts'")
        .execute(db)
        .await
        .unwrap();
    sqlx::query("insert into hub.editorial_topics(question,angle,options,state) values(md5(random()::text),'Спор','{Да,Нет}','approved')")
        .execute(db)
        .await
        .unwrap();
    let body = EditorialGenerate {
        test: !live,
        day: None,
        now: live,
    };
    generate(db, EditorialRubric::Thoughts, "admin", body, Some(CHANNEL))
        .await
        .unwrap();
    assert!(prepare_one(db, &llm, COVER, None, None).await.unwrap());
    (poll(db).await.unwrap(), mock)
}

/// Мнение редактора о посте.
fn opinion(who: &str, score: i32) -> String {
    serde_json::json!({"who":who,"score":score,"why":"спор о планах"}).to_string()
}

/// Текст с приметами машинного письма автор правит один раз; правка, которая не лучше или не проходит проверки, не берётся.
#[sqlx::test]
async fn a_draft_that_sounds_like_a_machine_is_edited_once(db: PgPool) {
    const DRAFT: &str = "Коротко: привычка — это не слабость, это способ держать вечер в порядке. Я пробовала иначе; вышло хуже, чем с привычкой.";
    const EDITED: &str = "Коротко: без привычки у меня разваливается весь вечер. Один раз попробовала обойтись без неё и до ночи искала, что включить.";
    let (task, mock) = edition(&db, &[DRAFT, EDITED], "never", false).await;
    assert!(task.markdown.contains("разваливается весь вечер"));
    assert!(!task.markdown.contains("способ держать"));
    let seen = mock.seen();
    assert_eq!(seen.len(), 2);
    for part in [
        "Ты — Рэй",
        "способ держать вечер",
        "тире: 1",
        "точка с запятой",
        "противопоставление",
    ] {
        assert!(seen[1].body.contains(part), "{part}: {}", seen[1].body);
    }
    // тема в этих тестах случайная, короткое число могло бы в ней оказаться и стать разрешённым
    let invented = format!("{EDITED} Прошло 987654321 лет.");
    for bad in [invented.as_str(), DRAFT, "Не буду."] {
        let (task, mock) = edition(&db, &[DRAFT, bad], "never", false).await;
        assert!(task.markdown.contains("способ держать вечер"), "{bad}");
        assert_eq!(mock.seen().len(), 2);
    }
}

#[sqlx::test]
async fn the_addressed_colleague_answers_for_himself(db: PgPool) {
    published(&db, 1, "Кай", "Второй сезон! Смотрю всё залпом!", 41, None).await;
    // редактор ошибся именем, но пост обращён к Каю: отвечает он, и планка для ответа ниже
    let answers = [TEASE, &opinion("Ая", 3), "План? Мой план — победа!"];
    let (task, mock) = edition(&db, &answers, "apt", true).await;
    assert!(
        task.markdown
            .ends_with("<blockquote>План? Мой план — победа!<cite>— Кай</cite></blockquote>"),
        "{}",
        task.markdown
    );
    assert_eq!(task.reply_to, Some(41));
    let asked = &mock.seen()[2].body;
    assert!(
        asked.contains("Ты — Кай")
            && asked.contains("отвечай за себя")
            && asked.contains("зацепиться: спор о планах")
            && asked.contains("Смотрю всё залпом!"),
        "{asked}"
    );
    assert!(send(&db, req("publishing", task.id, 1, 50)).await);
    // реакция хранится отдельно и не приписывается автору поста
    let post = whole_history(&db).await.unwrap().remove(0);
    assert_eq!(post.reaction.unwrap().author, Mascot::Kai);
    assert!(!post.caption.contains("победа"));
    let verdict = post.verdict.unwrap();
    assert_eq!((verdict.score, verdict.needed), (3, 3));
}

#[sqlx::test]
async fn the_post_decides_whether_anyone_reacts(db: PgPool) {
    // сказать нечего: маскоту вопрос даже не задают, а модератор видит почему
    let (task, mock) = edition(&db, &[PLAIN, &opinion("Кай", 3)], "apt", false).await;
    assert_eq!(mock.seen().len(), 2);
    assert!(mock.seen()[1].body.contains("редактор телеграм-канала"));
    assert!(!task.markdown.contains("<blockquote>"));
    let note = task.evidence.unwrap();
    assert!(
        note.contains("Реакции нет: уместность 3 из 5, нужно 4. спор о планах"),
        "{note}"
    );
    // есть зацепка: реагирует тот, кого выбрал редактор
    let answers = [PLAIN, &opinion("Кай", 4), "Таблицы? Я бы уже досмотрел!"];
    let (task, _) = edition(&db, &answers, "apt", false).await;
    assert!(task.markdown.contains("досмотрел!<cite>— Кай</cite>"));
    assert!(
        task.evidence
            .unwrap()
            .contains("Реакция: Кай, уместность 4 из 5.")
    );
    // маскот сам решил промолчать
    let (task, _) = edition(&db, &[PLAIN, &opinion("Кай", 4), "—"], "apt", false).await;
    assert!(!task.markdown.contains("<blockquote>"));
    // непонятное мнение: по делу — молчим, «под каждым» — реагирует следующий по очереди
    let (task, mock) = edition(&db, &[PLAIN, "Не знаю."], "apt", false).await;
    assert!(!task.markdown.contains("<blockquote>") && mock.seen().len() == 2);
    let answers = [PLAIN, "Не знаю.", "Согласна лишь наполовину."];
    let (task, _) = edition(&db, &answers, "always", false).await;
    assert!(task.markdown.contains("наполовину.<cite>— "));
}

#[sqlx::test]
async fn a_reaction_in_the_third_person_is_dropped_but_the_post_survives(db: PgPool) {
    // кто бы ни реагировал, назвать себя по имени или приплести третьего нельзя
    let answers = [PLAIN, &opinion("Юки", 5), "Ая, Юки и Кай с этим согласны."];
    let (task, mock) = edition(&db, &answers, "always", false).await;
    assert_eq!(mock.seen().len(), 3);
    assert!(!task.markdown.contains("<blockquote>") && task.markdown.contains("таблицу"));
    let (_, mock) = edition(&db, &[PLAIN], "never", false).await;
    assert_eq!(mock.seen().len(), 1);
}

#[sqlx::test]
async fn the_memory_is_visible_and_a_post_can_be_forgotten(db: PgPool) {
    published(&db, 1, "Кай", "Смотрю всё залпом!", 41, None).await;
    published(&db, 2, "Юки", "Помню первую серию.", 40, None).await;
    for id in [40, 41] {
        sqlx::query("insert into hub.channel_posts(channel,message_id) values($1,$2)")
            .bind(CHANNEL)
            .bind(id)
            .execute(&db)
            .await
            .unwrap();
    }
    let next = |m: &channel_memory::MascotMemory, who| {
        m.mascots.iter().find(|x| x.mascot == who).unwrap().next
    };
    let now = channel_memory::overview(&db, EditorialChannel::Anime)
        .await
        .unwrap();
    assert_eq!(
        now.posts.iter().map(|p| p.message_id).collect::<Vec<_>>(),
        [41, 40]
    );
    // свой пост маскоту не предлагают
    assert_eq!(
        (next(&now, Mascot::Rei), next(&now, Mascot::Kai)),
        (Some(41), Some(40))
    );
    // память к запросу добавляет немного и предсказуемо
    assert!(now.mascots.iter().all(|m| (1..2500).contains(&m.size)));
    let forget = |id, forgotten| channel_memory::forget(&db, "admin", Some(CHANNEL), id, forgotten);
    forget(41, true).await.unwrap();
    let now = channel_memory::overview(&db, EditorialChannel::Anime)
        .await
        .unwrap();
    assert!(now.posts[0].forgotten);
    assert_eq!(
        (next(&now, Mascot::Rei), next(&now, Mascot::Kai)),
        (Some(40), Some(40))
    );
    forget(41, false).await.unwrap();
    let now = channel_memory::overview(&db, EditorialChannel::Anime)
        .await
        .unwrap();
    assert_eq!(next(&now, Mascot::Rei), Some(41));
    assert_eq!(forget(99, true).await.unwrap_err().code(), "not_found");
    // удалённого из канала поста нет и в памяти
    channel_posts::remove(&db, "admin", Some(CHANNEL), 41)
        .await
        .unwrap();
    assert_eq!(
        channel_memory::overview(&db, EditorialChannel::Anime)
            .await
            .unwrap()
            .posts
            .len(),
        1
    );
}

/// У дайджеста реакция переживает правку расписания.
#[sqlx::test]
async fn the_digest_keeps_its_reaction_when_the_schedule_changes(db: PgPool) {
    let id = morning(&db).await;
    let mock = Mock::start().await;
    mock.on(
        "POST /v1/chat/completions",
        vec![
            reply("Кто сегодня рано ляжет, тот проспал."),
            reply(&opinion("Юки", 4)),
            reply("Я бы не спешила."),
        ],
    );
    let llm = model(&db, &mock, "thoughts").await;
    reactions(&db, "always").await;
    sqlx::query("update hub.channel_digest set state='queued'")
        .execute(&db)
        .await
        .unwrap();
    assert!(
        channel_digest::prepare_one(&db, &llm, COVER, None)
            .await
            .unwrap()
    );
    let markdown = || async {
        sqlx::query_scalar::<_, String>("select markdown from hub.channel_digest where id=$1")
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap()
    };
    assert!(
        markdown()
            .await
            .contains("<blockquote>Я бы не спешила.<cite>— ")
    );
    sqlx::query("update hub.channel_digest set state='published',message_id=77")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "with t as (insert into catalog.titles(name_orig,release_status,shikimori_id,synced_at) values('Show','ongoing',1,now()) returning id)
        insert into catalog.schedule_events(title_id,provider,kind,episode,at) select id,'shikimori','air_jp',1,
            ((now() at time zone 'Europe/Moscow')::date+time '12:00') at time zone 'Europe/Moscow' from t",
    )
    .execute(&db)
    .await
    .unwrap();
    let body = channel_digest::DigestUpdate { rewrite: false };
    channel_digest::update(
        &db,
        "admin",
        body,
        Some(CHANNEL),
        Some("https://site.example"),
    )
    .await
    .unwrap();
    let task = digest(&db, "poll", 0, 0, false, "21:00").await.1.unwrap();
    let text = task.markdown.unwrap();
    assert!(
        text.contains("Show") && text.contains("Я бы не спешила."),
        "{text}"
    );
    // вышедший без ссылок пост получает их вместе с правкой расписания
    assert!(
        text.contains("-show?from=channel-digest\">Show</a></td><td align=\"right\">1 ✨</td>"),
        "{text}"
    );
}
