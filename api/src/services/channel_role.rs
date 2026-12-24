//! Как задания канала напоминают маскоту о его характере. Сам характер лежит в крейте `anime-mascots`, здесь только обрамление: образец под вид
//! текста и напоминание о роли последней строкой запроса. Правило одно на все рубрики: если текст мог бы написать коллега, его переписывают.
use anime_mascots::Mascot;

/// Напоминание в конце запроса длинного текста: после темы и заметок модель успевает забыть, кто она, и пишет ровным голосом.
pub(super) fn cue(m: Mascot) -> String {
    format!(
        "\n\nВсё выше про тему, а пишешь ты, {}. {} Перечитай текст, прежде чем отдать: абзац, который мог бы написать любой из коллег, перепиши своим голосом.",
        m.name(),
        m.character().cue
    )
}

/// То же для одной реплики.
pub(super) fn line_cue(m: Mascot) -> String {
    format!(
        "\nГоворишь это ты, {}. {} Если то же самое мог бы сказать любой из коллег, скажи иначе.",
        m.name(),
        m.character().cue
    )
}

/// Реплика к подборке или к расписанию дня. Список стоит в посте рядом, и пересказ счётчиков превращал реплику в отчёт.
pub(super) fn presents(m: Mascot) -> String {
    format!(
        "{} Сводка в сообщении нужна, чтобы не ошибиться. Не пересказывай её: сам список стоит в посте рядом. Возьми из неё что-то одно, что задело именно тебя, \
и отнесись к этому по-своему.",
        m.character().presents
    )
}

/// Образец поста с мнением.
pub(super) fn column(m: Mascot) -> String {
    format!(
        "Вот твой пост на другую тему, целиком. Держи этот темп и напор, а сценку, шутки и обороты придумай новые:\n{}\n\n",
        m.character().column
    )
}

/// Рассказ о фактах: новость, история создания, разбор приёма, заметки владельца.
pub(super) fn tells(m: Mascot) -> String {
    format!(
        "{} Характер слышен во всём посте, а не только в последней фразе: в том, чему ты удивляешься, на что ворчишь, как обращаешься к читателю. \
Сами факты при этом остаются точными.\nВот как ты рассказал бы о другом. Возьми отсюда голос, а факты, шутки и обороты не повторяй. Из каких частей состоит пост, \
сказано в задании:\n{}\n\n",
        m.character().tells,
        m.character().story
    )
}

/// Описание завязки для карточки.
pub(super) fn blurb(m: Mascot) -> String {
    format!(
        "Пример на выдуманном тайтле. Дано: «{}». Ты рассказываешь: «{}» Возьми отсюда только голос.",
        anime_mascots::character::BLURB_SOURCE,
        m.character().blurb
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_text_gets_the_sample_and_the_role_of_its_author() {
        for m in Mascot::ALL {
            let c = m.character();
            assert!(cue(m).contains(c.cue) && cue(m).contains(m.name()), "{m:?}");
            assert!(
                line_cue(m).contains(c.cue) && line_cue(m).contains(m.name()),
                "{m:?}"
            );
            assert!(presents(m).starts_with(c.presents), "{m:?}");
            assert!(column(m).contains(c.column), "{m:?}");
            assert!(
                tells(m).starts_with(c.tells) && tells(m).contains(c.story),
                "{m:?}"
            );
            assert!(blurb(m).contains(c.blurb), "{m:?}");
        }
    }
}
