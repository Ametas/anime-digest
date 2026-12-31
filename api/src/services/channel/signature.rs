use anime_mascots::Mascot;

/// Подпись внизу поста: простой текст и таблица из одной шапки с эмодзи и именем, без строк.
/// Сервис публикаций её ставит, лента сайта — отрезает.
pub fn signature(m: Mascot) -> (String, String) {
    let sign = format!("{} {}", m.icon(), m.name());
    let rich = format!("| {sign} |\n|:---|");
    (sign, rich)
}
