//! Release title parsing: extracts episode number, resolution, subtitle
//! language, and container format from fansub release names.
//!
//! Pure string rules with no external regex dependency so tests run in
//! microseconds.

/// Structured metadata extracted from a fansub release title.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedRelease {
    /// Human-readable episode label, e.g. `"第 07 话"`, `"01-12 合集"`, `"OVA"`.
    pub episode: Option<String>,
    /// Video resolution, e.g. `"2160p"`, `"1080p"`, `"720p"`.
    pub resolution: Option<&'static str>,
    /// Subtitle language tag, e.g. `"简日"`, `"繁日"`, `"简体"`, `"繁体"`, `"简繁"`.
    pub language: Option<&'static str>,
    /// Container format, e.g. `"MP4"`, `"MKV"`.
    pub format: Option<&'static str>,
}

impl ParsedRelease {
    /// Compact tags (resolution, language, format) in display order.
    pub fn tags(&self) -> Vec<&'static str> {
        [self.resolution, self.language, self.format]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// Extracts episode number, resolution, subtitle language, and format from a
/// fansub release title.
pub fn parse_release(title: &str) -> ParsedRelease {
    let lower = title.to_ascii_lowercase();
    ParsedRelease {
        episode: extract_episode(title),
        resolution: extract_resolution(&lower),
        language: extract_language(title, &lower),
        format: extract_format(&lower),
    }
}

fn extract_resolution(lower: &str) -> Option<&'static str> {
    if lower.contains("2160p") || lower.contains("3840x2160") || has_word(lower, "4k") {
        Some("2160p")
    } else if lower.contains("1080p") || lower.contains("1920x1080") {
        Some("1080p")
    } else if lower.contains("720p") || lower.contains("1280x720") {
        Some("720p")
    } else {
        None
    }
}

fn extract_language(raw: &str, lower: &str) -> Option<&'static str> {
    if raw.contains("简日")
        || raw.contains("简中内嵌")
        || lower.contains("chs&jpn")
        || lower.contains("chs_jp")
        || lower.contains("chs+jp")
        || lower.contains("sc&jp")
    {
        Some("简日")
    } else if raw.contains("繁日")
        || lower.contains("cht&jpn")
        || lower.contains("cht_jp")
        || lower.contains("cht+jp")
        || lower.contains("tc&jp")
    {
        Some("繁日")
    } else if raw.contains("简繁")
        || raw.contains("繁简")
        || lower.contains("chs&cht")
        || lower.contains("chs_cht")
        || lower.contains("sc&tc")
    {
        Some("简繁")
    } else if raw.contains("简体")
        || raw.contains("简中")
        || has_word(lower, "chs")
        || has_word(lower, "gb")
        || has_word(lower, "sc")
    {
        Some("简体")
    } else if raw.contains("繁体")
        || raw.contains("繁中")
        || has_word(lower, "cht")
        || has_word(lower, "big5")
        || has_word(lower, "tc")
    {
        Some("繁体")
    } else {
        None
    }
}

fn extract_format(lower: &str) -> Option<&'static str> {
    if has_word(lower, "mkv") {
        Some("MKV")
    } else if has_word(lower, "mp4") {
        Some("MP4")
    } else {
        None
    }
}

fn extract_episode(title: &str) -> Option<String> {
    // 1. Explicit Chinese "第XX话" / "第XX集"
    if let Some(ep) = find_cjk_episode(title) {
        return Some(ep);
    }

    // 2. Bracketed tokens: [07], [07v2], [01-12], [01-12 Fin], [EP07], [SP01], [OVA]
    for token in bracket_tokens(title) {
        if let Some(ep) = parse_bracket_episode(token) {
            return Some(ep);
        }
    }

    // 3. Dash-separated episode: " - 28 ", " - 07v2 ", " - 01-12 "
    if let Some(ep) = find_dash_episode(title) {
        return Some(ep);
    }

    // 4. Standalone EP07 / E07 token
    for word in split_words(title) {
        if let Some(ep) = parse_ep_prefix(word) {
            return Some(ep);
        }
    }

    None
}

fn find_cjk_episode(title: &str) -> Option<String> {
    let mut rest = title;
    while let Some(idx) = rest.find('第') {
        let after = &rest[idx + '第'.len_utf8()..];
        let trimmed = after.trim_start();
        let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() && digits.len() <= 3 {
            let tail = trimmed[digits.len()..].trim_start();
            if tail.starts_with('话') || tail.starts_with('話') || tail.starts_with('集') {
                return Some(format_ep_number(&digits));
            }
        }
        rest = after;
    }
    None
}

fn bracket_tokens(title: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    for (idx, ch) in title.char_indices() {
        match ch {
            '[' | '【' => start = Some(idx + ch.len_utf8()),
            ']' | '】' => {
                if let Some(s) = start.take() {
                    let inner = title[s..idx].trim();
                    if !inner.is_empty() {
                        out.push(inner);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn parse_bracket_episode(token: &str) -> Option<String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Strip trailing "END" / "Fin" / "完" / "v2"
    let first = trimmed.split_whitespace().next().unwrap_or(trimmed);
    let upper = first.to_ascii_uppercase();
    if upper == "OVA" || upper == "OAD" {
        return Some(upper);
    }
    if let Some(ep) = parse_ep_prefix(first) {
        return Some(ep);
    }
    if let Some(range) = parse_episode_range(first) {
        return Some(range);
    }
    if let Some(num) = parse_plain_episode_number(first) {
        return Some(num);
    }
    None
}

fn find_dash_episode(title: &str) -> Option<String> {
    let mut rest = title;
    while let Some(idx) = rest.find(" - ") {
        let after = rest[idx + 3..].trim_start();
        let token = after
            .split(|c: char| c.is_whitespace() || matches!(c, '[' | ']' | '(' | ')' | '【' | '】'))
            .next()
            .unwrap_or("");
        if let Some(range) = parse_episode_range(token) {
            return Some(range);
        }
        if let Some(ep) = parse_ep_prefix(token) {
            return Some(ep);
        }
        if let Some(num) = parse_plain_episode_number(token) {
            return Some(num);
        }
        rest = after;
    }
    None
}

fn parse_ep_prefix(token: &str) -> Option<String> {
    let upper = token.to_ascii_uppercase();
    let rest = upper
        .strip_prefix("EP")
        .or_else(|| upper.strip_prefix("SP"))
        .or_else(|| upper.strip_prefix('E'))?;
    let is_sp = upper.starts_with("SP");
    let digits = strip_version_suffix(rest);
    if !digits.is_empty() && digits.len() <= 3 && digits.chars().all(|c| c.is_ascii_digit()) {
        if is_sp {
            Some(format!("SP{digits}"))
        } else {
            Some(format_ep_number(digits))
        }
    } else {
        None
    }
}

fn parse_episode_range(token: &str) -> Option<String> {
    let (left, right) = token.split_once('-').or_else(|| token.split_once('~'))?;
    let left = left.trim();
    let right = strip_version_suffix(right.trim());
    if left.is_empty()
        || right.is_empty()
        || left.len() > 3
        || right.len() > 3
        || !left.chars().all(|c| c.is_ascii_digit())
        || !right.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let a: u32 = left.parse().ok()?;
    let b: u32 = right.parse().ok()?;
    if b > a && b <= 999 {
        Some(format!("{left}-{right} 合集"))
    } else {
        None
    }
}

fn parse_plain_episode_number(token: &str) -> Option<String> {
    let before_paren = token.split(['(', '（', '_']).next().unwrap_or(token);
    let core = strip_version_suffix(before_paren);
    if core.is_empty() || core.len() > 3 || !core.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let value: u32 = core.parse().ok()?;
    // Ignore 4-digit years and common technical numbers when bare.
    if value == 0 || value > 999 {
        return None;
    }
    Some(format_ep_number(core))
}

fn strip_version_suffix(token: &str) -> &str {
    if let Some(pos) = token.find(['v', 'V']) {
        let suffix = &token[pos + 1..];
        if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()) {
            return &token[..pos];
        }
    }
    token
}

fn format_ep_number(digits: &str) -> String {
    if digits.len() == 1 {
        format!("第 0{digits} 话")
    } else {
        format!("第 {digits} 话")
    }
}

fn split_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
}

fn has_word(lower: &str, needle: &str) -> bool {
    split_words(lower).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_episode_formats_and_tags() {
        let cases = [
            (
                "[北宇治字幕组] 药屋少女的呢喃 - 58 [WebRip][1080p][简日][MP4]",
                Some("第 58 话"),
                Some("1080p"),
                Some("简日"),
                Some("MP4"),
            ),
            (
                "[ANi] 葬送的芙莉莲 [07v2][2160p][Baha][繁中][MKV]",
                Some("第 07 话"),
                Some("2160p"),
                Some("繁体"),
                Some("MKV"),
            ),
            (
                "【喵萌奶茶屋】第12话 [4K][CHS][MP4]",
                Some("第 12 话"),
                Some("2160p"),
                Some("简体"),
                Some("MP4"),
            ),
            (
                "[桜都字幕组] 某番 [01-12 Fin][1080p][CHS&CHT]",
                Some("01-12 合集"),
                Some("1080p"),
                Some("简繁"),
                None,
            ),
            (
                "[LoliHouse] 某番 [SP01][720p][CHS_JP]",
                Some("SP01"),
                Some("720p"),
                Some("简日"),
                None,
            ),
            (
                "[SweetSub] 某番 [OVA][1920x1080][CHT]",
                Some("OVA"),
                Some("1080p"),
                Some("繁体"),
                None,
            ),
            (
                "Some Show EP03 1080p",
                Some("第 03 话"),
                Some("1080p"),
                None,
                None,
            ),
        ];
        for (title, ep, res, lang, fmt) in cases {
            let parsed = parse_release(title);
            assert_eq!(parsed.episode.as_deref(), ep, "title: {title}");
            assert_eq!(parsed.resolution, res, "title: {title}");
            assert_eq!(parsed.language, lang, "title: {title}");
            assert_eq!(parsed.format, fmt, "title: {title}");
        }
    }

    #[test]
    fn ignores_years_as_episode_numbers_and_builds_tags() {
        let parsed = parse_release("[Group] Title [2026][1080p][简日][MKV]");
        assert_eq!(parsed.episode, None);
        assert_eq!(parsed.tags(), vec!["1080p", "简日", "MKV"]);
    }
}
