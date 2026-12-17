/* Turning YouTube Music JSON (and yt-dlp output) into tracks and collections. */

use super::*;

pub(super) fn page_from(v: &Value) -> Page {
    Page {
        tracks: parse_search_response(v),
        next: find_continuation(v),
    }
}

pub(super) fn find_continuation(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            let token = map
                .get("nextContinuationData")
                .or_else(|| map.get("nextRadioContinuationData"))
                .and_then(|c| c.get("continuation"))
                .or_else(|| map.get("continuationCommand").and_then(|c| c.get("token")))
                .and_then(Value::as_str);
            match token {
                Some(t) => Some(t.to_string()),
                None => map.values().find_map(find_continuation),
            }
        }
        Value::Array(arr) => arr.iter().find_map(find_continuation),
        _ => None,
    }
}

pub(super) fn collect_items<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            if let Some(item) = map.get("musicResponsiveListItemRenderer") {
                out.push(item);
            } else {
                for child in map.values() {
                    collect_items(child, out);
                }
            }
        }
        Value::Array(arr) => arr.iter().for_each(|c| collect_items(c, out)),
        _ => {}
    }
}

pub(super) fn find_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    match v {
        Value::Object(map) => {
            if let Some(Value::String(s)) = map.get(key) {
                return Some(s);
            }
            map.values().find_map(|c| find_str(c, key))
        }
        Value::Array(arr) => arr.iter().find_map(|c| find_str(c, key)),
        _ => None,
    }
}

pub(super) fn column_runs(item: &Value, col: usize) -> Option<&Vec<Value>> {
    item.get("flexColumns")
        .and_then(|c| c.get(col))
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
        .and_then(Value::as_array)
}

pub(super) fn column_segments(item: &Value, col: usize) -> Vec<String> {
    run_segments(column_runs(item, col))
}

/* Artists are the runs that link to an artist/channel page ("UC..." browse
 * ids); the "&" and "," between them are plain runs. Using the source's own
 * boundaries means names that contain a separator stay in one piece. Names
 * must also appear in `credit`, so a stray linked run can't leak in. Empty
 * when the response carries no links (the caller falls back to guessing). */
pub(super) fn artist_names_from_runs(runs: Option<&Vec<Value>>, credit: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for run in runs.into_iter().flatten() {
        let id = run
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str);
        let text = run.get("text").and_then(Value::as_str);
        let (Some(id), Some(text)) = (id, text) else {
            continue;
        };
        let text = text.trim();
        if id.starts_with("UC")
            && !text.is_empty()
            && credit.contains(text)
            && !names.iter().any(|n| n == text)
        {
            names.push(text.to_string());
        }
    }
    names
}

pub(super) fn run_segments(runs: Option<&Vec<Value>>) -> Vec<String> {
    let mut segments = Vec::new();
    let mut cur = String::new();
    for run in runs.into_iter().flatten() {
        let Some(text) = run.get("text").and_then(Value::as_str) else {
            continue;
        };
        if text.trim() == "•" {
            segments.push(std::mem::take(&mut cur));
        } else {
            cur.push_str(text);
        }
    }
    segments.push(cur);
    segments
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub(super) fn looks_like_duration(s: &str) -> bool {
    s.contains(':') && s.chars().all(|c| c.is_ascii_digit() || c == ':')
}

pub(super) fn fixed_duration(item: &Value) -> Option<u32> {
    let s = item
        .pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text/runs/0/text")?
        .as_str()?;
    parse_clock(s).map(|s| s as u32)
}

pub(super) fn parse_item(item: &Value) -> Option<Track> {
    let id = find_str(item, "videoId")?;
    if !is_valid_id(id) {
        return None;
    }
    let title = column_segments(item, 0).into_iter().next()?;

    let mut meta = column_segments(item, 1);
    if matches!(
        meta.first().map(String::as_str),
        Some("Song" | "Video" | "Episode")
    ) {
        meta.remove(0);
    }
    let duration = match meta.last() {
        Some(last) if looks_like_duration(last) => {
            let d = parse_clock(last).map(|s| s as u32);
            meta.pop();
            d
        }
        _ => None,
    };
    let duration = duration.or_else(|| fixed_duration(item));
    let artist = meta
        .first()
        .cloned()
        .unwrap_or_else(|| "Unknown artist".into());
    let artists = artist_names_from_runs(column_runs(item, 1), &artist);
    let album = meta
        .get(1)
        .filter(|a| !a.contains(" views") && !a.contains(" plays"))
        .cloned();

    Some(Track {
        id: id.to_string(),
        title,
        artist,
        artists,
        album,
        duration,
    })
}

pub(super) fn parse_browse(v: &Value, playlist: bool) -> Vec<Track> {
    let mut items = Vec::new();
    collect_items(v, &mut items);
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter_map(|item| {
            let mut t = parse_item(item)?;
            if playlist && t.album.is_none() {
                t.album = column_segments(item, 2).into_iter().next();
            }
            Some(t)
        })
        .filter(|t| seen.insert(t.id.clone()))
        .collect()
}

pub(super) fn parse_collections(v: &Value, kind: Kind) -> Vec<Collection> {
    let mut items = Vec::new();
    collect_items(v, &mut items);
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter_map(|item| {
            let id = item
                .pointer("/navigationEndpoint/browseEndpoint/browseId")?
                .as_str()?;
            let ok = match kind {
                Kind::Album => id.starts_with("MPRE"),
                Kind::Playlist => id.starts_with("VL"),
            };
            if !ok {
                return None;
            }
            let title = column_segments(item, 0).into_iter().next()?;
            let mut meta = column_segments(item, 1);
            if matches!(
                meta.first().map(String::as_str),
                Some("Album" | "EP" | "Single" | "Playlist")
            ) {
                meta.remove(0);
            }
            let artist = match kind {
                Kind::Album => meta.first().cloned().unwrap_or_default(),
                Kind::Playlist => String::new(),
            };
            Some(Collection {
                browse_id: id.to_string(),
                title,
                subtitle: meta.join(" · "),
                artist,
            })
        })
        .filter(|c| seen.insert(c.browse_id.clone()))
        .collect()
}

pub(super) fn parse_search_response(v: &Value) -> Vec<Track> {
    let mut items = Vec::new();
    collect_items(v, &mut items);
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter_map(parse_item)
        .filter(|t| seen.insert(t.id.clone()))
        .collect()
}

pub(super) fn collect_panel<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            if let Some(w) = map.get("playlistPanelVideoWrapperRenderer") {
                out.extend(w.pointer("/primaryRenderer/playlistPanelVideoRenderer"));
            } else if let Some(item) = map.get("playlistPanelVideoRenderer") {
                out.push(item);
            } else {
                map.values().for_each(|c| collect_panel(c, out));
            }
        }
        Value::Array(arr) => arr.iter().for_each(|c| collect_panel(c, out)),
        _ => {}
    }
}

pub(super) fn parse_panel_item(item: &Value) -> Option<Track> {
    let id = item.get("videoId")?.as_str()?;
    if !is_valid_id(id) {
        return None;
    }
    let title: String = item
        .pointer("/title/runs")?
        .as_array()?
        .iter()
        .filter_map(|r| r.get("text")?.as_str())
        .collect();
    let title = title.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let byline = item
        .pointer("/longBylineText/runs")
        .and_then(Value::as_array);
    let meta = run_segments(byline);
    let artist = meta
        .first()
        .cloned()
        .unwrap_or_else(|| "Unknown artist".into());
    let artists = artist_names_from_runs(byline, &artist);
    let album = meta
        .get(1)
        .filter(|a| {
            !a.contains(" views")
                && !a.contains(" plays")
                && !(a.len() == 4 && a.bytes().all(|b| b.is_ascii_digit()))
        })
        .cloned();
    let duration = item
        .pointer("/lengthText/runs/0/text")
        .or_else(|| item.pointer("/lengthText/simpleText"))
        .and_then(Value::as_str)
        .and_then(parse_clock)
        .map(|s| s as u32);
    Some(Track {
        id: id.to_string(),
        title,
        artist,
        artists,
        album,
        duration,
    })
}

pub(super) fn parse_radio_response(v: &Value) -> Vec<Track> {
    let mut items = Vec::new();
    collect_panel(v, &mut items);
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter_map(parse_panel_item)
        .filter(|t| seen.insert(t.id.clone()))
        .collect()
}

pub(super) fn parse_ytdlp_lines(text: &str) -> Vec<Track> {
    let mut seen = std::collections::HashSet::new();
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|v| {
            let id = v.get("id")?.as_str()?;
            if !is_valid_id(id) {
                return None;
            }
            let title = v.get("title")?.as_str()?.trim().to_string();
            let artist = ["artist", "channel", "uploader"]
                .iter()
                .find_map(|k| v.get(*k).and_then(Value::as_str))
                .unwrap_or("Unknown artist")
                .trim_end_matches(" - Topic")
                .to_string();
            /* newer yt-dlp lists each credited artist separately */
            let artists: Vec<String> = v
                .get("artists")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(|n| n.trim().to_string())
                        .filter(|n| !n.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let duration = v.get("duration").and_then(Value::as_f64).map(|d| d as u32);
            Some(Track {
                id: id.to_string(),
                title,
                artist,
                artists,
                album: None,
                duration,
            })
        })
        .filter(|t| seen.insert(t.id.clone()))
        .collect()
}
