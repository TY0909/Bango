//! Release title parsing: extracts episode number, resolution, subtitle
//! language, and container format from fansub release names.
//!
//! Pure string rules with no external regex dependency so tests run in
//! microseconds.

use std::cmp::Ordering;

use crate::download::natural_name_cmp;

/// Returns `(display_title, has_parsed_episode)` for a local episode file or folder name.
pub fn display_episode_title(name: &str) -> (String, bool) {
    match parse_release(name).episode {
        Some(ep) => (ep, true),
        None => (name.to_owned(), false),
    }
}

/// Orders downloaded episode names in ascending episode order (lowest episode
/// first), putting numbered episodes before unnumbered extras.
pub fn compare_episode_names(a: &str, b: &str) -> Ordering {
    match (parse_release(a).episode, parse_release(b).episode) {
        (Some(ep_a), Some(ep_b)) => {
            natural_name_cmp(&ep_a, &ep_b).then_with(|| natural_name_cmp(a, b))
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => natural_name_cmp(a, b),
    }
}

/// Canonical subtitle language classification extracted from a release title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseLanguage {
    /// Simplified Chinese + Japanese dual subtitles (`简日`, `JPSC`, `CHS_JPN`).
    SimplifiedJapanese,
    /// Traditional Chinese + Japanese dual subtitles (`繁日`, `JPTC`, `CHT_JPN`).
    TraditionalJapanese,
    /// Dual Simplified & Traditional Chinese (`简繁`, `CHS_CHT`, `B-Global`).
    BothChinese,
    /// Simplified Chinese (`简体`, `简中`, `CHS`, `SC`).
    Simplified,
    /// Traditional Chinese (`繁体`, `繁中`, `CHT`, `BIG5`, `TC`, `Baha`).
    Traditional,
    /// Explicitly marked as lacking Chinese subtitles (`无中文字幕`, `生肉`).
    NoChinese,
}

impl ReleaseLanguage {
    /// Short display label used in badges and logs.
    pub const fn label(self) -> &'static str {
        match self {
            Self::SimplifiedJapanese => "简日",
            Self::TraditionalJapanese => "繁日",
            Self::BothChinese => "简繁",
            Self::Simplified => "简体",
            Self::Traditional => "繁体",
            Self::NoChinese => "无中字",
        }
    }
}

/// Structured metadata extracted from a fansub release title.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedRelease {
    /// Human-readable episode label, e.g. `"第 07 话"`, `"01-12 合集"`, `"OVA"`.
    pub episode: Option<String>,
    /// Whether this release is a multi-episode batch or complete season pack.
    pub is_batch: bool,
    /// Video resolution, e.g. `"4320p"`, `"2160p"`, `"1080p"`, `"720p"`.
    pub resolution: Option<&'static str>,
    /// Subtitle language tag for display (`None` when unknown or no Chinese subtitles).
    pub language: Option<&'static str>,
    /// Structured subtitle language classification, including explicit `NoChinese`.
    pub language_kind: Option<ReleaseLanguage>,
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
    let norm = normalize_hanzi(title);
    let episode = extract_episode(title);
    let is_batch = episode.as_deref().is_some_and(|ep| ep.ends_with("合集"))
        || norm.contains("合集")
        || norm.contains("全集");
    let language_kind = extract_language(title);
    let language =
        language_kind.and_then(|kind| (kind != ReleaseLanguage::NoChinese).then_some(kind.label()));
    ParsedRelease {
        episode,
        is_batch,
        resolution: extract_resolution(&lower),
        language,
        language_kind,
        format: extract_format(&lower),
    }
}

fn extract_resolution(lower: &str) -> Option<&'static str> {
    if lower.contains("4320p") || has_word(lower, "8k") {
        Some("4320p")
    } else if lower.contains("2160p") || lower.contains("3840x2160") || has_word(lower, "4k") {
        Some("2160p")
    } else if lower.contains("1080p") || lower.contains("1920x1080") {
        Some("1080p")
    } else if lower.contains("720p") || lower.contains("1280x720") {
        Some("720p")
    } else {
        None
    }
}

fn normalize_hanzi(raw: &str) -> String {
    raw.chars()
        .map(|ch| match ch {
            '簡' => '简',
            '體' => '体',
            '雙' => '双',
            '語' => '语',
            '內' => '内',
            '無' => '无',
            other => other,
        })
        .collect()
}

fn has_gb_language_token(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    for (idx, _) in lower.match_indices("gb") {
        let before_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let after_idx = idx + 2;
        let after_ok = after_idx == bytes.len() || !bytes[after_idx].is_ascii_alphanumeric();
        if !before_ok || !after_ok {
            continue;
        }
        // Ignore file size indicators like "2 GB" or "1.5 GB".
        let mut cursor = idx;
        while cursor > 0 && bytes[cursor - 1].is_ascii_whitespace() {
            cursor -= 1;
        }
        if cursor > 0 && bytes[cursor - 1].is_ascii_digit() {
            continue;
        }
        return true;
    }
    false
}

fn extract_language(raw: &str) -> Option<ReleaseLanguage> {
    let norm = normalize_hanzi(raw);
    if norm.contains("无中文字幕")
        || norm.contains("无中字")
        || norm.contains("无字幕")
        || norm.contains("生肉")
    {
        return Some(ReleaseLanguage::NoChinese);
    }

    let lower = norm.to_ascii_lowercase();
    let words: Vec<&str> = split_words(&lower).collect();
    let has = |needle: &str| words.contains(&needle);

    let has_sc = norm.contains("简日")
        || norm.contains("日简")
        || norm.contains("简体")
        || norm.contains("简中")
        || norm.contains("简内嵌")
        || norm.contains("简内封")
        || norm.contains("简外挂")
        || lower.contains("jpsc")
        || lower.contains("scjp")
        || lower.contains("chs_jp")
        || lower.contains("chs+jp")
        || lower.contains("chs&jp")
        || lower.contains("chs-jp")
        || lower.contains("sc_jp")
        || lower.contains("sc+jp")
        || lower.contains("sc&jp")
        || lower.contains("sc-jp")
        || has("chs")
        || has("sc")
        || has_gb_language_token(&lower);

    let has_tc = norm.contains("繁日")
        || norm.contains("日繁")
        || norm.contains("繁体")
        || norm.contains("繁中")
        || norm.contains("繁内嵌")
        || norm.contains("繁内封")
        || norm.contains("繁外挂")
        || lower.contains("jptc")
        || lower.contains("tcjp")
        || lower.contains("cht_jp")
        || lower.contains("cht+jp")
        || lower.contains("cht&jp")
        || lower.contains("cht-jp")
        || lower.contains("tc_jp")
        || lower.contains("tc+jp")
        || lower.contains("tc&jp")
        || lower.contains("tc-jp")
        || has("cht")
        || has("big5")
        || has("tc");

    let has_both_marker = norm.contains("简繁")
        || norm.contains("繁简")
        || norm.contains("简&繁")
        || norm.contains("繁&简")
        || norm.contains("简/繁")
        || norm.contains("繁/简")
        || norm.contains("简+繁")
        || norm.contains("繁+简")
        || norm.contains("简_繁")
        || norm.contains("繁_简")
        || norm.contains("多国字幕")
        || norm.contains("多语字幕");

    if has_both_marker || (has_sc && has_tc) {
        return Some(ReleaseLanguage::BothChinese);
    }

    let has_jp = norm.contains("简日")
        || norm.contains("繁日")
        || norm.contains("日简")
        || norm.contains("日繁")
        || norm.contains("双语")
        || lower.contains("jpsc")
        || lower.contains("jptc")
        || lower.contains("scjp")
        || lower.contains("tcjp")
        || has("jp")
        || has("jpn");

    if has_sc {
        return Some(if has_jp {
            ReleaseLanguage::SimplifiedJapanese
        } else {
            ReleaseLanguage::Simplified
        });
    }
    if has_tc {
        return Some(if has_jp {
            ReleaseLanguage::TraditionalJapanese
        } else {
            ReleaseLanguage::Traditional
        });
    }

    if has("baha") {
        return Some(ReleaseLanguage::Traditional);
    }
    if lower.contains("b-global") || has("bglobal") {
        return Some(ReleaseLanguage::BothChinese);
    }

    None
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

    // 4. Standalone EP07 / EP7.5 / SP01 / E07 token
    if let Some(ep) = find_standalone_ep_prefix(title) {
        return Some(ep);
    }

    None
}

fn find_cjk_episode(title: &str) -> Option<String> {
    let mut rest = title;
    while let Some(idx) = rest.find('第') {
        let after = &rest[idx + '第'.len_utf8()..];
        let trimmed = after.trim_start();
        let mut len = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
        if len > 0
            && trimmed.as_bytes().get(len) == Some(&b'.')
            && trimmed
                .as_bytes()
                .get(len + 1)
                .is_some_and(u8::is_ascii_digit)
        {
            len += 2;
        }
        let digits = &trimmed[..len];
        if is_valid_ep_number(digits) {
            let tail = trimmed[len..].trim_start();
            if tail.starts_with('话') || tail.starts_with('話') || tail.starts_with('集') {
                return Some(format_ep_number(digits));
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
    if upper == "MOVIE" || first == "剧场版" || first == "劇場版" {
        return Some("剧场版".to_owned());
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

fn find_standalone_ep_prefix(title: &str) -> Option<String> {
    let bytes = title.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let prev_boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if prev_boundary && bytes[i].is_ascii_alphabetic() {
            let mut end = i;
            while end < bytes.len() {
                let b = bytes[end];
                if b.is_ascii_alphanumeric() {
                    end += 1;
                } else if b == b'.'
                    && end > i
                    && bytes[end - 1].is_ascii_digit()
                    && bytes.get(end + 1).is_some_and(u8::is_ascii_digit)
                    && !bytes.get(end + 2).is_some_and(u8::is_ascii_digit)
                {
                    end += 2;
                } else {
                    break;
                }
            }
            if end > i
                && (end == bytes.len() || !bytes[end].is_ascii_alphanumeric())
                && let Some(ep) = parse_ep_prefix(&title[i..end])
            {
                return Some(ep);
            }
        }
        i += 1;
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
    if is_sp {
        if !digits.is_empty() && digits.len() <= 3 && digits.chars().all(|c| c.is_ascii_digit()) {
            Some(format!("SP{digits}"))
        } else {
            None
        }
    } else if is_valid_ep_number(digits) {
        Some(format_ep_number(digits))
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
    if !is_valid_ep_number(core) {
        return None;
    }
    Some(format_ep_number(core))
}

fn is_valid_ep_number(s: &str) -> bool {
    if let Some((int_part, frac_part)) = s.split_once('.') {
        !int_part.is_empty()
            && int_part.len() <= 3
            && int_part.chars().all(|c| c.is_ascii_digit())
            && int_part
                .parse::<u32>()
                .is_ok_and(|v| (1..=999).contains(&v))
            && frac_part.len() == 1
            && frac_part.chars().all(|c| c.is_ascii_digit())
    } else {
        !s.is_empty()
            && s.len() <= 3
            && s.chars().all(|c| c.is_ascii_digit())
            && s.parse::<u32>().is_ok_and(|v| (1..=999).contains(&v))
    }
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
    let int_part = digits.split('.').next().unwrap_or(digits);
    if int_part.len() == 1 {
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

    #[test]
    fn handles_real_world_fansub_language_quirks() {
        // [简繁日内封] must not be misclassified as 繁日
        let both_jp = parse_release("[北宇治字幕组] 某番 [07][WebRip][简繁日内封]");
        assert_eq!(both_jp.language_kind, Some(ReleaseLanguage::BothChinese));

        // Reversed [CHT_CHS] must resolve to BothChinese
        let rev = parse_release("[Lilith-Raws] 某番 - 07 [1080p][CHT_CHS][MKV]");
        assert_eq!(rev.language_kind, Some(ReleaseLanguage::BothChinese));

        // Traditional Hanzi forms
        let trad_chars = parse_release("[某某字幕組] 某番 [07][1080p][繁體][MP4]");
        assert_eq!(trad_chars.language_kind, Some(ReleaseLanguage::Traditional));
        let simp_jp_trad = parse_release("[某某字幕組] 某番 [07][1080p][簡日雙語][MP4]");
        assert_eq!(
            simp_jp_trad.language_kind,
            Some(ReleaseLanguage::SimplifiedJapanese)
        );

        // Compact JPSC / JPTC tags
        assert_eq!(
            parse_release("[霜庭云花Sub] 某番 [07][1080P][JPSC][MP4]").language_kind,
            Some(ReleaseLanguage::SimplifiedJapanese)
        );
        assert_eq!(
            parse_release("[霜庭云花Sub] 某番 [07][1080P][JPTC][MP4]").language_kind,
            Some(ReleaseLanguage::TraditionalJapanese)
        );

        // Platform source fallbacks and multi-sub
        assert_eq!(
            parse_release("[黒ネズミたち] 某番 - 09 (Baha 1920x1080 AVC AAC MP4)").language_kind,
            Some(ReleaseLanguage::Traditional)
        );
        assert_eq!(
            parse_release("[黒ネズミたち] 某番 - 09 (B-Global 1920x1080 HEVC AAC MKV)")
                .language_kind,
            Some(ReleaseLanguage::BothChinese)
        );
        assert_eq!(
            parse_release("[Zzz] Cyberpunk [2160p][日英双语-多国字幕]").language_kind,
            Some(ReleaseLanguage::BothChinese)
        );

        // Explicit no-Chinese marker and 8K resolution
        let no_zh = parse_release("[沸班亚马] 柯南 [8K_4320p][无中文字幕]");
        assert_eq!(no_zh.resolution, Some("4320p"));
        assert_eq!(no_zh.language_kind, Some(ReleaseLanguage::NoChinese));
        assert_eq!(no_zh.language, None);

        // File size "2 GB" must not trigger Simplified GB token
        let size_gb = parse_release("[Group] Movie 1080p 2 GB HEVC MKV");
        assert_eq!(size_gb.language_kind, None);
    }

    #[test]
    fn formats_display_titles_and_sorts_episodes_ascending() {
        assert_eq!(
            display_episode_title("[樱都] 葬送的芙莉莲 - 09 [1080p].mkv"),
            ("第 09 话".to_owned(), true)
        );
        assert_eq!(
            display_episode_title("Special Interview.mkv"),
            ("Special Interview.mkv".to_owned(), false)
        );

        let mut names = vec![
            "OVA 特典合集.mkv",
            "[组] 番剧 - 10 [1080p].mkv",
            "[组] 番剧 - 01 [1080p].mkv",
            "[组] 番剧 - 02 [1080p].mkv",
        ];
        names.sort_by(|a, b| compare_episode_names(a, b));
        assert_eq!(
            names,
            vec![
                "[组] 番剧 - 01 [1080p].mkv",
                "[组] 番剧 - 02 [1080p].mkv",
                "[组] 番剧 - 10 [1080p].mkv",
                "OVA 特典合集.mkv",
            ]
        );
    }

    #[test]
    fn parses_movies_half_episodes_and_batch_flags() {
        let movie = parse_release("[KitaujiSub] GROTESQQQUE [Movie][WebRip][CHS_JP]");
        assert_eq!(movie.episode.as_deref(), Some("剧场版"));
        assert!(!movie.is_batch);

        let movie_cjk = parse_release("[组] 某番 [劇場版][1080p]");
        assert_eq!(movie_cjk.episode.as_deref(), Some("剧场版"));
        assert!(!movie_cjk.is_batch);

        // Bare unbracketed "Movie" still yields None
        assert_eq!(
            parse_release("[Group] Movie 1080p 2 GB HEVC MKV").episode,
            None
        );

        for title in [
            "[ANi] 某番 - 07.5 [1080P]",
            "[ANi] 某番 [07.5][1080P]",
            "[某组] 某番 第7.5话 [1080P]",
            "Some Show EP7.5 1080p",
        ] {
            let parsed = parse_release(title);
            assert_eq!(
                parsed.episode.as_deref(),
                Some("第 07.5 话"),
                "title: {title}"
            );
            assert!(!parsed.is_batch, "title: {title}");
        }

        let half_15 = parse_release("[ANi] 超人力霸王狄奧 - 15.5 [1080P]");
        assert_eq!(half_15.episode.as_deref(), Some("第 15.5 话"));

        for batch_title in [
            "[桜都字幕组] 某番 [01-12 Fin][1080p][CHS&CHT]",
            "[桜都字幕组] 某番 01-39 合集 [1080p]",
            "[某某组] 某番 [全12话合集][1080p]",
        ] {
            assert!(
                parse_release(batch_title).is_batch,
                "expected batch: {batch_title}"
            );
        }
    }
}
