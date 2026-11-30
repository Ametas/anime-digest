//! Допуск источника к запросу пользователя: единственное место правила «источник доступен и умеет нужное».
//!
//! Недопущенный, выключенный и неизвестный источники неотличимы — их нет (`404`). Отдельно проверяется возможность источника
//! (`Capabilities`): поиск, состав франшизы.

use std::sync::Arc;

use crate::{
    error::ApiError,
    services::providers::{Provider, ProvidersConfig, config::ProviderSettings},
    state::AppState,
};

/// Что нужно от источника в этом запросе.
#[derive(Debug, Clone, Copy)]
pub enum Need {
    /// Допущенный источник, без проверки возможностей (карточка, добавление).
    Allowed,
    /// Живой поиск.
    Search,
    /// Состав франшизы по связям источника.
    Franchises,
}

/// Настройки допущенного источника (включён и доступен для живого поиска).
pub fn allowed<'a>(
    cfg: &'a ProvidersConfig,
    source: &str,
) -> Result<&'a ProviderSettings, ApiError> {
    cfg.searchable()
        .into_iter()
        .find(|s| s.code == source)
        .ok_or_else(|| ApiError::NotFound(format!("source {source} is not available")))
}

/// Допущенный источник вместе с его провайдером, умеющим `need`.
pub fn admit<'a>(
    state: &AppState,
    cfg: &'a ProvidersConfig,
    source: &str,
    need: Need,
) -> Result<(&'a ProviderSettings, Arc<dyn Provider>), ApiError> {
    let settings = allowed(cfg, source)?;
    let provider = state
        .providers
        .get(settings.code)
        .filter(|p| match need {
            Need::Allowed => true,
            Need::Search => p.capabilities().search,
            Need::Franchises => p.capabilities().franchises,
        })
        .ok_or_else(|| {
            ApiError::NotFound(match need {
                Need::Franchises => format!("source {source} does not provide franchises"),
                _ => format!("source {source} is not available"),
            })
        })?;
    Ok((settings, provider))
}
