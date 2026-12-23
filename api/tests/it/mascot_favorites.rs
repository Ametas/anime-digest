//! Награды «Любимец маскота»: какой просмотр считается следованием совету из канала или из чата и кому он засчитывается.
//! Нужны DATABASE_URL (sqlx::test) и TEST_REDIS_URL.

use crate::common;

use anime_mascots::Mascot;
use common::{
    TOK_DIARY, TestApp,
    shiki::{Fixture, MockShiki},
};
use serde_json::{Value, json};
use sqlx::PgPool;

const U: i64 = 9401;

struct Rig {
    app: TestApp,
    uid: i64,
    next: std::cell::Cell<i64>,
}

impl Rig {
    async fn new(pool: PgPool) -> Self {
        let mock = MockShiki::start().await;
        let app = TestApp::with_shiki(pool, &mock).await;
        let uid = app.user_id(U).await;
        Rig {
            app,
            uid,
            next: std::cell::Cell::new(1),
        }
    }

    /// Тайтл на 12 серий: на двойной скорости это 2 часа 24 минуты.
    async fn title(&self) -> i64 {
        let n = 94_000 + self.next.replace(self.next.get() + 1);
        self.app
            .seed(&Fixture::new(n, &format!("T{n}"), &format!("Т{n}"), "released").episodes(12, 12))
            .await
    }

    /// Пост канала с тайтлом, вышедший `hours` часов назад.
    async fn post(&self, rubric: &str, author: Mascot, title: i64, hours: i32) {
        sqlx::query(
            "with p as (insert into hub.editorial_posts(rubric,day,channel,facts)
                values($1,current_date-$5::int,-1001,'{}') returning id),
             v as (insert into hub.editorial_versions(id,revision,state,author,prompt,message_id)
                select id,1,'published',$2,'',$5 from p),
             i as (insert into hub.editorial_items(rubric,title_id,post_id) select $1,$3,id from p)
             insert into hub.channel_posts(channel,message_id,post_id,posted_at)
                select -1001,$5,id,now()-make_interval(hours=>$4) from p",
        )
        .bind(rubric)
        .bind(author.name())
        .bind(title)
        .bind(hours)
        .bind(self.next.replace(self.next.get() + 1) as i32)
        .execute(&self.app.pool)
        .await
        .unwrap();
    }

    /// Личный совет в чате `hours` часов назад.
    async fn chat(&self, mascot: Mascot, title: i64, hours: i32) {
        sqlx::query("insert into diary.mascot_picks(user_id,title_id,mascot,recommended_at) values($1,$2,$3,now()-make_interval(hours=>$4))")
            .bind(self.uid)
            .bind(title)
            .bind(mascot.key())
            .bind(hours)
            .execute(&self.app.pool)
            .await
            .unwrap();
    }

    /// Досмотрено: начато и закончено столько часов назад.
    async fn watched(&self, title: i64, begun: i32, finished: i32) {
        sqlx::query(
            "insert into diary.entries(user_id,title_id,status,progress,started_at,finished_at)
             values($1,$2,'completed',12,now()-make_interval(hours=>$3),now()-make_interval(hours=>$4))",
        )
        .bind(self.uid)
        .bind(title)
        .bind(begun)
        .bind(finished)
        .execute(&self.app.pool)
        .await
        .unwrap();
    }

    async fn awards(&self) -> Value {
        self.app.get("/v1/me/achievements", TOK_DIARY, U).await.body
    }

    async fn progress(&self, code: &str) -> i64 {
        award(&self.awards().await, code)["progress"]
            .as_i64()
            .unwrap()
    }
}

fn award(v: &Value, code: &str) -> Value {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == code)
        .unwrap_or_else(|| panic!("нет {code}: {v}"))
        .clone()
}

#[sqlx::test]
async fn advice_counts_only_when_the_title_was_started_after_it_and_really_watched(pool: PgPool) {
    let r = Rig::new(pool).await;
    // засчитано: пост и совет в чате, просмотр после них
    let t = r.title().await;
    r.post("weekend", Mascot::Aya, t, 100).await;
    r.watched(t, 50, 2).await;
    let t = r.title().await;
    r.chat(Mascot::Aya, t, 24 * 60).await;
    r.watched(t, 24 * 10, 2).await;
    // из чата можно отметить сразу «просмотрено», если с совета прошло достаточно времени
    let t = r.title().await;
    r.chat(Mascot::Aya, t, 10).await;
    r.watched(t, 1, 1).await;
    assert_eq!(r.progress("favorite_aya_1").await, 3);

    // начато до совета
    let t = r.title().await;
    r.post("weekend", Mascot::Aya, t, 10).await;
    r.watched(t, 20, 1).await;
    // отмечено разом после поста: видели раньше
    let t = r.title().await;
    r.post("weekend", Mascot::Aya, t, 100).await;
    r.watched(t, 5, 5).await;
    // отмечено через час после совета в чате: двенадцать серий за час не посмотреть
    let t = r.title().await;
    r.chat(Mascot::Aya, t, 2).await;
    r.watched(t, 1, 1).await;
    // пост давно забыт
    let t = r.title().await;
    r.post("weekend", Mascot::Aya, t, 24 * 60).await;
    r.watched(t, 24 * 10, 2).await;
    // новость о тайтле — не совет
    let t = r.title().await;
    r.post("news", Mascot::Aya, t, 100).await;
    r.watched(t, 50, 2).await;
    // уже досматривали: запись удалили и завели заново
    let t = r.title().await;
    sqlx::query("insert into diary.events(user_id,title_id,kind,payload,created_at) values($1,$2,'added',$3,now()-interval '30 days')")
        .bind(r.uid)
        .bind(t)
        .bind(json!({"status": "completed"}))
        .execute(&r.app.pool)
        .await
        .unwrap();
    r.chat(Mascot::Aya, t, 100).await;
    r.watched(t, 50, 2).await;
    // тайтл убран из каталога
    let t = r.title().await;
    r.chat(Mascot::Aya, t, 100).await;
    r.watched(t, 50, 2).await;
    sqlx::query("update catalog.titles set is_hidden=true where id=$1")
        .bind(t)
        .execute(&r.app.pool)
        .await
        .unwrap();
    assert_eq!(r.progress("favorite_aya_1").await, 3);
}

#[sqlx::test]
async fn one_title_is_credited_to_one_mascot_and_chat_beats_the_channel(pool: PgPool) {
    let r = Rig::new(pool).await;
    // советовали двое в канале: ближе к началу просмотра был Кай
    let t = r.title().await;
    r.post("weekend", Mascot::Rei, t, 200).await;
    r.post("binge", Mascot::Kai, t, 100).await;
    r.watched(t, 50, 2).await;
    // Юки посоветовала лично, хотя пост Кая свежее
    let t = r.title().await;
    r.chat(Mascot::Yuki, t, 200).await;
    r.post("focus", Mascot::Kai, t, 100).await;
    r.watched(t, 50, 2).await;
    // совет после начала просмотра чужую заслугу не отбирает
    let t = r.title().await;
    r.chat(Mascot::Yuki, t, 200).await;
    r.chat(Mascot::Rei, t, 20).await;
    r.watched(t, 50, 2).await;
    let all = r.awards().await;
    let got = |code: &str| award(&all, code)["progress"].as_i64().unwrap();
    assert_eq!(
        (
            got("favorite_kai_1"),
            got("favorite_yuki_1"),
            got("favorite_rei_1"),
            got("favorite_aya_1")
        ),
        (1, 2, 0, 0)
    );
    assert_eq!(got("favorite_all"), 0, "общая награда ждёт всех четверых");
}

#[sqlx::test]
async fn favourite_awards_are_open_speak_for_themselves_and_stay_once_earned(pool: PgPool) {
    let r = Rig::new(pool).await;
    let before = award(&r.awards().await, "favorite_kai_1");
    assert_eq!(
        (
            before["secret"].clone(),
            before["hidden"].clone(),
            before["mascot"].clone(),
            before["progress"].clone(),
            before["goal"].clone()
        ),
        (json!(false), json!(false), json!("kai"), json!(0), json!(3))
    );
    assert_eq!(before["reveal"]["title"], "Кай зовёт с собой");
    for _ in 0..3 {
        let t = r.title().await;
        r.chat(Mascot::Kai, t, 100).await;
        r.watched(t, 50, 2).await;
    }
    assert_eq!(award(&r.awards().await, "favorite_kai_1")["unlocked"], true);
    // удалил дневник: награда осталась, прогресс честный
    sqlx::query("delete from diary.entries where user_id=$1")
        .bind(r.uid)
        .execute(&r.app.pool)
        .await
        .unwrap();
    let after = award(&r.awards().await, "favorite_kai_1");
    assert_eq!(
        (after["unlocked"].clone(), after["progress"].clone()),
        (json!(true), json!(0))
    );
}
