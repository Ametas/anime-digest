//! Переключатели настроения (R15): вкус зависит от настроения, поэтому выдачу можно сдвинуть пресетом — «полегче», «помрачнее», «романтика»,
//! «экшен», «подумать». Пресет — целевые половины шкал тегов-уровней (0–1 «низко», 2–3 «высоко»). Это мягкая добавка к порядку, а не фильтр:
//! подходящее по уровням поднимается, неподходящее опускается, у неразмеченного тайтла добавки нет (он не наказывается за отсутствие разметки).

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::order::Candidate;
use anime_core::error::ApiError;

/// Самая большая добавка (и самый большой штраф) настроения к порядку: сопоставима с силой вкуса, чтобы пресет заметно сдвигал выдачу.
pub const WEIGHT: f64 = 0.6;
/// Сколько пресетов можно включить сразу: тон (один из `TONES`) и все независимые.
pub const MAX_MOODS: usize = 4;

/// Тон: «полегче» или «помрачнее», вместе нельзя (клиент показывает одной шкалой с положением «как обычно»).
pub const TONES: [Mood; 2] = [Mood::Light, Mood::Dark];
/// Независимые переключатели в порядке показа.
pub const INDEPENDENT: [Mood; 3] = [Mood::Romance, Mood::Action, Mood::Deep];

/// Настроение подбора.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    /// Полегче: юмор выше, мрачность и напряжение ниже.
    Light,
    /// Помрачнее: мрачность и напряжение выше.
    Dark,
    /// Романтика выше.
    Romance,
    /// Экшен: темп и насилие выше.
    Action,
    /// Подумать: сложный сюжет.
    Deep,
}

impl Mood {
    /// Целевые шкалы: тег-уровень и нужна ли его верхняя половина (2–3) или нижняя (0–1).
    fn targets(self) -> &'static [(&'static str, bool)] {
        match self {
            Mood::Light => &[("comedy", true), ("darkness", false), ("tension", false)],
            Mood::Dark => &[("darkness", true), ("tension", true)],
            Mood::Romance => &[("romance", true)],
            Mood::Action => &[("pace", true), ("violence", true)],
            Mood::Deep => &[("complexity", true)],
        }
    }
}

impl FromStr for Mood {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "light" => Ok(Mood::Light),
            "dark" => Ok(Mood::Dark),
            "romance" => Ok(Mood::Romance),
            "action" => Ok(Mood::Action),
            "deep" => Ok(Mood::Deep),
            _ => Err(()),
        }
    }
}

/// Не больше [`MAX_MOODS`], без повторов и без взаимоисключающих «полегче» и «помрачнее».
pub fn validate(moods: &[Mood]) -> Result<(), ApiError> {
    if moods.len() > MAX_MOODS {
        return Err(ApiError::invalid("too many moods"));
    }
    if moods
        .iter()
        .enumerate()
        .any(|(i, m)| moods[..i].contains(m))
    {
        return Err(ApiError::invalid("repeated mood"));
    }
    if moods.contains(&Mood::Light) && moods.contains(&Mood::Dark) {
        return Err(ApiError::invalid("moods light and dark exclude each other"));
    }
    Ok(())
}

/// Насколько уровень `level` (0–3) попадает в нужную половину шкалы: крайний уровень — полностью, соседний с границей — на три четверти.
fn closeness(level: i16, high: bool) -> f64 {
    let up = [0.0, 0.25, 0.75, 1.0][level.clamp(0, 3) as usize];
    if high { up } else { 1.0 - up }
}

/// Добавка настроения к порядку кандидата: среднее попадание по всем целевым шкалам пресетов, перенесённое в ±[`WEIGHT`]. Шкалы без уровня у кандидата
/// не учитываются; если ни одной нет (тайтл не размечен), добавки нет.
pub fn bonus(c: &Candidate, moods: &[Mood]) -> f64 {
    let levels = |key: &str| {
        c.tag_keys
            .iter()
            .zip(&c.tag_levels)
            .find(|(k, _)| k.as_str() == key)
            .and_then(|(_, l)| *l)
    };
    let hits: Vec<f64> = moods
        .iter()
        .flat_map(|m| m.targets())
        .filter_map(|(key, high)| levels(key).map(|l| closeness(l, *high)))
        .collect();
    if hits.is_empty() {
        return 0.0;
    }
    let fit = hits.iter().sum::<f64>() / hits.len() as f64;
    WEIGHT * (2.0 * fit - 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(levels: &[(&str, i16)]) -> Candidate {
        Candidate {
            id: 1,
            score: Some(7.0),
            members: 1000,
            genre_ids: vec![],
            genre_names: vec![],
            tag_keys: levels.iter().map(|(k, _)| (*k).to_string()).collect(),
            tag_levels: levels.iter().map(|(_, l)| Some(*l)).collect(),
            franchise: None,
            popularity: 0.5,
        }
    }

    #[test]
    fn a_matching_title_rises_an_opposite_one_falls_and_an_untagged_one_stays() {
        let funny = cand(&[("comedy", 3), ("darkness", 0), ("tension", 0)]);
        let grim = cand(&[("comedy", 0), ("darkness", 3), ("tension", 3)]);
        let untagged = cand(&[]);
        assert!((bonus(&funny, &[Mood::Light]) - WEIGHT).abs() < 1e-12);
        assert!((bonus(&grim, &[Mood::Light]) + WEIGHT).abs() < 1e-12);
        assert!((bonus(&grim, &[Mood::Dark]) - WEIGHT).abs() < 1e-12);
        assert_eq!(bonus(&untagged, &[Mood::Light]), 0.0);
        assert_eq!(bonus(&funny, &[]), 0.0, "без настроения порядок прежний");
        // уровень у границы весит меньше крайнего
        let mild = cand(&[("romance", 2)]);
        assert!(bonus(&mild, &[Mood::Romance]) > 0.0 && bonus(&mild, &[Mood::Romance]) < WEIGHT);
        // шкалы без уровня не учитываются: «экшен» по одному темпу
        let fast = cand(&[("pace", 3)]);
        assert!((bonus(&fast, &[Mood::Action]) - WEIGHT).abs() < 1e-12);
    }

    #[test]
    fn moods_are_parsed_and_validated() {
        assert_eq!("deep".parse::<Mood>(), Ok(Mood::Deep));
        assert!("happy".parse::<Mood>().is_err());
        assert!(validate(&[Mood::Light, Mood::Romance]).is_ok());
        assert!(validate(&[Mood::Light, Mood::Dark]).is_err());
        assert!(validate(&[Mood::Deep, Mood::Deep]).is_err());
        assert!(validate(&[Mood::Light, Mood::Romance, Mood::Action, Mood::Deep]).is_ok());
        assert!(
            validate(&[
                Mood::Light,
                Mood::Romance,
                Mood::Action,
                Mood::Deep,
                Mood::Dark
            ])
            .is_err()
        );
    }
}
