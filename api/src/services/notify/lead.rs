//! Разбор времени уведомления, которое Pro вводит текстом: «3ч», «1ч34м», «час 25», «1 час 25 минут», «45 минут», «1:25», «1h30m».
//! Ориентир — явное «1 час 25 минут»; остальные записи терпимо сводятся к нему. Результат — минуты до выхода, 0..=180 (0 — точное время выхода).
//! Разбор живёт в API, а не в боте: сайт получает те же правила.

use crate::error::ApiError;

pub const MAX_LEAD_MINUTES: i32 = 180;

const HOUR_UNITS: &[&str] = &[
    "ч",
    "час",
    "часа",
    "часов",
    "h",
    "hr",
    "hrs",
    "hour",
    "hours",
];
const MINUTE_UNITS: &[&str] = &[
    "м",
    "мин",
    "минут",
    "минуты",
    "минуту",
    "m",
    "min",
    "mins",
    "minute",
    "minutes",
];
/// Связки, которые ничего не меняют: «1 hour and 25 minutes», «an hour».
const FILLERS: &[&str] = &["и", "and", "an"];
/// Слова, означающие «в момент выхода».
const EXACT_WORDS: &[&str] = &[
    "0",
    "сразу",
    "точно",
    "вмомент",
    "вмоментвыхода",
    "вовремя",
    "now",
    "exact",
    "ontime",
    "atrelease",
    "rightaway",
];

#[derive(Debug, PartialEq)]
enum Tok {
    Num(f64),
    Word(String),
    Colon,
}

fn hint() -> String {
    "Не понял время. Примеры: 3ч, 1ч34м, час 25, 1 час 25 минут, 45 минут. От 0 до 3 часов (0 — точное время выхода).".into()
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == ',' && !chars.get(i + 1).is_some_and(|n| n.is_ascii_digit()) {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (matches!(chars[i], '.' | ',')
                        && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit())))
            {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect::<String>().replace(',', ".");
            out.push(Tok::Num(text.parse().ok()?));
        } else if c == ':' {
            out.push(Tok::Colon);
            i += 1;
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            out.push(Tok::Word(chars[start..i].iter().collect()));
        } else {
            return None;
        }
    }
    Some(out)
}

/// Минуты до выхода из текста пользователя. Ошибка — `InvalidPayload` с подсказкой формата.
pub fn parse_lead(input: &str) -> Result<i32, ApiError> {
    let lowered = input.trim().to_lowercase();
    let squeezed: String = lowered.chars().filter(|c| !c.is_whitespace()).collect();
    if lowered.is_empty() {
        return Err(ApiError::invalid(hint()));
    }
    if EXACT_WORDS.contains(&squeezed.as_str()) {
        return Ok(0);
    }
    let toks = tokenize(&lowered).ok_or_else(|| ApiError::invalid(hint()))?;
    let minutes = fold(&toks).ok_or_else(|| ApiError::invalid(hint()))?;
    if !(0.0..=f64::from(MAX_LEAD_MINUTES)).contains(&minutes) {
        return Err(ApiError::invalid(format!(
            "Можно от 0 минут до 3 часов. {}",
            hint()
        )));
    }
    Ok(minutes.round() as i32)
}

fn fold(toks: &[Tok]) -> Option<f64> {
    // «1:25»
    if let [Tok::Num(h), Tok::Colon, Tok::Num(m)] = toks {
        return Some(h * 60.0 + m);
    }
    let mut total = 0.0;
    let mut pending: Option<f64> = None;
    let (mut seen_hour, mut seen_minute, mut seen_unit) = (false, false, false);
    for t in toks {
        match t {
            Tok::Num(n) => {
                if pending.is_some() {
                    return None; // два числа подряд без единицы
                }
                pending = Some(*n);
            }
            Tok::Word(w) if HOUR_UNITS.contains(&w.as_str()) => {
                if seen_hour || seen_minute {
                    return None; // «1ч 2ч», «30м 1ч»
                }
                total += pending.take().unwrap_or(1.0) * 60.0; // «час» без числа — один час
                seen_hour = true;
                seen_unit = true;
            }
            Tok::Word(w) if MINUTE_UNITS.contains(&w.as_str()) => {
                if seen_minute {
                    return None;
                }
                total += pending.take()?;
                seen_minute = true;
                seen_unit = true;
            }
            Tok::Word(w) if FILLERS.contains(&w.as_str()) => {}
            _ => return None,
        }
    }
    // число без единицы в конце: после часов — минуты («час 25»), само по себе — тоже минуты («45»)
    if let Some(n) = pending {
        if seen_minute {
            return None;
        }
        total += n;
    } else if !seen_unit {
        return None;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(s: &str) -> i32 {
        parse_lead(s).unwrap_or_else(|e| panic!("{s:?}: {e}"))
    }

    #[test]
    fn the_explicit_form_and_its_shorthand_mean_the_same() {
        for s in [
            "1 час 25 минут",
            "1ч25м",
            "1ч 25м",
            "час 25",
            "1:25",
            "1h25m",
            "1 hour 25 minutes",
            "1 hour and 25 min",
            "an hour and 25 minutes",
            "1 час 25 мин",
            "85",
            "85 мин",
            "85 минут",
        ] {
            assert_eq!(ok(s), 85, "{s}");
        }
    }

    #[test]
    fn hours_minutes_and_exact_time() {
        assert_eq!(ok("3ч"), 180);
        assert_eq!(ok("3 часа"), 180);
        assert_eq!(ok("час"), 60);
        assert_eq!(ok("2 часа"), 120);
        assert_eq!(ok("45 минут"), 45);
        assert_eq!(ok("1ч34м"), 94);
        assert_eq!(ok("  ЧАС  30  "), 90);
        for s in [
            "0",
            "on time",
            "at release",
            "сразу",
            "в момент выхода",
            "точно",
            "в момент",
        ] {
            assert_eq!(ok(s), 0, "{s}");
        }
        assert_eq!(ok("0м"), 0);
        // дробные часы: 1,25 ч = 75 минут, 1.5ч = 90
        assert_eq!(ok("1,25 часа"), 75);
        assert_eq!(ok("1.5ч"), 90);
    }

    #[test]
    fn garbage_and_out_of_range_values_are_rejected_with_a_hint() {
        for s in [
            "", "   ", "abc", "м", "1ч 2ч", "30м 1ч", "1 2", "3ч1м", "-5", "5м5м", "1ч:", "and",
        ] {
            // «3ч1м» (3 часа 1 минута) выходит за предел; остальное не разбирается
            let r = parse_lead(s);
            assert!(r.is_err(), "{s:?} -> {r:?}");
        }
        for s in ["181", "3ч1м", "4 часа", "24ч", "999"] {
            let e = parse_lead(s).unwrap_err().to_string();
            assert!(e.contains("от 0 минут до 3 часов"), "{s}: {e}");
        }
    }
}
