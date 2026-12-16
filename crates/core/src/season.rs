//! Anime seasons: works are grouped into four seasons per year, using
//! English names in API queries and Chinese names in listings.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The four seasons a year's anime works are grouped into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeasonName {
    /// January to March.
    Winter,
    /// April to June.
    Spring,
    /// July to September.
    Summer,
    /// October to December.
    Autumn,
}

impl SeasonName {
    /// The season a month belongs to, or `None` for a month outside 1–12.
    pub const fn of_month(month: u8) -> Option<Self> {
        match month {
            1..=3 => Some(Self::Winter),
            4..=6 => Some(Self::Spring),
            7..=9 => Some(Self::Summer),
            10..=12 => Some(Self::Autumn),
            _ => None,
        }
    }

    /// The 1-based season index within a year (`1` = Winter .. `4` = Autumn).
    pub const fn number(self) -> u8 {
        match self {
            Self::Winter => 1,
            Self::Spring => 2,
            Self::Summer => 3,
            Self::Autumn => 4,
        }
    }

    /// Parses a 1-based season index (`1` = Winter .. `4` = Autumn).
    pub const fn from_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::Winter),
            2 => Some(Self::Spring),
            3 => Some(Self::Summer),
            4 => Some(Self::Autumn),
            _ => None,
        }
    }

    /// The season before this one.
    pub const fn previous(self) -> Self {
        match self {
            Self::Winter => Self::Autumn,
            Self::Spring => Self::Winter,
            Self::Summer => Self::Spring,
            Self::Autumn => Self::Summer,
        }
    }

    /// The season after this one.
    pub const fn next(self) -> Self {
        match self {
            Self::Winter => Self::Spring,
            Self::Spring => Self::Summer,
            Self::Summer => Self::Autumn,
            Self::Autumn => Self::Winter,
        }
    }

    /// The short Chinese label printed in listings (`秋`).
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Winter => "冬",
            Self::Spring => "春",
            Self::Summer => "夏",
            Self::Autumn => "秋",
        }
    }

    /// Parses a short Chinese season label, or `None` for another word.
    pub fn from_short_label(label: &str) -> Option<Self> {
        match label {
            "冬" => Some(Self::Winter),
            "春" => Some(Self::Spring),
            "夏" => Some(Self::Summer),
            "秋" => Some(Self::Autumn),
            _ => None,
        }
    }

    /// The English name its API takes (`season=Autumn`).
    pub const fn api_name(self) -> &'static str {
        match self {
            Self::Winter => "Winter",
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
        }
    }

    /// The Chinese name the interface shows.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Winter => "冬季",
            Self::Spring => "春季",
            Self::Summer => "夏季",
            Self::Autumn => "秋季",
        }
    }
}

impl fmt::Display for SeasonName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// A year and a season pair for seasonal catalog queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Season {
    year: i32,
    name: SeasonName,
}

impl Season {
    /// The season `name` of `year`.
    pub const fn new(year: i32, name: SeasonName) -> Self {
        Self { year, name }
    }

    /// The season of a calendar month, or `None` for a month outside 1–12.
    pub fn from_year_month(year: i32, month: u8) -> Option<Self> {
        SeasonName::of_month(month).map(|name| Self { year, name })
    }

    /// Builds a season from `(year, 1..=4)`.
    pub const fn from_year_number(year: i32, number: u8) -> Option<Self> {
        match SeasonName::from_number(number) {
            Some(name) => Some(Self { year, name }),
            None => None,
        }
    }

    /// The current season in the user's local timezone.
    pub fn current() -> Self {
        use chrono::Datelike;
        let now = chrono::Local::now();
        Self::from_year_month(now.year(), now.month() as u8)
            .unwrap_or_else(|| Self::new(now.year(), SeasonName::Winter))
    }

    /// The year.
    pub const fn year(self) -> i32 {
        self.year
    }

    /// The season within the year.
    pub const fn name(self) -> SeasonName {
        self.name
    }

    /// The 1-based season index (`1` = Winter .. `4` = Autumn).
    pub const fn number(self) -> u8 {
        self.name.number()
    }

    /// The season before this one, across a year boundary when needed.
    pub const fn previous(self) -> Self {
        match self.name {
            SeasonName::Winter => Self {
                year: self.year - 1,
                name: SeasonName::Autumn,
            },
            SeasonName::Spring => Self {
                year: self.year,
                name: SeasonName::Winter,
            },
            SeasonName::Summer => Self {
                year: self.year,
                name: SeasonName::Spring,
            },
            SeasonName::Autumn => Self {
                year: self.year,
                name: SeasonName::Summer,
            },
        }
    }

    /// The season after this one, across a year boundary when needed.
    pub const fn next(self) -> Self {
        match self.name {
            SeasonName::Winter => Self {
                year: self.year,
                name: SeasonName::Spring,
            },
            SeasonName::Spring => Self {
                year: self.year,
                name: SeasonName::Summer,
            },
            SeasonName::Summer => Self {
                year: self.year,
                name: SeasonName::Autumn,
            },
            SeasonName::Autumn => Self {
                year: self.year + 1,
                name: SeasonName::Winter,
            },
        }
    }

    /// How the interface prints it (`2026 秋`).
    pub fn label(self) -> String {
        format!("{} {}", self.year, self.name.short_label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_months_and_short_labels() {
        assert_eq!(SeasonName::of_month(1), Some(SeasonName::Winter));
        assert_eq!(SeasonName::of_month(5), Some(SeasonName::Spring));
        assert_eq!(SeasonName::of_month(8), Some(SeasonName::Summer));
        assert_eq!(SeasonName::of_month(11), Some(SeasonName::Autumn));
        assert_eq!(SeasonName::of_month(13), None);

        assert_eq!(SeasonName::from_short_label("秋"), Some(SeasonName::Autumn));
        assert_eq!(SeasonName::from_short_label("未知"), None);
    }

    #[test]
    fn steps_across_year_boundary_and_formats_label() {
        let winter = Season::from_year_month(2026, 2).expect("valid month");
        assert_eq!(winter.label(), "2026 冬");
        let prev = winter.previous();
        assert_eq!(prev, Season::new(2025, SeasonName::Autumn));
        assert_eq!(prev.label(), "2025 秋");
        assert_eq!(prev.next(), winter);
        assert_eq!(SeasonName::Autumn.next(), SeasonName::Winter);
    }

    #[test]
    fn orders_seasons_and_roundtrips_numbers() {
        let mut list = [
            Season::new(2026, SeasonName::Autumn),
            Season::new(2025, SeasonName::Autumn),
            Season::new(2026, SeasonName::Winter),
            Season::new(2026, SeasonName::Spring),
        ];
        list.sort();
        assert_eq!(
            list,
            [
                Season::new(2025, SeasonName::Autumn),
                Season::new(2026, SeasonName::Winter),
                Season::new(2026, SeasonName::Spring),
                Season::new(2026, SeasonName::Autumn),
            ]
        );
        for n in 1..=4 {
            let s = Season::from_year_number(2026, n).expect("valid number");
            assert_eq!(s.number(), n);
        }
        assert_eq!(Season::from_year_number(2026, 0), None);
        assert_eq!(Season::from_year_number(2026, 5), None);
        let cur = Season::current();
        assert!(cur.year() >= 2024);
    }
}
