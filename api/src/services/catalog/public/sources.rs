//! Откуда у сайта данные (страница «Источники данных»): только то, что сейчас включено. Что именно берём у каждого, рассказывает сайт.

use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    config::Config,
    services::{
        catalog::{chapters, source_search::official_name},
        editorial,
        providers::ProvidersConfig,
    },
};

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicSource {
    pub code: String,
    pub name: String,
    /// Главная страница источника; пусто — адреса не знаем.
    pub url: Option<String>,
}

fn home(code: &str) -> Option<&'static str> {
    Some(match code {
        "shikimori" => "https://shikimori.io",
        "anilist" => "https://anilist.co",
        "mal" => "https://myanimelist.net",
        "anilibria" => "https://anilibria.top",
        "annict" => "https://annict.com",
        "kitsu" => "https://kitsu.app",
        "mangaupdates" => "https://www.mangaupdates.com",
        _ => return None,
    })
}

/// Включённые источники: каталог и списки, поиск по кадру, а для постов канала Википедия.
pub fn sources(config: &Config, cfg: &ProvidersConfig) -> Vec<PublicSource> {
    let item = |code: &str, name: &str, url: Option<&str>| PublicSource {
        code: code.into(),
        name: name.into(),
        url: url.map(Into::into),
    };
    let mut out: Vec<PublicSource> = cfg
        .enabled_codes()
        .into_iter()
        // главы нужны только разделу манги
        .filter(|code| *code != chapters::PROVIDER || chapters::is_enabled(cfg))
        .map(|code| item(code, official_name(code), home(code)))
        .collect();
    if cfg.identify.get() {
        out.push(item("tracemoe", "trace.moe", Some("https://trace.moe")));
    }
    let channels = editorial::channels(config);
    if channels.anime.is_some() || channels.manga.is_some() {
        out.push(item(
            "wikipedia",
            "Википедия",
            Some("https://ru.wikipedia.org"),
        ));
    }
    out
}
