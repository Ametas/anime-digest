//! Кому доступны команды: закрытая проверка на администраторах, затем все (`docs/voice-commands.md`, «Закрытая проверка и запуск»).

use crate::{error::ApiError, services::moderators, state::AppState};

/// Открыт ли микрофон тому, кому доступны команды. Остальным — тот же 404, что и при выключенной функции.
pub async fn require(state: &AppState, telegram_id: Option<i64>) -> Result<bool, ApiError> {
    let flags = state.providers.config();
    let (all, voice) = (flags.diary_commands.get(), flags.diary_commands_voice.get());
    if all && voice {
        return Ok(true);
    }
    // Telegram спрашиваем, только когда общие ключи ответа не дали
    if let Some(telegram_id) = telegram_id
        && flags.diary_commands_preview.get()
        && moderators::is_admin(state, telegram_id, false).await
    {
        return Ok(true);
    }
    if all {
        return Ok(voice);
    }
    Err(ApiError::NotFound("not found".into()))
}
