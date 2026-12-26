//! Сезоны самой манхвы: «S1: 78 Chapters + Prologue». В заметках о ней главы бывают со счётом внутри сезона («S2, Chap 110»), и без этого списка
//! такое место с общим числом глав не сравнить. Список источник отдаёт текстом в поле `status`.

/// Один сезон.
#[derive(Debug, Clone, PartialEq)]
struct Arc {
    /// Номер; у вставок вроде «S2.5» дробный.
    season: f64,
    chapters: i32,
    prologue: bool,
    /// С какой главы общего счёта начинается; источник пишет это, если счёт сквозной: «(42-112)».
    first: Option<i32>,
}

impl Arc {
    fn size(&self) -> i32 {
        self.chapters + i32::from(self.prologue)
    }

    /// «**S1:** 40 Chapters (1-40)», «S1: Prologue + 110 Chapters (1-110)».
    fn read(line: &str) -> Option<Self> {
        let line = line.replace(['*', '\\'], "").trim().to_lowercase();
        let (number, rest) = line.strip_prefix('s')?.split_once(':')?;
        let (before, after) = rest.split_once("chapter")?;
        let first = after.split_once('(').and_then(|(_, range)| {
            let (from, _) = range.split_once(['-', '~', '–'])?;
            from.trim().parse().ok()
        });
        Some(Self {
            season: number.trim().parse().ok()?,
            chapters: before.split_whitespace().last()?.parse().ok()?,
            prologue: rest.contains("prologue"),
            first,
        })
    }
}

/// Место в общем счёте глав.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub chapter: f64,
    /// Сезон и глава в нём, если источник и читалки считают главы внутри сезона; пролог — нулевая.
    pub own: Option<(u32, f64)>,
}

#[derive(Debug, Clone, Default)]
pub struct Arcs(Vec<Arc>);

impl Arcs {
    pub fn read(status: &str) -> Self {
        Self(status.lines().filter_map(Arc::read).collect())
    }

    fn at(&self, season: u32) -> Option<usize> {
        // без первого сезона общий счёт не сложить
        if self.0.first()?.season != 1.0 {
            return None;
        }
        self.0.iter().position(|a| a.season == f64::from(season))
    }

    /// Глава `chapter` сезона `season`; `None` — сезона в списке нет или глав в нём меньше.
    pub fn spot(&self, season: u32, chapter: f64) -> Option<Spot> {
        let at = self.at(season)?;
        let arc = &self.0[at];
        let inside = chapter.floor() <= f64::from(arc.chapters);
        if let Some(first) = arc.first {
            // счёт сквозной; номер в заметке обычно уже общий
            let range = f64::from(first)..f64::from(first + arc.chapters);
            let chapter = if range.contains(&chapter) {
                chapter
            } else {
                inside.then_some(f64::from(first - 1) + chapter)?
            };
            return Some(Spot { chapter, own: None });
        }
        let before: i32 = self.0[..at].iter().map(Arc::size).sum();
        inside.then(|| Spot {
            chapter: f64::from(before + i32::from(arc.prologue)) + chapter,
            own: Some((season, chapter)),
        })
    }

    /// Глава, следующая за `(season, chapter)`: после последней начинается новый сезон. `None` — это была последняя.
    pub fn after(&self, (season, chapter): (u32, f64)) -> Option<(u32, f64)> {
        let at = self.at(season)?;
        if chapter.floor() < f64::from(self.0[at].chapters) {
            return Some((season, chapter.floor() + 1.0));
        }
        let next = self.0.get(at + 1)?;
        let start = if next.prologue { 0.0 } else { 1.0 };
        Some((next.season as u32, start))
    }

    /// Сколько глав вышло во всех сезонах.
    pub fn total(&self) -> i32 {
        self.0.iter().map(Arc::size).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOWER: &str = "652 Chapters (Ongoing)  \n20 Volumes (Ongoing)\n\nS1: 78 Chapters + Prologue  \nS2: 337 Chapters + Prologue  \nS3: 235 Chapters  \n";

    #[test]
    fn a_chapter_of_a_season_gets_its_common_number() {
        let arcs = Arcs::read(TOWER);
        assert_eq!(arcs.total(), 652, "столько же, сколько у источника");
        let spot = |season, chapter| arcs.spot(season, chapter).map(|s| (s.chapter, s.own));
        assert_eq!(spot(1, 0.0), Some((1.0, Some((1, 0.0)))));
        assert_eq!(spot(1, 78.0), Some((79.0, Some((1, 78.0)))));
        assert_eq!(spot(2, 110.0), Some((190.0, Some((2, 110.0)))));
        assert_eq!(spot(3, 235.0), Some((652.0, Some((3, 235.0)))));
        assert_eq!((spot(1, 90.0), spot(4, 1.0)), (None, None));
    }

    #[test]
    fn a_finished_season_is_followed_by_the_next_one() {
        let arcs = Arcs::read(TOWER);
        assert_eq!(arcs.after((1, 78.0)), Some((2, 0.0)));
        assert_eq!(arcs.after((2, 110.0)), Some((2, 111.0)));
        assert_eq!(arcs.after((2, 337.0)), Some((3, 1.0)));
        assert_eq!(arcs.after((3, 235.0)), None);
    }

    /// «The God of High School»: сезон назван, но номер главы общий.
    #[test]
    fn a_common_number_is_left_alone() {
        let arcs = Arcs::read(
            "570 Chapters (Complete)\n\nS1: 41 Chapters (1-41)  \nS2: 71 Chapters (42-112)  \nS2.5: 6 Chapters (113-118)  \n**S3:** 54 Chapters (119\\~172)",
        );
        let plain = |chapter| Some(Spot { chapter, own: None });
        assert_eq!(arcs.spot(2, 112.0), plain(112.0));
        assert_eq!(arcs.spot(3, 5.0), plain(123.0), "номер внутри сезона");
        assert_eq!(arcs.spot(2, 80.0), plain(80.0));
        assert_eq!(arcs.spot(2, 300.0), None);
        assert_eq!(Arcs::read("12 Volumes (Complete)").spot(1, 1.0), None);
    }
}
