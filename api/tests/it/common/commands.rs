//! Каталог и дневник для тестов команд (`docs/voice-commands.md`, «Фразы первой версии»).

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{Resp, TOK_DIARY, TestApp};

/// Кто говорит: Telegram id владельца дневника.
pub const SPEAKER: i64 = 77;

/// Тайтл каталога: номер, русское название, оригинальное, дата выхода, серии.
pub type Row = (i64, &'static str, &'static str, &'static str, i32);

pub const FRIEREN: Row = (
    101,
    "Провожающая в последний путь Фрирен",
    "Sousou no Frieren",
    "2023-09-29",
    28,
);
pub const FRIEREN_2: Row = (
    102,
    "Провожающая в последний путь Фрирен 2",
    "Sousou no Frieren 2nd Season",
    "2026-01-16",
    10,
);
pub const BATTLE: Row = (201, "Магическая битва", "Jujutsu Kaisen", "2020-10-03", 24);
pub const BATTLE_2: Row = (
    202,
    "Магическая битва 2",
    "Jujutsu Kaisen 2nd Season",
    "2023-07-06",
    23,
);

pub struct Stand {
    pub db: PgPool,
    pub user: i64,
}

impl Stand {
    pub async fn empty(db: PgPool) -> Self {
        let user = sqlx::query_scalar("select hub.ensure_user('telegram', '77', null, null)")
            .fetch_one(&db)
            .await
            .unwrap();
        let stand = Self { db, user };
        stand
            .run("update hub.users set language = 'ru' where id = $1", user)
            .await;
        stand
    }

    pub async fn run(&self, sql: &'static str, id: i64) {
        sqlx::query(sql).bind(id).execute(&self.db).await.unwrap();
    }

    pub async fn title(&self, (id, ru, orig, day, episodes): Row) {
        sqlx::query(
            "insert into catalog.titles (id, shikimori_id, name_ru, name_orig, kind, release_status, aired_on, episodes_total, episodes_aired, synced_at)
             overriding system value values ($1, $1, nullif($2, ''), $3, 'tv', 'released', $4::date, $5, $5, now())",
        )
        .bind(id)
        .bind(ru)
        .bind(orig)
        .bind(day.parse::<chrono::NaiveDate>().ok())
        .bind(episodes)
        .execute(&self.db)
        .await
        .unwrap();
        for (name, kind) in [(ru, "main"), (orig, "orig")] {
            if !name.is_empty() {
                self.name(id, name, kind).await;
            }
        }
    }

    pub async fn name(&self, id: i64, name: &str, kind: &str) {
        sqlx::query("insert into catalog.title_names (title_id, name, kind) values ($1, $2, $3)")
            .bind(id)
            .bind(name)
            .bind(kind)
            .execute(&self.db)
            .await
            .unwrap();
    }

    pub async fn franchise(&self, ids: &[i64]) {
        sqlx::query(
            "with f as (insert into catalog.franchises default values returning id)
             insert into catalog.franchise_titles (title_id, franchise_id, side_story)
             select unnest($1::bigint[]), id, false from f",
        )
        .bind(ids)
        .execute(&self.db)
        .await
        .unwrap();
    }

    pub async fn watch(&self, id: i64, status: &str, progress: i32) {
        sqlx::query(
            "insert into diary.entries (user_id, title_id, status, progress) values ($1, $2, $3, $4)",
        )
        .bind(self.user)
        .bind(id)
        .bind(status)
        .bind(progress)
        .execute(&self.db)
        .await
        .unwrap();
    }

    /// Каталог и дневник из документа. Набор А — без 102 и 201, набор Б — полный.
    pub async fn documented(db: PgPool, full: bool) -> Self {
        let stand = Self::empty(db).await;
        for row in [
            FRIEREN,
            BATTLE_2,
            (303, "Ковбой Бибоп", "Cowboy Bebop", "1998-04-03", 26),
            (304, "Моб Психо 100", "Mob Psycho 100", "2016-07-12", 12),
            (305, "Ты и я", "Kimi to Boku.", "2011-10-04", 13),
            (306, "Тестовый онгоинг", "Test Ongoing", "2026-10-01", 12),
        ] {
            stand.title(row).await;
        }
        stand
            .run(
                "update catalog.titles set release_status = 'ongoing', episodes_aired = 7 where id = $1",
                306,
            )
            .await;
        stand
            .name(101, "Frieren: Beyond Journey's End", "synonym")
            .await;
        if full {
            stand.title(FRIEREN_2).await;
            stand.title(BATTLE).await;
            stand.franchise(&[101, 102]).await;
            stand.franchise(&[201, 202]).await;
            stand.watch(201, "completed", 24).await;
        }
        stand.watch(101, "watching", 12).await;
        stand
            .run(
                "update diary.entries set rating = 8 where title_id = $1",
                101,
            )
            .await;
        stand.watch(202, "watching", 18).await;
        stand.watch(306, "watching", 5).await;
        stand
    }
}

/// Окно команд: помнит прошлый ответ и присылает его черновиком, как это делает сайт.
pub struct Talk {
    pub app: TestApp,
    pub last: Value,
    pub focus: Value,
    pub field: Value,
}

fn pick(from: &Value, keys: &[&str]) -> Value {
    let pairs = keys.iter().map(|k| (k.to_string(), from[*k].clone()));
    Value::Object(pairs.collect())
}

/// Черновик следующего запроса из ответа.
pub fn draft_of(last: &Value) -> Value {
    let rows = last["rows"].as_array().unwrap().iter().map(|r| {
        pick(
            r,
            &[
                "id",
                "title_id",
                "source",
                "external_id",
                "intent",
                "before",
                "updated_at",
                "included",
            ],
        )
    });
    let questions = last["questions"].as_array().unwrap().iter().map(|q| {
        let mut out = pick(
            q,
            &["id", "code", "query", "intent", "value", "rows", "more"],
        );
        let options = q["options"].as_array().unwrap().iter();
        out["options"] = options.map(|o| pick(o, &["title_id"])).collect();
        out
    });
    json!({"rows": rows.collect::<Value>(), "questions": questions.collect::<Value>()})
}

impl Talk {
    pub async fn new(stand: &Stand) -> Self {
        Self::with_vars(stand, &[]).await
    }

    pub async fn with_vars(stand: &Stand, vars: &[(&str, &str)]) -> Self {
        let app = TestApp::with_vars(stand.db.clone(), vars).await;
        app.providers.config().diary_commands.set(true);
        Self {
            app,
            last: Value::Null,
            focus: Value::Null,
            field: Value::Null,
        }
    }

    /// Квота проверяется отдельно, здесь она мешала бы длинным таблицам фраз.
    pub async fn send(&self, body: Value) -> Resp {
        let window = chrono::Utc::now().timestamp() / 60;
        let user = self.app.user_id(SPEAKER).await;
        let prefix = &self.app.config.rate.prefix;
        redis::cmd("DEL")
            .arg(format!("{prefix}rl:commands:{user}:{window}"))
            .query_async::<()>(&mut self.app.redis.clone())
            .await
            .unwrap();
        self.app
            .post("/v1/me/diary/commands/preview", TOK_DIARY, SPEAKER, body)
            .await
    }

    async fn turn(&mut self, mut body: Value) -> Vec<String> {
        if !self.last.is_null() {
            let mut draft = draft_of(&self.last);
            draft["focus"] = self.focus.take();
            draft["field"] = self.field.take();
            body["draft"] = draft;
        }
        let r = self.send(body).await;
        assert_eq!(r.status, 200, "{}", r.body);
        self.last = r.body;
        shown(&self.last)
    }

    /// Новая команда без черновика.
    pub async fn fresh(&mut self, text: &str) -> Vec<String> {
        self.last = Value::Null;
        self.say(text).await
    }

    pub async fn say(&mut self, text: &str) -> Vec<String> {
        let lang = if text.is_ascii() { "en" } else { "ru" };
        self.turn(json!({"lang": lang, "text": text})).await
    }

    pub async fn edit(&mut self, edit: Value) -> Vec<String> {
        self.turn(json!({"lang": "ru", "edit": edit})).await
    }
}

fn values(v: &Value) -> String {
    if v.is_null() {
        return "нет".into();
    }
    let rating = v["rating"].as_i64().map(|n| format!(" ★{n}"));
    let status = v["status"].as_str().unwrap();
    format!("{} {status}{}", v["progress"], rating.unwrap_or_default())
}

/// Ответ строками: «r1 101: 12 watching → 14 watching», вопрос — «r1? choose_season 101, 102 {"delta":2}», непонятое — «! код».
pub fn shown(body: &Value) -> Vec<String> {
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let list = |v: &Value| v.as_array().unwrap().clone();
    let mut out = Vec::new();
    for r in list(&body["rows"]) {
        let target = match r["title_id"].as_i64() {
            Some(id) => id.to_string(),
            None => format!("{}:{}", text(&r["source"]), text(&r["external_id"])),
        };
        let mut line = format!(
            "{} {target}: {} → {}",
            text(&r["id"]),
            values(&r["before"]),
            values(&r["after"])
        );
        if r["changed"] == json!([]) && r["issue"].is_null() {
            line += " (уже так)";
        }
        if let Some(issue) = r["issue"].as_str() {
            line += &format!(" !{issue}");
        }
        if r["included"] == json!(false) {
            line += " (исключена)";
        }
        out.push(line);
    }
    for q in list(&body["questions"]) {
        let mut line = format!("{}? {}", text(&q["id"]), text(&q["code"]));
        let options = list(&q["options"]);
        let refs = options.iter().map(|o| o["title_id"].to_string());
        let rows = list(&q["rows"]);
        let about: Vec<String> = refs.chain(rows.iter().map(text)).collect();
        if !about.is_empty() {
            line += &format!(" {}", about.join(", "));
        }
        if q["intent"] != json!({}) {
            line += &format!(" {}", q["intent"]);
        }
        if !q["value"].is_null() {
            line += &format!(" ={}", q["value"]);
        }
        out.push(line);
    }
    for u in list(&body["unparsed"]) {
        out.push(format!("! {}", text(&u["code"])));
    }
    out.extend(body["notice"].as_str().map(|n| format!("* {n}")));
    out
}
