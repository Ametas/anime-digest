//! Иконки наград, загруженные в админке. Админ присылает квадрат (редактор на клиенте двигает и центрирует), API проверяет его,
//! режет на уровни 128, 256, 512 и 1024 и хранит PNG. Рамка и фон добавляются при выдаче картинки (`art::custom_svg`).
use crate::error::ApiError;
use image::{DynamicImage, ImageFormat, ImageReader, Limits, imageops::FilterType};
use sqlx::PgPool;
use std::io::Cursor;
use uuid::Uuid;

/// Уровни разрешения: карточка в списке берёт 256, всплывающая карточка 512, 1024 нужен экранам с высокой плотностью.
pub const LEVELS: [u32; 4] = [128, 256, 512, 1024];
/// Предел размера файла при загрузке.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
const MIN_SIDE: u32 = 512;
const MAX_SIDE: u32 = 4096;

/// Уровни разрешения готовой иконки: `(сторона, PNG)`.
pub(super) type Levels = Vec<(u32, Vec<u8>)>;

/// Нарезка исходной картинки: сторона исходника и PNG по уровням не больше неё.
pub fn slice(bytes: &[u8]) -> Result<(u32, Levels), ApiError> {
    if bytes.len() > MAX_BYTES {
        return Err(ApiError::invalid("image: up to 8 MiB"));
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ApiError::invalid("image: unreadable"))?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err(ApiError::invalid("image: PNG, JPEG or WebP only"));
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|_| ApiError::invalid("image: cannot be decoded (or larger than 4096 px)"))?;
    let (w, h) = (img.width(), img.height());
    if w != h || !(MIN_SIDE..=MAX_SIDE).contains(&w) {
        return Err(ApiError::invalid(
            "image: a square from 512 to 4096 px (the editor makes 1024×1024)",
        ));
    }
    let rgba = DynamicImage::ImageRgba8(img.to_rgba8());
    let mut out = Vec::new();
    for size in LEVELS.into_iter().filter(|s| *s <= w) {
        let scaled = if size == w {
            rgba.clone()
        } else {
            rgba.resize_exact(size, size, FilterType::Lanczos3)
        };
        let mut png = Vec::new();
        scaled
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|_| ApiError::invalid("image: cannot be encoded"))?;
        out.push((size, png));
    }
    Ok((w, out))
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct IconInfo {
    /// Идентификатор иконки; его указывают в правиле (`icon_id` вместе с `icon: "custom"`).
    pub id: Uuid,
    /// Сторона исходника, px.
    pub width: i32,
    /// Сколько уровней разрешения сохранено.
    pub levels: usize,
}

pub async fn store(db: &PgPool, actor: &str, bytes: &[u8]) -> Result<IconInfo, ApiError> {
    let (width, levels) = slice(bytes)?;
    let mut tx = db.begin().await?;
    let id = Uuid::new_v4();
    insert(&mut tx, id, actor, width, &levels).await?;
    tx.commit().await?;
    Ok(IconInfo {
        id,
        width: width as i32,
        levels: levels.len(),
    })
}

/// Записывает иконку и её уровни; `false` — такая уже есть.
pub(super) async fn insert(
    tx: &mut sqlx::PgConnection,
    id: Uuid,
    actor: &str,
    width: u32,
    levels: &Levels,
) -> Result<bool, ApiError> {
    let added = sqlx::query(
        "insert into diary.achievement_icons (id, width, created_by) values ($1, $2, $3) on conflict (id) do nothing",
    )
    .bind(id)
    .bind(width as i32)
    .bind(actor)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if added == 0 {
        return Ok(false);
    }
    for (size, png) in levels {
        sqlx::query(
            "insert into diary.achievement_icon_levels (icon_id, size, png) values ($1, $2, $3)",
        )
        .bind(id)
        .bind(*size as i32)
        .bind(png)
        .execute(&mut *tx)
        .await?;
    }
    Ok(true)
}

/// Уровень не меньше запрошенного (иначе самый большой из имеющихся). Иконка, не привязанная ни к одному включённому правилу, не отдаётся.
pub async fn level(db: &PgPool, id: Uuid, size: u32) -> Result<Option<Vec<u8>>, ApiError> {
    Ok(sqlx::query_scalar(
        "select l.png from diary.achievement_icon_levels l
          where l.icon_id = $1 and exists (select 1 from diary.achievement_rules r where r.icon_id = l.icon_id and r.enabled)
          order by (l.size >= $2) desc, case when l.size >= $2 then l.size end asc, l.size desc limit 1",
    )
    .bind(id)
    .bind(size as i32)
    .fetch_optional(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(side: u32) -> Vec<u8> {
        let img = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            side,
            side,
            image::Rgba([200, 30, 90, 255]),
        ));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn a_square_is_cut_into_the_levels_that_fit() {
        let (width, levels) = slice(&png(1024)).unwrap();
        assert_eq!(
            (width, levels.iter().map(|l| l.0).collect::<Vec<_>>()),
            (1024, vec![128, 256, 512, 1024])
        );
        let (_, small) = slice(&png(512)).unwrap();
        assert_eq!(
            small.iter().map(|l| l.0).collect::<Vec<_>>(),
            vec![128, 256, 512],
            "выше исходника уровней нет"
        );
    }

    #[test]
    fn non_squares_tiny_and_foreign_files_are_refused() {
        let wide = DynamicImage::ImageRgba8(image::RgbaImage::new(1024, 512));
        let mut out = Vec::new();
        wide.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        assert!(slice(&out).is_err(), "не квадрат");
        assert!(slice(&png(256)).is_err(), "мала");
        assert!(slice(b"GIF89a....").is_err(), "не тот формат");
        assert!(
            slice(b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_err(),
            "SVG от админа не принимаем"
        );
    }
}
