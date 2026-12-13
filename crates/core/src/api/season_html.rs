//! Parser for Mikan's seasonal cover-flow HTML fragment
//! (`/Home/BangumiCoverFlowByDayOfWeek?year=...&seasonStr=...`), used only
//! when backfilling missed seasons between the bundled seed and the current
//! season.

use crate::{
    catalog::CatalogEntry,
    model::{BangumiKind, Weekday},
    season::Season,
};

use super::relative_cover_path;

/// Extracts bangumi entries from Mikan's `BangumiCoverFlowByDayOfWeek` HTML.
pub fn parse_season_cover_flow(html: &str, season: Season) -> Vec<CatalogEntry> {
    let mut entries = Vec::new();
    let season_pair = (season.year(), season.number());

    let marker = "data-dayofweek=\"";
    let mut cursor = 0;
    while let Some(rel) = html[cursor..].find(marker) {
        let dow_start = cursor + rel + marker.len();
        let Some(dow_end_rel) = html[dow_start..].find('"') else {
            break;
        };
        let dow_str = &html[dow_start..dow_start + dow_end_rel];
        let block_start = dow_start + dow_end_rel + 1;
        let next_block = html[block_start..]
            .find(marker)
            .map_or(html.len(), |n| block_start + n);
        let block = &html[block_start..next_block];

        let (weekday, kind) = match dow_str.trim().parse::<u8>() {
            Ok(0) => (Some(Weekday::Sun.number()), BangumiKind::Tv),
            Ok(day @ 1..=6) => (Some(day), BangumiKind::Tv),
            Ok(7) => (None, BangumiKind::Movie),
            Ok(8) => (None, BangumiKind::Ova),
            _ => (None, BangumiKind::Tv),
        };

        parse_block(block, weekday, kind, season_pair, &mut entries);
        cursor = next_block;
    }

    entries
}

fn parse_block(
    block: &str,
    weekday: Option<u8>,
    kind: BangumiKind,
    season_pair: (i32, u8),
    out: &mut Vec<CatalogEntry>,
) {
    let mut pos = 0;
    while let Some(li_rel) = block[pos..].find("<li>") {
        let li_start = pos + li_rel + 4;
        let Some(li_end_rel) = block[li_start..].find("</li>") else {
            break;
        };
        let li = &block[li_start..li_start + li_end_rel];
        pos = li_start + li_end_rel + 5;

        let Some(id) = extract_attr(li, "data-bangumiid=\"")
            .and_then(|raw| raw.trim().parse::<u32>().ok())
            .filter(|id| *id > 0)
        else {
            continue;
        };
        let cover = extract_attr(li, "data-src=\"").and_then(|raw| {
            let decoded = decode_html_entities(raw);
            relative_cover_path(&decoded)
        });
        let Some(title) = extract_bangumi_title(li)
            .map(|t| decode_html_entities(t).trim().to_owned())
            .filter(|t| !t.is_empty())
        else {
            continue;
        };

        out.push(CatalogEntry {
            id,
            title,
            original_title: None,
            cover,
            kind,
            weekday,
            seasons: vec![season_pair],
            bgm_id: None,
        });
    }
}

fn extract_attr<'a>(fragment: &'a str, needle: &str) -> Option<&'a str> {
    let start = fragment.find(needle)? + needle.len();
    let end = fragment[start..].find('"')?;
    Some(&fragment[start..start + end])
}

fn extract_bangumi_title(li: &str) -> Option<&str> {
    let href_start = li.find("href=\"/Home/Bangumi/")?;
    let after_href = &li[href_start..];
    let tag_end = after_href.find('>')?;
    let open_tag = &after_href[..tag_end];
    if let Some(title) = extract_attr(open_tag, "title=\"") {
        return Some(title);
    }
    let inner_start = tag_end + 1;
    let inner_end = after_href[inner_start..].find("</a>")?;
    Some(&after_href[inner_start..inner_start + inner_end])
}

fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        let Some(semi) = after_amp.find(';') else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        let entity = &after_amp[..semi];
        if let Some(decoded) = decode_entity(entity) {
            out.push(decoded);
            rest = &after_amp[semi + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(dec) = entity.strip_prefix('#') {
                dec.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::SeasonName;

    #[test]
    fn parses_cover_flow_blocks_and_html_entities() {
        let html = r#"
<div class="sk-bangumi" data-dayofweek="5">
  <div id="data-row-5" class="row">&#x661F;&#x671F;&#x4E94;</div>
  <div class="an-box"><ul class="list-inline">
    <li>
      <span data-src="/images/Bangumi/202510/frieren.jpg?width=400&amp;height=400" data-bangumiid="4000"></span>
      <div class="an-info"><a href="/Home/Bangumi/4000" class="an-text" title="&#x846C;&#x9001;&#x7684;&#x8299;&#x8389;&#x83B2; &amp; 伙伴">&#x846C;&#x9001;</a></div>
    </li>
  </ul></div>
</div>
<div class="sk-bangumi" data-dayofweek="0">
  <div class="an-box"><ul>
    <li>
      <span data-src="https://mikanani.me/images/Bangumi/202510/sun.jpg" data-bangumiid="4001"></span>
      <div class="an-info"><a href="/Home/Bangumi/4001" class="an-text">周日番剧</a></div>
    </li>
  </ul></div>
</div>
<div class="sk-bangumi" data-dayofweek="7">
  <div class="an-box"><ul>
    <li>
      <span data-src="/images/Bangumi/202510/movie.jpg" data-bangumiid="4002"></span>
      <div class="an-info"><a href="/Home/Bangumi/4002" title="剧场版动画">剧场版动画</a></div>
    </li>
  </ul></div>
</div>
<div class="sk-bangumi" data-dayofweek="8">
  <div class="an-box"><ul>
    <li>
      <span data-bangumiid="4003"></span>
      <div class="an-info"><a href="/Home/Bangumi/4003" title="OVA&#39;s">OVA&#39;s</a></div>
    </li>
  </ul></div>
</div>
"#;
        let season = Season::new(2025, SeasonName::Autumn);
        let parsed = parse_season_cover_flow(html, season);
        assert_eq!(parsed.len(), 4);

        assert_eq!(parsed[0].id, 4000);
        assert_eq!(parsed[0].title, "葬送的芙莉莲 & 伙伴");
        assert_eq!(
            parsed[0].cover.as_deref(),
            Some("/images/Bangumi/202510/frieren.jpg")
        );
        assert_eq!(parsed[0].kind, BangumiKind::Tv);
        assert_eq!(parsed[0].weekday, Some(5));
        assert_eq!(parsed[0].seasons, vec![(2025, 4)]);
        assert_eq!(parsed[0].bgm_id, None);

        assert_eq!(parsed[1].id, 4001);
        assert_eq!(parsed[1].title, "周日番剧");
        assert_eq!(
            parsed[1].cover.as_deref(),
            Some("/images/Bangumi/202510/sun.jpg")
        );
        assert_eq!(parsed[1].weekday, Some(7));

        assert_eq!(parsed[2].id, 4002);
        assert_eq!(parsed[2].kind, BangumiKind::Movie);
        assert_eq!(parsed[2].weekday, None);

        assert_eq!(parsed[3].id, 4003);
        assert_eq!(parsed[3].title, "OVA's");
        assert_eq!(parsed[3].kind, BangumiKind::Ova);
        assert_eq!(parsed[3].cover, None);
    }
}
