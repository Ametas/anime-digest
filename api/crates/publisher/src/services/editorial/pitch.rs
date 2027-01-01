//! Главный редактор: решает, складывается ли из проверенных фактов история. Без этого шага пост превращается в перечень титров:
//! модель для чтения честно выписывает, кто поёт и кто лицензировал, а пишущая честно всё это пересказывает.
//! Решает основная модель рубрики: от выбора истории пост зависит сильнее, чем от чтения.
use super::ChannelRules;
use super::{
    facts::{self, EditorialFact},
    *,
};
use crate::services::channel_voice::{self, Silent};

pub(super) const TASK: &str = "Ты — главный редактор телеграм-канала об аниме. Перед тобой пронумерованные факты. Найди среди них одну историю, которую захочется \
пересказать другу: решение и что из него вышло, неожиданную причину, трудность и как из неё выкрутились, странную деталь с объяснением. Титры и справка \
историей не считаются: кто поёт и озвучивает, какая студия, кто лицензировал, когда и где показали, сколько серий, что вышло на дисках. Выбери от двух до пяти \
фактов, из которых складывается именно эта история, в порядке рассказа. Остальные не бери, даже если они верны. Оцени историю честно: 5 — такое пересылают \
друзьям, 4 — любопытно и тому, кто тайтл не смотрел, 3 — интересно только фанатам, 2 и 1 — справка. Большинство наборов заслуживает тройку и ниже, это нормально. \
Ответь только массивом JSON из одного объекта, без пояснений: [{\"facts\":[2,5],\"hook\":\"в чём соль истории, одно предложение по-русски\",\"score\":4}]. \
В hook используй только выбранные факты.";

/// История для поста: факты в порядке рассказа и в чём её соль.
#[derive(Debug, PartialEq)]
pub(super) struct Pitch {
    pub facts: Vec<EditorialFact>,
    pub hook: String,
}

#[derive(Deserialize)]
struct Choice {
    facts: Vec<usize>,
    hook: String,
    score: i32,
}

/// `patience` — сколько ждать: выбор идёт в фоне. `None` — истории нет или она слабее `least`.
pub(super) async fn choose(
    claim: &topics::Claim,
    channel: EditorialChannel,
    subject: &str,
    found: &[EditorialFact],
    least: i32,
    patience: std::time::Duration,
) -> Result<Option<Pitch>, Silent> {
    let list: Vec<_> = found
        .iter()
        .enumerate()
        .map(|(i, f)| format!("{}. {}", i + 1, f.fact))
        .collect();
    let text = format!("Тема: {subject}\nФакты:\n{}", list.join("\n"));
    let answer = channel_voice::ask_within(
        patience,
        &claim.llm,
        &claim.model,
        vec![channel.task(TASK)],
        text,
    )
    .await?;
    let choice = facts::json_items::<Choice>(&answer).into_iter().next();
    Ok(choice.and_then(|c| accept(c, found, least)))
}

fn accept(choice: Choice, found: &[EditorialFact], least: i32) -> Option<Pitch> {
    let mut seen = std::collections::HashSet::new();
    let facts: Vec<_> = choice
        .facts
        .into_iter()
        .filter(|n| seen.insert(*n))
        .filter_map(|n| found.get(n.checked_sub(1)?).cloned())
        .take(5)
        .collect();
    let hook = choice.hook.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = choice.score >= least
        && facts.len() >= 2
        && topics::plain_line(&hook, 10, 300)
        && anime_mascots::speech::numbers_within(&hook, &facts::brief(&facts));
    fits.then_some(Pitch { facts, hook })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_strong_story_from_known_facts_is_accepted() {
        let found: Vec<_> = (1..=4)
            .map(|n| EditorialFact {
                fact: format!("Факт номер {n}."),
                quote: "q".into(),
            })
            .collect();
        let pick = |facts: &[usize], hook: &str, score| {
            let choice = Choice {
                facts: facts.to_vec(),
                hook: hook.into(),
                score,
            };
            accept(choice, &found, 4).map(|p| p.facts.iter().map(|f| f.fact.clone()).collect())
        };
        let hook = "Спешка сделала финал лучше.";
        let order: Option<Vec<String>> = pick(&[3, 1, 3, 9, 0], hook, 5);
        assert_eq!(order.unwrap(), ["Факт номер 3.", "Факт номер 1."]);
        assert_eq!(pick(&[3, 1], hook, 3), None, "слабая история");
        assert_eq!(pick(&[3], hook, 5), None, "один факт");
        assert_eq!(pick(&[3, 1], "Сняли за 7 дней.", 5), None, "чужое число");
        assert_eq!(pick(&[3, 1], "", 5), None);
    }
}
