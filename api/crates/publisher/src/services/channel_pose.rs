//! Какую позу маскота рисовать на обложке. Не по кругу: две последние позы этого автора пропускаем, из остальных выбираем случайно, а подходящая
//! к рубрике выпадает чаще. Поза закрепляется за выпуском: переписанный текст выходит с той же картинкой.
use super::editorial::EditorialRubric::{self, *};
use anime_mascots::Mascot::{self, *};
use sqlx::PgPool;

/// Сколько последних выпусков автора не должны повториться в новом.
const APART: usize = 2;
/// Во сколько раз чаще выпадает подходящая поза.
const FIT: u64 = 3;

/// Чья обложка: выпуск рубрики или дайджест (у них свои номера).
#[derive(Clone, Copy)]
pub(super) enum Issue {
    Edition(i64, EditorialRubric),
    Digest(i64),
}

impl Issue {
    fn key(self) -> String {
        match self {
            Issue::Edition(id, _) => format!("e{id}"),
            Issue::Digest(id) => format!("d{id}"),
        }
    }

    /// Случайное, но постоянное число выпуска (splitmix64): повторная подготовка выберет то же.
    fn dice(self) -> u64 {
        let (id, salt) = match self {
            Issue::Edition(id, _) => (id, 0),
            Issue::Digest(id) => (id, 1 << 62),
        };
        let mut x = (id.unsigned_abs() ^ salt).wrapping_add(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    /// Подходит ли поза по смыслу: с блокнотом — итоги и планы, с книгой — разборы, с попкорном — подборки.
    fn suits(self, author: Mascot, pose: &str) -> bool {
        let rubric = match self {
            Issue::Edition(_, rubric) => rubric.twin(),
            Issue::Digest(_) => None,
        };
        match (author, pose) {
            (Aya, "toast") => matches!(rubric, Some(Weekend | Recap)),
            (Aya, "shoulder") => matches!(rubric, Some(Hidden | News)),
            (Aya, "chair") => matches!(rubric, Some(Thoughts | Binge)),
            (Rei, "notebook") => matches!(rubric, None | Some(Focus | Recap)),
            (Rei, "glasses") => matches!(rubric, Some(Details | Microscope)),
            (Rei, "espresso") => matches!(rubric, None | Some(Thoughts)),
            (Yuki, "book") => matches!(rubric, Some(Details | Microscope | Hidden)),
            (Yuki, "hourglass") => matches!(rubric, None | Some(Recap | Binge)),
            (Yuki, "lily") => matches!(rubric, Some(Thoughts | Weekend)),
            (Kai, "clapperboard") => matches!(rubric, Some(News | Focus | Details)),
            (Kai, "point") => matches!(rubric, None | Some(Hidden)),
            (Kai, "popcorn") => matches!(rubric, Some(Weekend | Binge)),
            _ => false,
        }
    }

    fn choose(self, author: Mascot, recent: &[String]) -> &'static str {
        let free: Vec<_> = author
            .poses()
            .into_iter()
            .filter(|p| !recent.iter().take(APART).any(|r| r == p))
            .map(|p| (p, if self.suits(author, p) { FIT } else { 1 }))
            .collect();
        let mut left = self.dice() % free.iter().map(|(_, weight)| weight).sum::<u64>();
        for (pose, weight) in &free {
            if left < *weight {
                return pose;
            }
            left -= weight;
        }
        author.poses()[0]
    }
}

/// Поза для обложки. Историю ведём вместе с тестами: иначе несколько проверок подряд показали бы одну и ту же картинку.
pub(super) async fn pick(
    db: &PgPool,
    author: Mascot,
    issue: Issue,
) -> Result<&'static str, sqlx::Error> {
    // по одной записи на выпуск, последние первыми; сам выпуск — если его уже готовили
    let used: Vec<(String, String)> = sqlx::query_as(
        "select key,pose from (
            select distinct on (key) key,pose,at from (
                select 'e'||id as key,pose,started_at as at from hub.editorial_versions where author=$1 and pose is not null
                union all
                select 'd'||id,pose,started_at from hub.channel_digest where author=$1 and pose is not null
            ) covers order by key,at desc nulls last
        ) latest order by key=$2 desc,at desc nulls last limit $3",
    )
    .bind(author.name())
    .bind(issue.key())
    .bind(APART as i64 + 1)
    .fetch_all(db)
    .await?;
    let own = issue.key();
    if let Some((_, pose)) = used.first().filter(|(key, _)| *key == own)
        && let Some(pose) = author.poses().into_iter().find(|p| p == pose)
    {
        return Ok(pose);
    }
    let recent: Vec<String> = used.into_iter().map(|(_, pose)| pose).collect();
    Ok(issue.choose(author, &recent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_two_poses_never_come_back_and_the_order_is_not_a_circle() {
        for author in Mascot::ALL {
            let mut history: Vec<String> = vec![];
            for id in 1..=400 {
                let pose = Issue::Edition(id, News).choose(author, &history);
                assert!(!history.iter().take(APART).any(|p| p == pose));
                history.insert(0, pose.to_owned());
            }
            // после одной и той же пары поз бывает разное продолжение
            let mut next = std::collections::HashMap::<_, std::collections::HashSet<_>>::new();
            for w in history.windows(3) {
                next.entry((&w[2], &w[1])).or_default().insert(&w[0]);
            }
            assert!(next.values().all(|n| n.len() == 2), "{author:?}: {next:?}");
            assert_eq!(
                history
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                4
            );
        }
    }

    #[test]
    fn a_fitting_pose_comes_up_more_often_but_does_not_take_over() {
        let count = |rubric| {
            (1..=1000)
                .filter(|id| Issue::Edition(*id, rubric).choose(Kai, &[]) == "popcorn")
                .count()
        };
        // три доли из шести против одной из шести
        assert!((430..570).contains(&count(Weekend)), "{}", count(Weekend));
        assert!((110..230).contains(&count(News)), "{}", count(News));
    }

    #[test]
    fn every_pose_but_the_original_has_its_own_rubrics() {
        for author in Mascot::ALL {
            for pose in &author.poses()[1..] {
                let digest = Issue::Digest(1).suits(author, pose);
                assert!(
                    digest
                        || EditorialRubric::ALL
                            .iter()
                            .any(|r| Issue::Edition(1, *r).suits(author, pose)),
                    "{author:?} {pose}"
                );
            }
        }
    }
}
