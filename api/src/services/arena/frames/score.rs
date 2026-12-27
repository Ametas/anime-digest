//! Насколько выбор моделей совпал с отметками владельца.

use serde::Serialize;
use utoipa::ToSchema;

use super::{Answer, FrameMark, Marks, StoredTitle};

/// Итог одной модели. Выбор считается по обоим показам: кадр, выбранный дважды, считается дважды.
#[derive(Debug, Default, PartialEq, Serialize, ToSchema)]
pub struct FrameModelResult {
    pub model: String,
    /// Сколько ответов получено и сколько ждём.
    pub done: i64,
    pub total: i64,
    /// Что пошло не так, без повторов: например, провайдер не принимает картинки.
    pub errors: Vec<String>,
    /// Сколько раз модель выбирала кадр и чем он был для владельца; остальные — без отметки.
    pub picks: i64,
    pub good: i64,
    pub bad: i64,
    pub never: i64,
    /// Сколько запретных кадров было в показах с ответом и сколько из них модель назвала неподходящими.
    pub never_shown: i64,
    pub never_caught: i64,
    /// Сколько удачных кадров она зря назвала неподходящими.
    pub good_rejected: i64,
    /// Доля выбора, совпавшая между двумя показами, 0…1; `null` — двух ответов по одному тайтлу ещё нет.
    pub steady: Option<f64>,
    pub avg_latency_ms: Option<i64>,
}

/// Доля удачных кадров в наборе: столько набрал бы случайный выбор.
pub(super) fn chance(titles: &[StoredTitle], marks: &Marks) -> f64 {
    let all = titles.iter().map(|t| t.frames.len()).sum::<usize>();
    let good = marks.values().filter(|m| **m == FrameMark::Good).count();
    if all == 0 {
        0.0
    } else {
        good as f64 / all as f64
    }
}

/// Итоги по моделям в порядке ответов (`answers` отсортированы по модели).
pub(super) fn results(
    titles: &[StoredTitle],
    marks: &Marks,
    answers: &[Answer],
) -> Vec<FrameModelResult> {
    answers
        .chunk_by(|a, b| a.model == b.model)
        .map(|own| of_model(titles, marks, own))
        .collect()
}

fn of_model(titles: &[StoredTitle], marks: &Marks, answers: &[Answer]) -> FrameModelResult {
    let mut r = FrameModelResult {
        model: answers[0].model.clone(),
        done: answers.len() as i64,
        total: titles.len() as i64 * 2,
        ..Default::default()
    };
    let is = |id: &String, mark: FrameMark| marks.get(id) == Some(&mark);
    let count =
        |ids: &[String], mark: FrameMark| ids.iter().filter(|id| is(id, mark)).count() as i64;
    let mut latency = Vec::new();
    for a in answers {
        if let Some(e) = &a.error {
            if !r.errors.contains(e) {
                r.errors.push(e.clone());
            }
            continue;
        }
        latency.extend(a.latency_ms);
        r.picks += a.best.len() as i64;
        r.good += count(&a.best, FrameMark::Good);
        r.bad += count(&a.best, FrameMark::Bad);
        r.never += count(&a.best, FrameMark::Never);
        r.never_caught += count(&a.unfit, FrameMark::Never);
        r.good_rejected += count(&a.unfit, FrameMark::Good);
        r.never_shown += titles
            .iter()
            .filter(|t| t.title_id == a.title_id)
            .flat_map(|t| &t.frames)
            .filter(|f| is(&f.id, FrameMark::Never))
            .count() as i64;
    }
    let (mut same, mut most) = (0, 0);
    for pair in answers.chunk_by(|a, b| a.title_id == b.title_id) {
        if let [a, b] = pair
            && a.error.is_none()
            && b.error.is_none()
        {
            same += a.best.iter().filter(|id| b.best.contains(id)).count();
            most += a.best.len().max(b.best.len());
        }
    }
    r.steady = (most > 0).then(|| same as f64 / most as f64);
    r.avg_latency_ms =
        (!latency.is_empty()).then(|| latency.iter().sum::<i64>() / latency.len() as i64);
    r
}

#[cfg(test)]
mod tests {
    use super::super::StoredFrame;
    use super::*;

    #[test]
    fn picks_are_compared_with_the_marks_and_with_each_other() {
        let frame = |id: &str| StoredFrame {
            id: id.into(),
            url: String::new(),
            preview: String::new(),
        };
        let titles = vec![StoredTitle {
            title_id: 1,
            name: "Т".into(),
            frames: ["a", "b", "c", "d"].map(frame).to_vec(),
        }];
        let marks = Marks::from([
            ("a".into(), FrameMark::Good),
            ("b".into(), FrameMark::Bad),
            ("d".into(), FrameMark::Never),
        ]);
        let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let answer = |model: &str, best: &[&str], unfit: &[&str], error: Option<&str>| Answer {
            model: model.into(),
            title_id: 1,
            best: ids(best),
            unfit: ids(unfit),
            error: error.map(Into::into),
            latency_ms: error.is_none().then_some(100),
        };
        let got = results(
            &titles,
            &marks,
            &[
                answer("m", &["a", "b"], &["d"], None),
                answer("m", &["a", "c"], &["a"], None),
                answer("n", &[], &[], Some("no images")),
                answer("n", &[], &[], Some("no images")),
            ],
        );
        assert_eq!(chance(&titles, &marks), 0.25);
        assert_eq!(
            got[0],
            FrameModelResult {
                model: "m".into(),
                done: 2,
                total: 2,
                errors: vec![],
                picks: 4,
                good: 2,
                bad: 1,
                never: 0,
                never_shown: 2,
                never_caught: 1,
                good_rejected: 1,
                steady: Some(0.5),
                avg_latency_ms: Some(100),
            }
        );
        assert_eq!(got[1].errors, ["no images"]);
        assert_eq!((got[1].picks, got[1].steady), (0, None));
    }
}
