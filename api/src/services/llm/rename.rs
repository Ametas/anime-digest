//! Переименование подключения. Имя входит в id модели (`имя:модель`), поэтому вместе с ним меняются все ссылки: выбор модели у рубрик,
//! дайджеста и чата сайта, усилие, история арены, разметка и расходы. Иначе настройки молча отвалились бы, а статистика раздвоилась.
use sqlx::{AssertSqlSafe, PgConnection};

/// Таблицы и колонки с id модели. Новая колонка с id модели — новая строка здесь.
pub const REFERENCES: [(&str, &str); 10] = [
    ("hub.digest_settings", "model"),
    ("hub.editorial_rubrics", "model"),
    ("hub.editorial_rubrics", "reader"),
    ("hub.editorial_versions", "model"),
    ("arena.site_model", "model"),
    ("arena.site_guard", "model"),
    ("arena.battles", "model_a"),
    ("arena.battles", "model_b"),
    ("catalog.tag_runs", "model"),
    ("catalog.opinion_runs", "model"),
];

pub(super) async fn references(
    conn: &mut PgConnection,
    old: &str,
    new: &str,
) -> Result<(), sqlx::Error> {
    for (table, column) in REFERENCES {
        // имена — константы выше, данные идут параметрами
        let sql = format!(
            "update {table} set {column}=$2||substr({column},length($1)+1) where starts_with({column},$1||':')"
        );
        sqlx::query(AssertSqlSafe(sql))
            .bind(old)
            .bind(new)
            .execute(&mut *conn)
            .await?;
    }
    // дайджест без явного выбора берёт первую модель `deepseek`: после смены имени он остался бы без модели
    if old == "deepseek" {
        sqlx::query(
            "update hub.digest_settings set model=(select $1||':'||models[1] from arena.llm_connections where id=$1) where model is null",
        )
        .bind(new)
        .execute(&mut *conn)
        .await?;
    }
    // у нового имени уже могут быть строки от удалённого подключения: складываем
    sqlx::query(
        "with moved as (delete from arena.model_settings where starts_with(model,$1||':') returning *)
        insert into arena.model_settings(model,effort) select $2||substr(model,length($1)+1),effort from moved
        on conflict (model) do update set effort=excluded.effort",
    )
    .bind(old)
    .bind(new)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "with moved as (delete from arena.llm_usage where connection=$1 returning *)
        insert into arena.llm_usage(day,connection,key_tail,model,purpose,priced,requests,failures,input,output,cache_read,cache_write,cost)
        select day,$2,key_tail,$2||substr(model,length($1)+1),purpose,priced,requests,failures,input,output,cache_read,cache_write,cost from moved
        on conflict (day,connection,key_tail,model,purpose,priced) do update set
            requests=llm_usage.requests+excluded.requests,failures=llm_usage.failures+excluded.failures,
            input=llm_usage.input+excluded.input,output=llm_usage.output+excluded.output,
            cache_read=llm_usage.cache_read+excluded.cache_read,cache_write=llm_usage.cache_write+excluded.cache_write,
            cost=llm_usage.cost+excluded.cost",
    )
    .bind(old)
    .bind(new)
    .execute(conn)
    .await?;
    Ok(())
}
