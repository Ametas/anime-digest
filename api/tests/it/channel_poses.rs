//! Позы маскотов на обложках: соседние выпуски не повторяются, а переписанный остаётся с той же картинкой.
use super::{
    channel_memory::{PLAIN, morning},
    channel_reactions::edition,
};
use anime_api::services::llm::{Llm, LlmConfig};
use anime_publisher::services::editorial::prepare_one;
use sqlx::PgPool;

#[sqlx::test]
async fn neighbouring_covers_differ_and_a_rewrite_keeps_its_pose(db: PgPool) {
    for _ in 0..6 {
        edition(&db, &[PLAIN], "never", false).await;
    }
    let poses = async || -> Vec<String> {
        sqlx::query_scalar("select pose from hub.editorial_versions order by id,revision")
            .fetch_all(&db)
            .await
            .unwrap()
    };
    let before = poses().await;
    assert_eq!(before.len(), 6);
    for w in before.windows(3) {
        assert!(w[0] != w[1] && w[1] != w[2] && w[0] != w[2], "{before:?}");
    }
    // выпуск готовят заново: модель не отвечает, но поза уже выбрана и не меняется
    sqlx::query("update hub.editorial_versions set state='queued' where id=(select max(id) from hub.editorial_versions)")
        .execute(&db)
        .await
        .unwrap();
    let silent = Llm::new(LlmConfig::from_vars(&|_| None).unwrap());
    assert!(
        prepare_one(&db, &silent, crate::common::COVER, None, None)
            .await
            .unwrap()
    );
    assert_eq!(poses().await, before);
    // дайджест того же автора смотрит на общую историю
    let digest = morning(&db).await;
    sqlx::query("update hub.channel_digest set state='queued',author='Рэй' where id=$1")
        .bind(digest)
        .execute(&db)
        .await
        .unwrap();
    crate::common::prepare_digest(&db).await;
    let pose: String = sqlx::query_scalar("select pose from hub.channel_digest where id=$1")
        .bind(digest)
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(!before[4..].contains(&pose), "{pose} после {before:?}");
}
