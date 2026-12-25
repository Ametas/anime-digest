//! Импорт списка из файла, который пользователь выгрузил сам (MyAnimeList XML и совместимые: Shikimori, Kitsu, конвертеры из AniList и др.).
//!
//! Файл приходит от бота целиком (Telegram отдаёт ботам до 20 МБ) и разбирается здесь же, до создания задачи: некорректный файл — сразу задача
//! `failed` с понятным кодом, а не молчаливая пустота. Дальше всё как у списка из сервиса: снимок в `diary.import_items`, воркер сопоставляет
//! тайтлы по id MyAnimeList (он же id Shikimori) и применяет правила импорта (18+, лимит, «не перезаписывать»).
//!
//! Безопасность разбора: распаковка gzip с потолком **распакованного** размера, DOCTYPE и сущности запрещены (`roxmltree` по умолчанию
//! `allow_dtd = false`), потолок числа узлов и записей, тексты — только данные, ссылки из файла не читаются.

use std::io::Read;

use flate2::read::GzDecoder;

use crate::services::providers::{ListEntry, ListStatus, MediaType};

/// Наибольший принимаемый файл: столько боты Telegram могут скачать.
pub const MAX_UPLOAD_BYTES: usize = 20 * 1024 * 1024;
/// Потолок распакованного XML: защита от архива-бомбы.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;
/// В каталоге MAL порядка 30 тысяч аниме: файл с большим числом записей — подделка или дубли.
pub const MAX_ENTRIES: usize = 35_000;
const NODES_LIMIT: u32 = 2_000_000;

/// Почему файл не принят. Код уходит в `import_jobs.error`, бот показывает по нему понятный текст.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileError {
    /// Не XML, не MyAnimeList-экспорт или нечитаемый (в том числе DOCTYPE и битый gzip).
    NotMalXml,
    /// Экспорт списка манги, а манга выключена (или неизвестный раздел).
    NotAnime,
    /// Слишком большой после распаковки, слишком много узлов или записей.
    TooBig,
    /// В файле нет ни одной подходящей записи.
    Empty,
}

impl FileError {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotMalXml => "file_not_mal_xml",
            Self::NotAnime => "file_not_anime",
            Self::TooBig => "file_too_big",
            Self::Empty => "empty_list",
        }
    }
}

/// Результат разбора: чей это список, записи и сколько записей пропущено (без id MAL или с непонятным статусом).
#[derive(Debug, PartialEq)]
pub struct Parsed {
    pub media: MediaType,
    pub entries: Vec<ListEntry>,
    pub skipped: usize,
}

/// Разбирает файл (`manga` — принимать ли список манги: функция может быть выключена): gzip определяется по сигнатуре, иначе читается как обычный XML.
pub fn parse(bytes: &[u8], manga: bool) -> Result<Parsed, FileError> {
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err(FileError::TooBig);
    }
    let raw = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        let mut limited = GzDecoder::new(bytes).take(MAX_UNPACKED_BYTES + 1);
        limited
            .read_to_end(&mut out)
            .map_err(|_| FileError::NotMalXml)?;
        if out.len() as u64 > MAX_UNPACKED_BYTES {
            return Err(FileError::TooBig);
        }
        out
    } else {
        bytes.to_vec()
    };
    let text = std::str::from_utf8(&raw).map_err(|_| FileError::NotMalXml)?;
    let doc = roxmltree::Document::parse_with_options(
        text.trim_start_matches('\u{feff}'),
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: NODES_LIMIT,
            ..Default::default()
        },
    )
    .map_err(|e| match e {
        roxmltree::Error::NodesLimitReached => FileError::TooBig,
        _ => FileError::NotMalXml,
    })?;
    let root = doc.root_element();
    if root.tag_name().name() != "myanimelist" {
        return Err(FileError::NotMalXml);
    }
    // раздел называет сам файл: 1 — аниме, 2 — манга; конвертер мог отметку не поставить, тогда решают сами записи
    let has = |tag: &str| {
        root.children()
            .any(|n| n.is_element() && n.tag_name().name() == tag)
    };
    let media = match child_text(root, "myinfo", "user_export_type").map(str::trim) {
        Some("1") => MediaType::Anime,
        Some("2") => MediaType::Manga,
        Some(_) => return Err(FileError::NotAnime),
        None if has("manga") && !has("anime") => MediaType::Manga,
        None => MediaType::Anime,
    };
    if media == MediaType::Manga && !manga {
        return Err(FileError::NotAnime);
    }
    let mut entries = Vec::new();
    let mut skipped = 0;
    for title in root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == media.as_str())
    {
        match entry(media, title) {
            Some(e) => entries.push(e),
            None => skipped += 1,
        }
        if entries.len() + skipped > MAX_ENTRIES {
            return Err(FileError::TooBig);
        }
    }
    if entries.is_empty() {
        return Err(FileError::Empty);
    }
    Ok(Parsed {
        media,
        entries,
        skipped,
    })
}

fn child_text<'a>(node: roxmltree::Node<'a, 'a>, parent: &str, name: &str) -> Option<&'a str> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == parent)
        .and_then(|p| text_of(p, name))
}

/// Текст дочернего элемента `name`; пустой элемент — `None`.
fn text_of<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> Option<&'a str> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == name)
        .and_then(|n| n.text())
}

/// Статус MAL: бывает и текстом (`Plan to Watch`), и числом (1 смотрю, 2 просмотрено, 3 отложено, 4 брошено, 6 в планах).
fn status_of(raw: &str) -> Option<ListStatus> {
    let key: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    match key.as_str() {
        "1" | "watching" | "currentlywatching" | "rewatching" | "current" | "reading"
        | "currentlyreading" | "rereading" => Some(ListStatus::Watching),
        "2" | "completed" => Some(ListStatus::Completed),
        "3" | "onhold" => Some(ListStatus::OnHold),
        "4" | "dropped" => Some(ListStatus::Dropped),
        "6" | "plantowatch" | "plantoread" | "planned" => Some(ListStatus::Planned),
        _ => None,
    }
}

fn entry(media: MediaType, title: roxmltree::Node) -> Option<ListEntry> {
    let (id, progress) = match media {
        MediaType::Anime => ("series_animedb_id", "my_watched_episodes"),
        MediaType::Manga => ("manga_mangadb_id", "my_read_chapters"),
    };
    let id = text_of(title, id)?.trim();
    if id.is_empty() || id.len() > 9 || !id.bytes().all(|b| b.is_ascii_digit()) || id == "0" {
        return None;
    }
    // Shikimori кладёт свой статус отдельно: он точнее, когда `my_status` непонятен.
    let status = text_of(title, "my_status")
        .and_then(status_of)
        .or_else(|| text_of(title, "shiki_status").and_then(status_of))?;
    let int = |name: &str| {
        text_of(title, name)
            .and_then(|t| t.trim().parse::<i64>().ok())
            .unwrap_or(0)
    };
    let count = |name: &str| int(name).clamp(0, i64::from(i32::MAX)) as i32;
    Some(ListEntry {
        external_id: id.to_string(),
        status,
        progress: count(progress),
        volumes: if media.is_anime() {
            0
        } else {
            count("my_read_volumes")
        },
        // 0 — «без оценки»; MAL ставит от 1 до 10
        rating: Some(int("my_score"))
            .filter(|s| (1..=10).contains(s))
            .map(|s| s as i16),
        note: text_of(title, "my_comments")
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        adult: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;

    fn xml(anime: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" ?><myanimelist><myinfo><user_id>1</user_id><user_export_type>1</user_export_type></myinfo>{anime}</myanimelist>"
        )
    }

    fn item(id: &str, status: &str, eps: &str, score: &str, comment: &str) -> String {
        format!(
            "<anime><series_animedb_id>{id}</series_animedb_id><series_title><![CDATA[T {id}]]></series_title><my_watched_episodes>{eps}</my_watched_episodes><my_score>{score}</my_score><my_status>{status}</my_status><my_comments><![CDATA[{comment}]]></my_comments></anime>"
        )
    }

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = GzEncoder::new(Vec::new(), Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn text_and_numeric_statuses_scores_and_notes_are_read() {
        let body = xml(&[
            item("1", "Watching", "5", "8", "good"),
            item("2", "Completed", "12", "0", ""),
            item("3", "On-Hold", "4", "6", ""),
            item("4", "Dropped", "2", "2", ""),
            item("5", "Plan to Watch", "0", "0", ""),
            item("6", "2", "26", "10", ""),
            item("7", "6", "0", "0", ""),
            item("8", "1", "3", "11", ""),
        ]
        .concat());
        let p = parse(body.as_bytes(), false).unwrap();
        let got: Vec<(&str, ListStatus, i32, Option<i16>)> = p
            .entries
            .iter()
            .map(|e| (e.external_id.as_str(), e.status, e.progress, e.rating))
            .collect();
        assert_eq!(
            got,
            vec![
                ("1", ListStatus::Watching, 5, Some(8)),
                ("2", ListStatus::Completed, 12, None),
                ("3", ListStatus::OnHold, 4, Some(6)),
                ("4", ListStatus::Dropped, 2, Some(2)),
                ("5", ListStatus::Planned, 0, None),
                ("6", ListStatus::Completed, 26, Some(10)),
                ("7", ListStatus::Planned, 0, None),
                ("8", ListStatus::Watching, 3, None),
            ]
        );
        assert_eq!(p.entries[0].note.as_deref(), Some("good"));
        assert_eq!(p.entries[1].note, None, "пустая заметка — без заметки");
        assert_eq!(p.skipped, 0);
    }

    #[test]
    fn records_without_an_id_or_with_an_unknown_status_are_skipped() {
        let body = xml(&[
            item("1", "Completed", "1", "5", ""),
            item("0", "Completed", "1", "5", ""),
            item("abc", "Completed", "1", "5", ""),
            item("2", "Whatever", "1", "5", ""),
            "<anime><my_status>Completed</my_status></anime>".to_string(),
            "<anime><series_animedb_id>3</series_animedb_id><my_status/></anime>".to_string(),
        ]
        .concat());
        let p = parse(body.as_bytes(), false).unwrap();
        assert_eq!(p.entries.len(), 1);
        assert_eq!(p.skipped, 5);
    }

    #[test]
    fn shikimori_status_is_used_when_my_status_is_not_understood() {
        let body = xml(
            "<anime><series_animedb_id>9</series_animedb_id><my_status>?</my_status><shiki_status>rewatching</shiki_status></anime>",
        );
        assert_eq!(
            parse(body.as_bytes(), false).unwrap().entries[0].status,
            ListStatus::Watching
        );
    }

    #[test]
    fn gzip_and_bom_are_accepted() {
        let body = xml(&item("1", "Completed", "1", "5", ""));
        assert_eq!(parse(&gz(body.as_bytes()), false).unwrap().entries.len(), 1);
        let bom = format!("\u{feff}{body}");
        assert_eq!(parse(bom.as_bytes(), false).unwrap().entries.len(), 1);
    }

    #[test]
    fn a_manga_export_a_foreign_xml_and_garbage_are_rejected_with_codes() {
        let manga = "<myanimelist><myinfo><user_export_type>2</user_export_type></myinfo><manga/></myanimelist>";
        assert_eq!(parse(manga.as_bytes(), false), Err(FileError::NotAnime));
        assert_eq!(parse(b"<html></html>", false), Err(FileError::NotMalXml));
        assert_eq!(parse(b"not xml at all", false), Err(FileError::NotMalXml));
        assert_eq!(parse(&[0xff, 0xfe, 0x00], false), Err(FileError::NotMalXml));
        assert_eq!(
            parse(&[0x1f, 0x8b, 0x08, 0x00, 0x01], false),
            Err(FileError::NotMalXml)
        );
        assert_eq!(parse(xml("").as_bytes(), false), Err(FileError::Empty));
        assert_eq!(FileError::NotMalXml.code(), "file_not_mal_xml");
    }

    #[test]
    fn doctype_and_entities_are_refused() {
        let bomb = "<?xml version=\"1.0\"?><!DOCTYPE myanimelist [<!ENTITY a \"aaaa\"><!ENTITY b \"&a;&a;&a;&a;\">]><myanimelist><myinfo><user_export_type>1</user_export_type></myinfo><anime><series_animedb_id>1</series_animedb_id><my_status>Completed</my_status><my_comments>&b;</my_comments></anime></myanimelist>";
        assert_eq!(parse(bomb.as_bytes(), false), Err(FileError::NotMalXml));
        let external = "<?xml version=\"1.0\"?><!DOCTYPE x [<!ENTITY e SYSTEM \"file:///etc/passwd\">]><myanimelist>&e;</myanimelist>";
        assert_eq!(parse(external.as_bytes(), false), Err(FileError::NotMalXml));
    }

    #[test]
    fn a_gzip_bomb_and_too_many_records_are_too_big() {
        // 70 МБ нулей сжимаются в десятки килобайт: распаковка обрывается на потолке
        let bomb = gz(&vec![b'a'; 70 * 1024 * 1024]);
        assert!(bomb.len() < MAX_UPLOAD_BYTES);
        assert_eq!(parse(&bomb, false), Err(FileError::TooBig));
        let many = xml(&(0..=MAX_ENTRIES)
            .map(|i| item(&(i + 1).to_string(), "Completed", "1", "5", ""))
            .collect::<String>());
        assert_eq!(parse(many.as_bytes(), false), Err(FileError::TooBig));
        assert_eq!(
            parse(&vec![b' '; MAX_UPLOAD_BYTES + 1], false),
            Err(FileError::TooBig)
        );
    }

    /// Строка из живой выгрузки Shikimori от 25.12.2026; у MyAnimeList те же поля.
    #[test]
    fn a_manga_export_keeps_chapters_and_volumes_when_manga_is_on() {
        let one = |id: &str, status: &str| {
            format!(
                "<manga><series_title>Kekkaishi</series_title><series_volumes>35</series_volumes><manga_mangadb_id>{id}</manga_mangadb_id><my_read_volumes>12</my_read_volumes><my_read_chapters>178</my_read_chapters><my_score>7</my_score><my_status>{status}</my_status><shiki_status>{status}</shiki_status></manga>"
            )
        };
        let file = format!(
            "<myanimelist><myinfo><user_export_type>2</user_export_type></myinfo>{}{}{}</myanimelist>",
            one("105", "Reading"),
            one("2", "Plan to Read"),
            item("9", "Completed", "1", "5", "")
        );
        let p = parse(file.as_bytes(), true).unwrap();
        assert_eq!(p.media, MediaType::Manga);
        let got: Vec<_> = p
            .entries
            .iter()
            .map(|e| (e.external_id.as_str(), e.status, e.progress, e.volumes))
            .collect();
        assert_eq!(
            got,
            [
                ("105", ListStatus::Watching, 178, 12),
                ("2", ListStatus::Planned, 178, 12)
            ],
            "аниме внутри списка манги не читаем"
        );
        assert_eq!(parse(file.as_bytes(), false), Err(FileError::NotAnime));
    }

    /// Полная запись выгрузки MyAnimeList (`panel.php?go=export`): лишние поля, пустые CDATA и нулевые даты разбору не мешают.
    #[test]
    fn a_full_myanimelist_export_is_read_for_both_sections() {
        let tail = "<my_id>0</my_id><my_start_date>0000-00-00</my_start_date><my_finish_date>2020-05-01</my_finish_date><my_score>9</my_score><my_storage></my_storage><my_storage_value>0.00</my_storage_value><my_comments><![CDATA[Nana <& \"Quotes\"]]></my_comments><my_times_watched>1</my_times_watched><my_priority>LOW</my_priority><my_tags><![CDATA[]]></my_tags><my_rewatching>0</my_rewatching><update_on_import>0</update_on_import>";
        let info = |kind: u8, rest: &str| {
            format!(
                "<myinfo><user_id>1</user_id><user_name>x</user_name><user_export_type>{kind}</user_export_type>{rest}</myinfo>"
            )
        };
        let anime = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<!-- Created by XML Export feature at MyAnimeList.net -->\n<myanimelist>{}<anime><series_animedb_id>1</series_animedb_id><series_title><![CDATA[Cowboy Bebop]]></series_title><series_type>TV</series_type><series_episodes>26</series_episodes><my_watched_episodes>26</my_watched_episodes><my_status>Completed</my_status>{tail}</anime></myanimelist>",
            info(
                1,
                "<user_total_anime>1</user_total_anime><user_total_plantowatch>0</user_total_plantowatch>"
            )
        );
        let manga = format!(
            "<myanimelist>{}<manga><manga_mangadb_id>2</manga_mangadb_id><manga_title><![CDATA[Berserk]]></manga_title><manga_volumes>0</manga_volumes><manga_chapters>0</manga_chapters><my_read_volumes>41</my_read_volumes><my_read_chapters>364</my_read_chapters><my_scanalation_group><![CDATA[]]></my_scanalation_group><my_retail_volumes>0</my_retail_volumes><my_status>On-Hold</my_status>{tail}</manga></myanimelist>",
            info(2, "<user_total_manga>1</user_total_manga>")
        );
        for (file, media, id, status, progress, volumes) in [
            (anime, MediaType::Anime, "1", ListStatus::Completed, 26, 0),
            (manga, MediaType::Manga, "2", ListStatus::OnHold, 364, 41),
        ] {
            let p = parse(file.as_bytes(), true).unwrap();
            assert_eq!((p.media, p.entries.len(), p.skipped), (media, 1, 0));
            let e = &p.entries[0];
            assert_eq!(
                (e.external_id.as_str(), e.status, e.progress, e.volumes),
                (id, status, progress, volumes)
            );
            assert_eq!(e.rating, Some(9));
            assert_eq!(e.note.as_deref(), Some("Nana <& \"Quotes\""));
        }
    }

    /// Выгрузки Kitsu и конвертеров: только номер и статус, без оценки и прогресса, иногда и без отметки раздела.
    #[test]
    fn a_sparse_export_without_a_section_mark_is_read_by_its_records() {
        let one = |tag: &str, id: &str, status: &str| {
            format!("<{tag}><{id}>13</{id}><my_status>{status}</my_status></{tag}>")
        };
        let manga = format!(
            "<myanimelist>{}</myanimelist>",
            one("manga", "manga_mangadb_id", "Plan to Read")
        );
        let p = parse(manga.as_bytes(), true).unwrap();
        assert_eq!(
            (p.media, p.entries[0].status),
            (MediaType::Manga, ListStatus::Planned)
        );
        assert_eq!(parse(manga.as_bytes(), false), Err(FileError::NotAnime));
        let anime = format!(
            "<myanimelist>{}</myanimelist>",
            one("anime", "series_animedb_id", "Plan to Watch")
        );
        assert_eq!(
            parse(anime.as_bytes(), true).unwrap().media,
            MediaType::Anime
        );
    }
}
