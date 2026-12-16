//! Жанры 18+ (хентай) по id Shikimori: единственное место списка. Предикат видимости каталога (`visible!`, `services::catalog::visibility`)
//! берёт его отсюда, а разбор записей источника помечает по нему тайтлы.

/// Жанры 18+: Hentai 12/59, Doujinshi 61, Erotica 539/540, Yaoi 33/65, Yuri 34/75.
pub const ADULT_GENRE_IDS: [i64; 9] = [12, 59, 61, 539, 540, 33, 65, 34, 75];

pub fn is_adult_genre(shikimori_genre_id: i64) -> bool {
    ADULT_GENRE_IDS.contains(&shikimori_genre_id)
}
