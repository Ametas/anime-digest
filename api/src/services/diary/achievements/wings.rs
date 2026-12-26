//! Рамки наград «Крылья» (`docs/achievement-motion.md`). Геометрия — в `frames/wings.json`: кольцо, перья, звезда и корона. Файл один на API и сайт: здесь из него
//! собирается неподвижная картинка, а сайт рисует из копии те же слои отдельно, чтобы ими двигать (`Medallion`, копию обновляет `make frames`).
//! Левое крыло — правое, повёрнутое на 180° вокруг центра.
use std::{
    collections::{BTreeMap, HashMap},
    sync::LazyLock,
};

use serde::Deserialize;

use super::art::AchievementRarity;

#[derive(Deserialize)]
struct Ring {
    full: String,
    /// С разрывом внизу под звезду.
    open: String,
}

#[derive(Deserialize)]
struct Crown {
    flare: String,
    base: String,
    star: String,
}

/// Краска мифической: `shine` нужна только сайту (перелив), в неподвижную картинку не входит.
#[derive(Deserialize)]
struct Paint {
    from: f32,
    to: f32,
    stops: Vec<(f32, String)>,
}

#[derive(Deserialize)]
struct Tier {
    color: String,
    /// Перья правого крыла: верхнее раскрывается от верха кольца, нижнее — от низа.
    upper: Vec<String>,
    lower: Vec<String>,
    star: bool,
    crown: bool,
}

#[derive(Deserialize)]
struct Wings {
    ring: Ring,
    feathers: HashMap<String, String>,
    star: String,
    /// Тёмная выемка под звезду внутри окна.
    notch: String,
    crown: Crown,
    paints: BTreeMap<String, Paint>,
    tiers: HashMap<String, Tier>,
}

static WINGS: LazyLock<Wings> = LazyLock::new(|| {
    serde_json::from_str(include_str!("frames/wings.json"))
        .expect("frames/wings.json проверяет тест")
});

/// Градиенты мифической (`paints`): вертикальные, в координатах холста; номер — имя краски.
fn gradients(paints: &BTreeMap<String, Paint>) -> String {
    let mut out = String::from("<defs>");
    for (name, p) in paints.iter().filter(|(n, _)| *n != "shine") {
        out.push_str(&format!(
            r#"<linearGradient id="m-{name}" gradientUnits="userSpaceOnUse" x1="80" y1="{}" x2="80" y2="{}">"#,
            p.from, p.to
        ));
        for (at, color) in &p.stops {
            out.push_str(&format!(r#"<stop offset="{at}" stop-color="{color}"/>"#));
        }
        out.push_str("</linearGradient>");
    }
    out + "</defs>"
}

/// Слой рамки поверх иллюстрации. Начинается с `</g>`: закрывает обрезку по кругу, открытую в `frames/base.svg`.
pub(super) fn frame(rarity: AchievementRarity) -> String {
    let w = &*WINGS;
    let t = &w.tiers[rarity.as_str()];
    let paint = |id: &str| {
        if t.crown {
            format!("url(#m-{id})")
        } else {
            t.color.clone()
        }
    };
    let path = |d: &str| format!(r#"<path d="{d}"/>"#);
    let mut out = String::from("</g>");
    if t.crown {
        out.push_str(&gradients(&w.paints));
    }
    let ring = if t.star {
        out.push_str(&format!(r##"<path d="{}" fill="#0b0813"/>"##, w.notch));
        &w.ring.open
    } else {
        &w.ring.full
    };
    out.push_str(&format!(
        r#"<path d="{ring}" fill="none" stroke="{}" stroke-width="2.3"/>"#,
        paint("ring")
    ));
    let wing: String = t
        .upper
        .iter()
        .chain(&t.lower)
        .map(|f| path(&w.feathers[f]))
        .collect();
    if !wing.is_empty() {
        out.push_str(&format!(
            r#"<g fill="{0}">{wing}</g><g fill="{0}" transform="rotate(180 80 80)">{wing}</g>"#,
            paint("wing")
        ));
    }
    if t.crown {
        out.push_str(&format!(
            r##"<g fill="url(#m-base)">{}</g><g fill="url(#m-crown)">{}</g>"##,
            path(&w.crown.base),
            path(&w.crown.flare)
        ));
        out.push_str(&format!(
            r#"<g fill="{}">{}</g>"#,
            t.color,
            path(&w.crown.star)
        ));
    }
    if t.star {
        out.push_str(&format!(r#"<g fill="{}">{}</g>"#, t.color, path(&w.star)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rarity_has_its_silhouette() {
        let count = |r, what: &str| frame(r).matches(what).count();
        use AchievementRarity::*;
        // кольцо; звезда; перья по обе стороны
        let paths: Vec<usize> = AchievementRarity::ALL
            .into_iter()
            .map(|r| count(r, "<path"))
            .collect();
        assert_eq!(paths, [1, 5, 7, 9, 11, 14]);
        assert!(count(Mythic, "Gradient id") == 4 && count(Legendary, "Gradient id") == 0);
    }
}
