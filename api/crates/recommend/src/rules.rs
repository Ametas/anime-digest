//! Правила «кандидат × дневник»: показывать ли тайтл в рекомендациях и с какой пометкой. Одно место для бесплатного подбора, «Продолжений»
//! и ИИ-чата; бесплатный подбор и чат отличаются тем, КТО предложил кандидата, а не тем, что с ним делать.
//!
//! | Кандидат | Решение |
//! |---|---|
//! | уже в дневнике (смотрю, просмотрено, отложено, брошено) | скрыть |
//! | в «планах» | показать с пометкой «в планах» (настройка `include_planned`) |
//! | побочная история | скрыть (настройка `include_side`: показать с пометкой) |
//! | следующая часть основной истории после просмотренной, которая не разонравилась | показать «продолжение: вы смотрели …» |
//! | следующая часть, а предыдущую смотрят прямо сейчас или отложили (решение владельца 10.12.2026) | показать «продолжение: вы смотрите …» |
//! | следующая часть, а предыдущая брошена или не понравилась | скрыть |
//! | часть, до которой не досмотрены более ранние (между просмотренной и кандидатом есть непросмотренная) | скрыть: предложится та, что идёт следующей |
//! | более ранняя часть основной истории, чем уже просмотренная (приквел, пропущенный сезон) | показать с бейджем «приквел» (настройка `include_prequels`) |
//! | франшиза без записей в дневнике или тайтл без франшизы | показать как новое |
//!
//! Основная и побочная история — по признаку каталога, а без него по виду тайтла (`providers::story::is_side`); тогда ответ помечается `approximate`.
//! Чем меньше известно о франшизе, тем охотнее показываем: лишняя карточка лучше скрытой нужной.

use std::collections::HashMap;

use sqlx::{FromRow, PgPool};

use super::taste::{self, Affinity};
use anime_core::{diary::Status, error::ApiError, vocab::VOCAB_VERSION};
use anime_providers::{MediaType, story::is_side};

/// Настройки рекомендаций (переключатели на странице).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Показывать побочные истории (спешлы, пересказы, спин-оффы). Умолчание берётся из настройки дневника «только основная история».
    pub include_side: bool,
    /// Показывать более ранние части основной истории с бейджем «приквел».
    pub include_prequels: bool,
    /// Показывать тайтлы из «планов» с пометкой.
    pub include_planned: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            include_side: false,
            include_prequels: true,
            include_planned: true,
        }
    }
}

/// Запись пользователя о тайтле франшизы.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    pub status: Status,
    /// Отношение по профилю вкуса; нет сигнала (например, «в планах») — `None`.
    pub affinity: Option<Affinity>,
}

/// Тайтл франшизы. Список передаётся в порядке выхода.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sibling {
    pub title_id: i64,
    /// Признак «побочная история» из каталога; `None` — ещё неизвестно.
    pub side: Option<bool>,
    pub kind: Option<String>,
    pub diary: Option<Seen>,
}

/// Пометка показанного кандидата.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    /// Новое для пользователя.
    Fresh,
    /// Уже в «планах».
    Planned,
    /// Продолжение тайтла `after`, который пользователь досмотрел (`in_progress: false`) или смотрит или отложил (`true`).
    Sequel { after: i64, in_progress: bool },
    /// Более ранняя часть основной истории.
    Prequel,
    /// Побочная история.
    SideStory,
}

/// Почему кандидат скрыт.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HideReason {
    InDiary,
    PlannedHidden,
    SideStory,
    PrequelsHidden,
    PreviousDisliked,
    /// Раньше идёт часть, которую пользователь ещё не смотрел: предлагается она.
    NotNext,
    /// Тайтла нет в каталоге или он невидим.
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Show(Label),
    Hide(HideReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub verdict: Verdict,
    /// Решение опиралось на догадку по виду тайтла: у части франшизы признака «побочная» ещё нет.
    pub approximate: bool,
}

/// Решает судьбу кандидата. `franchise` — вся франшиза в порядке выхода, кандидат среди её тайтлов; тайтл без франшизы — список из него одного.
pub fn decide(candidate: i64, franchise: &[Sibling], opts: &Options) -> Decision {
    let approximate = franchise.len() > 1 && franchise.iter().any(|s| s.side.is_none());
    let done = |verdict| Decision {
        verdict,
        approximate,
    };
    let Some(at) = franchise.iter().position(|s| s.title_id == candidate) else {
        return Decision {
            verdict: Verdict::Hide(HideReason::Unavailable),
            approximate: false,
        };
    };
    let me = &franchise[at];
    if let Some(seen) = me.diary {
        return done(match (seen.status, opts.include_planned) {
            (Status::Planned, true) => Verdict::Show(Label::Planned),
            (Status::Planned, false) => Verdict::Hide(HideReason::PlannedHidden),
            _ => Verdict::Hide(HideReason::InDiary),
        });
    }
    let side_of = |s: &Sibling| is_side(s.side, s.kind.as_deref());
    if side_of(me) {
        return done(if opts.include_side {
            Verdict::Show(Label::SideStory)
        } else {
            Verdict::Hide(HideReason::SideStory)
        });
    }
    // начатые и просмотренные части основной истории (в «планах» — ещё не смотрел)
    let watched_main = |i: usize| {
        let s = &franchise[i];
        !side_of(s) && s.diary.is_some_and(|d| d.status != Status::Planned)
    };
    if (at + 1..franchise.len()).any(watched_main) {
        // уже смотрит более поздние части: кандидат — приквел (или пропущенный сезон)
        return done(if opts.include_prequels {
            Verdict::Show(Label::Prequel)
        } else {
            Verdict::Hide(HideReason::PrequelsHidden)
        });
    }
    let Some(last) = (0..at).rev().find(|i| watched_main(*i)) else {
        return done(Verdict::Show(Label::Fresh));
    };
    // между последней просмотренной частью и кандидатом есть непросмотренная часть основной истории: сначала она
    let skipped = (last + 1..at).any(|i| {
        let s = &franchise[i];
        !side_of(s) && s.diary.is_none_or(|d| d.status == Status::Planned)
    });
    if skipped {
        return done(Verdict::Hide(HideReason::NotNext));
    }
    let prev = &franchise[last];
    let seen = prev.diary.expect("watched_main гарантирует запись");
    done(match seen.status {
        Status::Dropped => Verdict::Hide(HideReason::PreviousDisliked),
        // начатое и отложенное продолжением тоже считается, пока не брошено; оценка тут может быть уже поставлена («не понравилось» отбивает)
        _ if seen.affinity == Some(Affinity::Disliked) => {
            Verdict::Hide(HideReason::PreviousDisliked)
        }
        status => Verdict::Show(Label::Sequel {
            after: prev.title_id,
            in_progress: matches!(status, Status::Watching | Status::OnHold),
        }),
    })
}

#[derive(FromRow)]
struct Row {
    candidate: i64,
    title_id: i64,
    side_story: Option<bool>,
    kind: Option<String>,
    status: Option<Status>,
}

/// Манга дневника, связанная с кандидатом напрямую: он её продолжает (`sequel`) или идёт перед ней.
#[derive(FromRow)]
struct Neighbour {
    candidate: i64,
    title_id: i64,
    sequel: bool,
    status: Status,
}

/// То же решение для манги: порядок частей задают связи «следующая часть» (`catalog.v_manga_sequels`), а не франшиза. `near` — начатые соседние части.
fn decide_manga(
    base: Decision,
    near: &[Neighbour],
    affinity: &HashMap<i64, Affinity>,
    opts: &Options,
) -> Decision {
    if base.verdict != Verdict::Show(Label::Fresh) || near.is_empty() {
        return base;
    }
    let before = || near.iter().filter(|n| n.sequel);
    let bad = |n: &Neighbour| {
        n.status == Status::Dropped || affinity.get(&n.title_id) == Some(&Affinity::Disliked)
    };
    let going = |n: &Neighbour| matches!(n.status, Status::Watching | Status::OnHold);
    let verdict = if before().any(bad) {
        Verdict::Hide(HideReason::PreviousDisliked)
    } else if let Some(prev) = before().min_by_key(|n| (going(n), n.title_id)) {
        Verdict::Show(Label::Sequel {
            after: prev.title_id,
            in_progress: going(prev),
        })
    } else if opts.include_prequels {
        Verdict::Show(Label::Prequel)
    } else {
        Verdict::Hide(HideReason::PrequelsHidden)
    };
    Decision { verdict, ..base }
}

/// Начатые пользователем части, соседние с кандидатами, и отношение к ним.
async fn neighbours(
    db: &PgPool,
    user_id: i64,
    candidates: &[i64],
) -> Result<(HashMap<i64, Vec<Neighbour>>, HashMap<i64, Affinity>), ApiError> {
    let rows: Vec<Neighbour> = sqlx::query_as(
        "select l.next_id as candidate, l.title_id, true as sequel, e.status
         from catalog.v_manga_sequels l join diary.entries e on e.title_id = l.title_id and e.user_id = $1 and e.status <> 'planned'
         where l.next_id = any($2)
         union all
         select l.title_id, l.next_id, false, e.status
         from catalog.v_manga_sequels l join diary.entries e on e.title_id = l.next_id and e.user_id = $1 and e.status <> 'planned'
         where l.title_id = any($2)",
    )
    .bind(user_id)
    .bind(candidates)
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Ok(Default::default());
    }
    let profile = taste::load_of(db, user_id, &[MediaType::Manga], VOCAB_VERSION).await?;
    let affinity = profile
        .titles
        .iter()
        .map(|t| (t.title_id, t.affinity))
        .collect();
    let mut near: HashMap<i64, Vec<Neighbour>> = HashMap::new();
    for r in rows {
        near.entry(r.candidate).or_default().push(r);
    }
    Ok((near, affinity))
}

/// Решения по кандидатам для пользователя. Манга во франшизы не входит: её части связывает `decide_manga`. Видимость и 18+ — единый предикат `visible_any!`: невидимый или неизвестный тайтл получает
/// `Hide(Unavailable)`. Порядок результата повторяет порядок `candidates`.
pub async fn evaluate(
    db: &PgPool,
    user_id: i64,
    candidates: &[i64],
    opts: &Options,
) -> Result<Vec<(i64, Decision)>, ApiError> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let profile = taste::load(db, user_id).await?;
    let affinity: HashMap<i64, Affinity> = profile
        .titles
        .iter()
        .map(|t| (t.title_id, t.affinity))
        .collect();
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "select c.id as candidate, t.id as title_id, case when t.media_type = 'manga' then false else ft.side_story end as side_story, t.kind, e.status
         from unnest($2::bigint[]) as c(id)
         left join catalog.franchise_titles cf on cf.title_id = c.id
         join lateral (
             select f.title_id from catalog.franchise_titles f where f.franchise_id = cf.franchise_id
             union
             select c.id
         ) s(title_id) on true
         join catalog.titles t on t.id = s.title_id and ",
        visible_any!("t"),
        "
         left join catalog.franchise_titles ft on ft.title_id = t.id
         left join diary.entries e on e.user_id = $1 and e.title_id = t.id
         order by c.id, t.aired_on nulls last, t.id"
    ))
    .bind(user_id)
    .bind(candidates)
    .fetch_all(db)
    .await?;
    let mut by_candidate: HashMap<i64, Vec<Sibling>> = HashMap::new();
    for r in rows {
        by_candidate.entry(r.candidate).or_default().push(Sibling {
            title_id: r.title_id,
            side: r.side_story,
            kind: r.kind,
            diary: r.status.map(|status| Seen {
                status,
                affinity: affinity.get(&r.title_id).copied(),
            }),
        });
    }
    let (near, manga_affinity) = neighbours(db, user_id, candidates).await?;
    Ok(candidates
        .iter()
        .map(|id| {
            let franchise = by_candidate.get(id).map(Vec::as_slice).unwrap_or(&[]);
            let decision = decide(*id, franchise, opts);
            let near = near.get(id).map(Vec::as_slice).unwrap_or(&[]);
            (*id, decide_manga(decision, near, &manga_affinity, opts))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: i64, side: Option<bool>, status: Option<Status>, aff: Option<Affinity>) -> Sibling {
        Sibling {
            title_id: id,
            side,
            kind: Some("tv".into()),
            diary: status.map(|status| Seen {
                status,
                affinity: aff,
            }),
        }
    }

    fn main_title(id: i64, status: Option<Status>, aff: Option<Affinity>) -> Sibling {
        s(id, Some(false), status, aff)
    }

    fn verdict(candidate: i64, f: &[Sibling]) -> Verdict {
        decide(candidate, f, &Options::default()).verdict
    }

    const LIKED: Option<Affinity> = Some(Affinity::Liked);

    #[test]
    fn a_title_in_the_diary_is_hidden_and_a_planned_one_is_marked() {
        for status in [
            Status::Watching,
            Status::Completed,
            Status::OnHold,
            Status::Dropped,
        ] {
            let f = [main_title(1, Some(status), None)];
            assert_eq!(verdict(1, &f), Verdict::Hide(HideReason::InDiary));
        }
        let planned = [main_title(1, Some(Status::Planned), None)];
        assert_eq!(verdict(1, &planned), Verdict::Show(Label::Planned));
        let off = Options {
            include_planned: false,
            ..Options::default()
        };
        assert_eq!(
            decide(1, &planned, &off).verdict,
            Verdict::Hide(HideReason::PlannedHidden)
        );
    }

    #[test]
    fn a_title_without_a_franchise_or_a_diary_trace_is_fresh() {
        assert_eq!(
            verdict(1, &[main_title(1, None, None)]),
            Verdict::Show(Label::Fresh)
        );
        // во франшизе, где пользователь ничего не смотрел
        let f = [main_title(1, None, None), main_title(2, None, None)];
        assert_eq!(verdict(2, &f), Verdict::Show(Label::Fresh));
    }

    #[test]
    fn the_second_season_of_a_watched_show_is_a_sequel() {
        // сценарий владельца: посмотрел первый сезон, о втором не знал
        let f = [
            main_title(1, Some(Status::Completed), LIKED),
            main_title(2, None, None),
        ];
        assert_eq!(
            verdict(2, &f),
            Verdict::Show(Label::Sequel {
                after: 1,
                in_progress: false
            })
        );
        // просмотрено без оценки (сигнала нет) — тоже продолжение
        let unrated = [
            main_title(1, Some(Status::Completed), None),
            main_title(2, None, None),
        ];
        assert_eq!(
            verdict(2, &unrated),
            Verdict::Show(Label::Sequel {
                after: 1,
                in_progress: false
            })
        );
        // нейтральная оценка не отбивает продолжение
        let neutral = [
            main_title(1, Some(Status::Completed), Some(Affinity::Neutral)),
            main_title(2, None, None),
        ];
        assert_eq!(
            verdict(2, &neutral),
            Verdict::Show(Label::Sequel {
                after: 1,
                in_progress: false
            })
        );
    }

    #[test]
    fn no_sequel_after_a_disliked_or_dropped_part() {
        let after = |status, aff| [main_title(1, Some(status), aff), main_title(2, None, None)];
        assert_eq!(
            verdict(2, &after(Status::Completed, Some(Affinity::Disliked))),
            Verdict::Hide(HideReason::PreviousDisliked)
        );
        assert_eq!(
            verdict(2, &after(Status::Dropped, None)),
            Verdict::Hide(HideReason::PreviousDisliked)
        );
    }

    #[test]
    fn a_sequel_of_a_title_being_watched_or_on_hold_is_shown_as_in_progress() {
        // решение владельца 10.12.2026: если предыдущая часть не брошена, продолжение показываем
        let after = |status| [main_title(1, Some(status), None), main_title(2, None, None)];
        for status in [Status::Watching, Status::OnHold] {
            assert_eq!(
                verdict(2, &after(status)),
                Verdict::Show(Label::Sequel {
                    after: 1,
                    in_progress: true
                })
            );
        }
    }

    #[test]
    fn only_the_next_part_is_offered_not_the_one_after_it() {
        let f = [
            main_title(1, Some(Status::Completed), LIKED),
            main_title(2, None, None),
            main_title(3, None, None),
        ];
        assert_eq!(
            verdict(2, &f),
            Verdict::Show(Label::Sequel {
                after: 1,
                in_progress: false
            })
        );
        assert_eq!(verdict(3, &f), Verdict::Hide(HideReason::NotNext));
        // второй сезон в «планах» — он и есть следующий, третий не предлагаем
        let planned_second = [
            main_title(1, Some(Status::Completed), LIKED),
            main_title(2, Some(Status::Planned), None),
            main_title(3, None, None),
        ];
        assert_eq!(
            verdict(3, &planned_second),
            Verdict::Hide(HideReason::NotNext)
        );
    }

    #[test]
    fn an_earlier_part_than_the_watched_one_is_a_prequel_with_a_toggle() {
        let f = [
            main_title(1, None, None),
            main_title(2, Some(Status::Completed), LIKED),
        ];
        assert_eq!(verdict(1, &f), Verdict::Show(Label::Prequel));
        let off = Options {
            include_prequels: false,
            ..Options::default()
        };
        assert_eq!(
            decide(1, &f, &off).verdict,
            Verdict::Hide(HideReason::PrequelsHidden)
        );
        // пропущенный сезон между двумя просмотренными — тоже «ранняя часть», а не продолжение
        let gap = [
            main_title(1, Some(Status::Completed), LIKED),
            main_title(2, None, None),
            main_title(3, Some(Status::Completed), LIKED),
        ];
        assert_eq!(verdict(2, &gap), Verdict::Show(Label::Prequel));
    }

    #[test]
    fn side_stories_follow_the_toggle_and_do_not_anchor_a_sequel() {
        let special = s(2, Some(true), None, None);
        let f = [
            main_title(1, Some(Status::Completed), LIKED),
            special.clone(),
            main_title(3, None, None),
        ];
        assert_eq!(verdict(2, &f), Verdict::Hide(HideReason::SideStory));
        let with_side = Options {
            include_side: true,
            ..Options::default()
        };
        assert_eq!(
            decide(2, &f, &with_side).verdict,
            Verdict::Show(Label::SideStory)
        );
        // спешл между сезонами не мешает продолжению
        assert_eq!(
            verdict(3, &f),
            Verdict::Show(Label::Sequel {
                after: 1,
                in_progress: false
            })
        );
        // просмотренный спешл не делает следующий сезон «продолжением»: якорь — основная история
        let watched_special = [
            s(1, Some(true), Some(Status::Completed), LIKED),
            main_title(2, None, None),
        ];
        assert_eq!(verdict(2, &watched_special), Verdict::Show(Label::Fresh));
    }

    #[test]
    fn without_the_side_flag_the_kind_decides_and_the_answer_is_approximate() {
        let ova = Sibling {
            title_id: 2,
            side: None,
            kind: Some("ova".into()),
            diary: None,
        };
        let f = [main_title(1, Some(Status::Completed), LIKED), ova];
        let d = decide(2, &f, &Options::default());
        assert_eq!(d.verdict, Verdict::Hide(HideReason::SideStory));
        assert!(d.approximate);
        // тайтл без франшизы признака не требует
        let lone = [Sibling {
            title_id: 5,
            side: None,
            kind: Some("tv".into()),
            diary: None,
        }];
        let d = decide(5, &lone, &Options::default());
        assert_eq!(d.verdict, Verdict::Show(Label::Fresh));
        assert!(!d.approximate);
    }

    #[test]
    fn an_unknown_candidate_is_unavailable() {
        assert_eq!(
            verdict(9, &[main_title(1, None, None)]),
            Verdict::Hide(HideReason::Unavailable)
        );
        assert_eq!(verdict(9, &[]), Verdict::Hide(HideReason::Unavailable));
    }
}
