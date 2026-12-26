//! Портреты маскотов для «Любимца маскота». Утверждённые исходники — `docs/assets/achievements`, здесь их сжатые копии без фона.
//! При запуске API портрет один раз кладётся в иконки наград и привязывается к своему правилу. Правило, иконку которого уже сменил
//! администратор, не трогаем; если он вернул встроенную иконку после этого, портрет заново не ставим (строка иконки уже есть).
use sqlx::PgPool;
use uuid::Uuid;

use super::icons;
use crate::error::ApiError;

/// Идентификаторы иконок постоянные: по ним видно, что портрет уже ставили. Новый рисунок — новый номер в конце (адрес картинки кешируется навсегда).
const BASE: u128 = 0x6d61_7363_6f74_4000_8000_0000_0000_0000;

type Portrait = (u128, &'static str, &'static [u8]);

macro_rules! portraits {
    ($($n:literal $code:literal $file:literal),+ $(,)?) => {
        &[$(($n, $code, include_bytes!(concat!("portraits/", $file, ".webp")))),+]
    };
}

const PORTRAITS: &[Portrait] = portraits![
    1 "favorite_aya_1" "aya_1",
    2 "favorite_aya_2" "aya_2",
    3 "favorite_aya_3" "aya_3",
    4 "favorite_rei_1" "rei_1",
    5 "favorite_rei_2" "rei_2",
    6 "favorite_rei_3" "rei_3",
    7 "favorite_yuki_1" "yuki_1",
    8 "favorite_yuki_2" "yuki_2",
    9 "favorite_yuki_3" "yuki_3",
    10 "favorite_kai_1" "kai_1",
    11 "favorite_kai_2" "kai_2",
    12 "favorite_kai_3" "kai_3",
];

/// Ставит портреты, которых ещё нет; возвращает, сколько поставлено.
pub async fn install(db: &PgPool) -> Result<usize, ApiError> {
    let mut done = 0;
    for (n, code, image) in PORTRAITS {
        done += usize::from(one(db, Uuid::from_u128(BASE + n), code, image).await?);
    }
    Ok(done)
}

async fn one(db: &PgPool, id: Uuid, code: &str, image: &'static [u8]) -> Result<bool, ApiError> {
    let known: bool =
        sqlx::query_scalar("select exists (select 1 from diary.achievement_icons where id = $1)")
            .bind(id)
            .fetch_one(db)
            .await?;
    if known {
        return Ok(false);
    }
    // нарезка на уровни занимает процессор: не в потоке запросов
    let (width, levels) = tokio::task::spawn_blocking(move || icons::slice(image))
        .await
        .map_err(ApiError::internal)??;
    let mut tx = db.begin().await?;
    if !icons::insert(&mut tx, id, "release", width, &levels).await? {
        return Ok(false);
    }
    sqlx::query(
        "update diary.achievement_rules set icon = 'custom', icon_id = $2 where code = $1 and icon = 'heart' and icon_id is null",
    )
    .bind(code)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portraits_are_square_transparent_and_belong_to_different_awards() {
        let mut codes = std::collections::BTreeSet::new();
        for (n, code, image) in PORTRAITS {
            assert!(codes.insert((*n, *code)));
            let img = image::load_from_memory(image).unwrap().to_rgba8();
            assert_eq!((img.width(), img.height()), (1024, 1024), "{code}");
            assert_eq!(img.get_pixel(2, 2)[3], 0, "{code}: фон не вырезан");
        }
        assert_eq!(codes.len(), 12);
    }
}
