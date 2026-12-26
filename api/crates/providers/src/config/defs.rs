//! Таблица известных источников: адреса, лимиты, документированные потолки и допуск политики по умолчанию. Всё это переопределяется
//! переменными окружения (см. `provider.rs`), но потолки лимитов переопределить нельзя.

use super::{ImagePolicy, PolicyStatus};

/// Строка таблицы: код, префикс переменных окружения, адрес по умолчанию, лимиты, их документированные потолки, возможности и допуск.
pub(super) struct Def {
    pub code: &'static str,
    pub prefix: &'static str,
    pub base: &'static str,
    pub rps: u32,
    pub rpm_worker: u32,
    pub rpm_api: u32,
    pub ceil_rps: u32,
    pub ceil_rpm: u32,
    pub bulk: bool,
    pub create: bool,
    pub timeout: u32,
    pub status: PolicyStatus,
    pub images: ImagePolicy,
}

// Значения лимитов ниже реальных порогов: Shikimori 5 rps/90 rpm (документация), AniList сейчас 30 rpm (заголовок X-RateLimit-Limit;
// в документации 90), у MAL и AniLiberty числа не опубликованы — осторожные.
pub(super) fn defs() -> [Def; 8] {
    [
        Def {
            code: "shikimori",
            prefix: "SHIKIMORI",
            base: "https://shikimori.io",
            rps: 3,
            rpm_worker: 45,
            rpm_api: 60,
            ceil_rps: 5,
            ceil_rpm: 90,
            bulk: true,
            create: true,
            timeout: 10,
            status: PolicyStatus::OwnerAccepted,
            images: ImagePolicy::Hotlink,
        },
        Def {
            code: "anilist",
            prefix: "ANILIST",
            base: "https://graphql.anilist.co",
            rps: 1,
            rpm_worker: 15,
            rpm_api: 24,
            ceil_rps: 2,
            ceil_rpm: 90,
            bulk: false,
            create: true,
            timeout: 10,
            status: PolicyStatus::NeedsPermission,
            images: ImagePolicy::Hotlink,
        },
        Def {
            code: "mal",
            prefix: "MAL",
            base: "https://api.myanimelist.net/v2",
            rps: 1,
            rpm_worker: 12,
            rpm_api: 20,
            ceil_rps: 3,
            ceil_rpm: 60,
            bulk: false,
            create: true,
            timeout: 10,
            status: PolicyStatus::NeedsPermission,
            images: ImagePolicy::None,
        },
        Def {
            code: "anilibria",
            prefix: "ANILIBRIA",
            base: "https://anilibria.top/api/v1",
            rps: 2,
            rpm_worker: 45,
            rpm_api: 60,
            ceil_rps: 5,
            ceil_rpm: 120,
            bulk: false,
            create: true,
            timeout: 15,
            status: PolicyStatus::Unknown,
            images: ImagePolicy::Hotlink,
        },
        // Annict: условия API прочитаны и разрешают наш сценарий (confirmed); нужен токен. Изображения по умолчанию не отдаём: Annict
        // не вправе разрешать их использование и запрещает их перераспределять и менять.
        // Тайтлы создаёт (с 04.12.2026): статус выхода у него не называется, он выводится из даты или года выхода (`SourceTitle::creation_status`),
        // нет и их — тайтл не создаётся.
        Def {
            code: "annict",
            prefix: "ANNICT",
            base: "https://api.annict.com",
            rps: 2,
            rpm_worker: 30,
            rpm_api: 120,
            ceil_rps: 5,
            ceil_rpm: 600,
            bulk: false,
            create: true,
            timeout: 10,
            status: PolicyStatus::Confirmed,
            images: ImagePolicy::None,
        },
        // Kitsu: поиск, пакет по id и публичные списки пользователей (без токена). Условий API найти не удалось, допуск — решение
        // владельца (03.12.2026 и 04.12.2026, `docs/sources-policy.md`, раздел 9). Официальных лимитов нет: осторожные значения. Тайтлы создаёт:
        // у записи есть название, статус и id MyAnimeList/AniList (каталог не строится вокруг одного Shikimori), массовый обход не ведёт.
        Def {
            code: "kitsu",
            prefix: "KITSU",
            base: "https://kitsu.io",
            rps: 2,
            rpm_worker: 30,
            rpm_api: 60,
            ceil_rps: 5,
            ceil_rpm: 120,
            bulk: false,
            create: true,
            timeout: 15,
            status: PolicyStatus::OwnerAccepted,
            images: ImagePolicy::None,
        },
        // YummyAnime: только публичные списки пользователей для импорта (по нику, без токена). Допуск — решение владельца (03.12.2026,
        // `docs/sources-policy.md`, раздел 10): условие API «only for personal use» принято. Лимиты не опубликованы: осторожные значения.
        Def {
            code: "yummyanime",
            prefix: "YUMMYANIME",
            base: "https://api.yani.tv",
            rps: 2,
            rpm_worker: 30,
            rpm_api: 60,
            ceil_rps: 5,
            ceil_rpm: 120,
            bulk: false,
            create: false,
            timeout: 15,
            status: PolicyStatus::OwnerAccepted,
            images: ImagePolicy::None,
        },
        // MangaUpdates: только лента вышедших глав. Допуск — решение владельца (25.12.2026, `docs/sources-policy.md`, раздел 12); предел поиска у источника
        // около 2 запросов в секунду, нам хватает нескольких в час.
        Def {
            code: "mangaupdates",
            prefix: "MANGAUPDATES",
            base: "https://api.mangaupdates.com/v1",
            rps: 1,
            rpm_worker: 20,
            rpm_api: 20,
            ceil_rps: 2,
            ceil_rpm: 60,
            bulk: false,
            create: false,
            timeout: 20,
            status: PolicyStatus::OwnerAccepted,
            images: ImagePolicy::None,
        },
    ]
}
