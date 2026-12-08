//! Anime seasons: works are grouped into four seasons per year, using
//! English names in API queries and Chinese names in listings.

use std::fmt;

/// The four seasons a year's anime works are grouped into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

    /// The season before this one.
    pub const fn previous(self) -> Self {
        match self {
            Self::Winter => Self::Autumn,
            Self::Spring => Self::Winter,
            Self::Summer => Self::Spring,
            Self::Autumn => Self::Summer,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

    /// The year.
    pub const fn year(self) -> i32 {
        self.year
    }

    /// The season within the year.
    pub const fn name(self) -> SeasonName {
        self.name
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
    }
}
