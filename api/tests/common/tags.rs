//! Теги тайтлов в БД теста: запись прогона, тайтла в нём и самих тегов (подбор читает их из представления `catalog.current_title_tags`).
#![allow(dead_code)]

use super::TestApp;

/// Теги тайтла от прогона заданного вида (`batch` — боевой, `pilot` — пилот владельца): запись прогона, тайтла в нём и сами теги.
pub async fn tagged(app: &TestApp, title: i64, mode: &str, tags: &[(&str, Option<i16>)]) {
    tagged_in(
        app,
        title,
        anime_api::services::tags::vocab::VOCAB_VERSION,
        mode,
        tags,
    )
    .await;
}

/// То же для словаря заданной версии.
pub async fn tagged_in(
    app: &TestApp,
    title: i64,
    vocab: &str,
    mode: &str,
    tags: &[(&str, Option<i16>)],
) {
    let run: i64 = sqlx::query_scalar(
        "insert into catalog.tag_runs (model, vocab_version, mode, planned, status) values ('m', $1, $2, 1, 'done') returning id",
    )
    .bind(vocab)
    .bind(mode)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    sqlx::query("insert into catalog.tag_run_titles (run_id, title_id) values ($1, $2)")
        .bind(run)
        .bind(title)
        .execute(&app.pool)
        .await
        .unwrap();
    for (tag, level) in tags {
        sqlx::query(
            "insert into catalog.title_tags (run_id, title_id, tag, level) values ($1, $2, $3, $4)",
        )
        .bind(run)
        .bind(title)
        .bind(tag)
        .bind(level)
        .execute(&app.pool)
        .await
        .unwrap();
    }
}
