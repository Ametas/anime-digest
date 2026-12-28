//! Очистка описаний: миграция для уже сохранённых текстов делает то же, что `clean_description` для новых. Нужен DATABASE_URL (sqlx::test).
use anime_api::services::providers::text::clean_description;
use sqlx::PgPool;

const MIGRATION: &str = include_str!("../../migrations/0106_clean_descriptions.sql");

#[sqlx::test]
async fn stored_descriptions_are_cleaned_like_new_ones(db: PgPool) {
    let raw = [
        "Скучающий [[Синигами]] Рюк [リューク] бросает Тетрадь.",
        "Кэна Канэки [金木 研], но вместе с Леви [Levi] и Сёи [Shouya Ishida].",
        "[[Повелитель тьмы]] Садао [真奥 貞夫 / サタン・ジャコブ] был",
        "сезонов, «[Инициал Ди: Стадия первая]» и [Инициал Ди]",
        "аниме [Oshi no Ko] [2023] [1], незакрытая [скобка",
        "один\u{a0}два  три\u{200e}.\r\n\n\n\nабзац \nстрока\u{a0}",
        "Обычный текст.\n\nВторой абзац.",
    ];
    for (i, text) in raw.iter().enumerate() {
        sqlx::query("insert into catalog.titles(name_orig, release_status, synced_at, description) values ($1, 'released', now(), $2)")
            .bind(i.to_string())
            .bind(text)
            .execute(&db)
            .await
            .unwrap();
        sqlx::query(
            "insert into catalog.source_records(provider, media_type, external_id, payload, payload_hash, fetched_at)
             values ('shikimori', 'anime', $1, jsonb_build_object('description', $2::text), 'x', now())",
        )
        .bind(i.to_string())
        .bind(text)
        .execute(&db)
        .await
        .unwrap();
    }
    sqlx::raw_sql(MIGRATION).execute(&db).await.unwrap();
    let stored: Vec<(String, String)> = sqlx::query_as(
        "select t.description, r.payload ->> 'description' from catalog.titles t
         join catalog.source_records r on r.external_id = t.name_orig order by t.id",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    for (raw, (title, record)) in raw.iter().zip(stored) {
        assert_eq!(title, clean_description(raw), "{raw}");
        assert_eq!(title, record);
    }
}
