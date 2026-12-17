use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};

use crate::data::model::{is_valid_id, parse_clock, Collection, Track};

mod parse;
#[cfg(test)]
mod tests;

use parse::*;

const ENDPOINT: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
const BROWSE_ENDPOINT: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";
const NEXT_ENDPOINT: &str = "https://music.youtube.com/youtubei/v1/next?prettyPrint=false";
const ALBUMS_FILTER: &str = "EgWKAQIYAWoMEA4QChADEAQQCRAF";
const PLAYLISTS_FILTER: &str = "Eg-KAQwIABAAGAAgACgBMABqChAEEAMQCRAFEAo%3D";
const RADIO_TARGET: usize = 50;
const RADIO_PAGES: usize = 4;
const SONGS_FILTER: &str = "EgWKAQIIAWoMEA4QChADEAQQCRAF";
const ARTISTS_FILTER: &str = "EgWKAQIgAWoMEA4QChADEAQQCRAF";
const UA: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0";
const FALLBACK_COUNT: usize = 25;
const YTDLP_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Album,
    Playlist,
}

pub struct Page {
    pub tracks: Vec<Track>,
    pub next: Option<String>,
}

impl From<Vec<Track>> for Page {
    fn from(tracks: Vec<Track>) -> Self {
        Page { tracks, next: None }
    }
}

pub fn search(query: &str) -> Result<Vec<Track>, String> {
    search_page(query).map(|p| p.tracks)
}

pub fn search_page(query: &str) -> Result<Page, String> {
    match search_innertube(query) {
        Ok(page) if !page.tracks.is_empty() => Ok(page),
        Ok(_) => ytdlp_search(query)
            .map(Page::from)
            .map_err(|e| format!("{e:#}")),
        Err(primary) => ytdlp_search(query).map(Page::from).map_err(|fallback| {
            format!(
                "YouTube Music search failed ({primary:#}); yt-dlp fallback failed ({fallback:#})"
            )
        }),
    }
}

pub fn search_more(token: &str) -> Result<Page, String> {
    let url = format!("{ENDPOINT}&ctoken={token}&continuation={token}");
    post(&url, json!({}))
        .map(|v| page_from(&v))
        .map_err(|e| format!("{e:#}"))
}

pub fn search_collections(query: &str, kind: Kind) -> Result<Vec<Collection>, String> {
    let params = match kind {
        Kind::Album => ALBUMS_FILTER,
        Kind::Playlist => PLAYLISTS_FILTER,
    };
    post(ENDPOINT, json!({ "query": query, "params": params }))
        .map(|v| parse_collections(&v, kind))
        .map_err(|e| format!("{e:#}"))
}

/* browse_id: MPREb_... for an album, VL... for a playlist */
pub fn browse_tracks(browse_id: &str, album: &str, artist: &str) -> Result<Vec<Track>, String> {
    let playlist = browse_id.starts_with("VL");
    let v =
        post(BROWSE_ENDPOINT, json!({ "browseId": browse_id })).map_err(|e| format!("{e:#}"))?;
    let mut tracks = browse_pages(v, playlist, |token| {
        let url = format!("{BROWSE_ENDPOINT}&ctoken={token}&continuation={token}");
        post(&url, json!({})).map_err(|e| format!("{e:#}"))
    })?;
    if tracks.is_empty() {
        return Err("nothing playable found".into());
    }
    if !playlist {
        for t in &mut tracks {
            if !album.is_empty() && t.album.is_none() {
                t.album = Some(album.to_string());
            }
            if !artist.is_empty() && t.artist == "Unknown artist" {
                t.artist = artist.to_string();
            }
        }
    }
    Ok(tracks)
}

fn browse_pages(
    first: Value,
    playlist: bool,
    mut fetch: impl FnMut(&str) -> Result<Value, String>,
) -> Result<Vec<Track>, String> {
    let mut tracks = parse_browse(&first, playlist);
    let mut next = if playlist {
        find_continuation(&first)
    } else {
        None
    };
    let mut seen = std::collections::HashSet::new();
    let mut known: std::collections::HashSet<String> =
        tracks.iter().map(|track| track.id.clone()).collect();
    while let Some(token) = next.take() {
        if !seen.insert(token.clone()) {
            return Err("YouTube Music repeated a playlist page; could not load all songs".into());
        }
        let page = fetch(&token).map_err(|error| format!("Could not load all songs: {error}"))?;
        tracks.extend(
            parse_browse(&page, playlist)
                .into_iter()
                .filter(|track| known.insert(track.id.clone())),
        );
        next = find_continuation(&page);
    }
    Ok(tracks)
}

pub fn radio(seed: &str) -> Result<Vec<Track>, String> {
    fetch_radio(seed).map_err(|e| format!("{e:#}"))
}

fn fetch_radio(seed: &str) -> Result<Vec<Track>> {
    let body = json!({
        "videoId": seed,
        "playlistId": format!("RDAMVM{seed}"),
        "params": "wAEB",
        "isAudioOnly": true,
        "enablePersistentPlaylistPanel": true,
        "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
    });
    let mut url = NEXT_ENDPOINT.to_string();
    let mut tracks: Vec<Track> = Vec::new();
    for _ in 0..RADIO_PAGES {
        let v = post(&url, body.clone())?;
        let before = tracks.len();
        for t in parse_radio_response(&v) {
            if !tracks.iter().any(|x| x.id == t.id) {
                tracks.push(t);
            }
        }
        match find_continuation(&v) {
            Some(tok) if tracks.len() < RADIO_TARGET && tracks.len() > before => {
                url = format!("{NEXT_ENDPOINT}&ctoken={tok}&continuation={tok}");
            }
            _ => break,
        }
    }
    if tracks.is_empty() {
        bail!("no similar songs found");
    }
    Ok(tracks)
}

pub fn import(url: &str) -> Result<Vec<Track>, String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("import expects a full http(s) URL".into());
    }
    ytdlp_entries(url).map_err(|e| format!("{e:#}"))
}

fn client_version() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1_750_000_000);
    let days = (secs / 86_400) as i64 - 1;
    let (y, m, d) = civil_from_days(days);
    format!("1.{y:04}{m:02}{d:02}.01.00")
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn search_innertube(query: &str) -> Result<Page> {
    let v = post(ENDPOINT, json!({ "query": query, "params": SONGS_FILTER }))?;
    Ok(page_from(&v))
}

/* one shared agent so paging and radio reuse the same connection */
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(12)))
                .user_agent(UA)
                .build(),
        )
    })
}

fn post(url: &str, mut body: Value) -> Result<Value> {
    body["context"] = json!({ "client": {
        "clientName": "WEB_REMIX",
        "clientVersion": client_version(),
        "hl": "en",
        "gl": "US",
    }});
    let resp = agent()
        .post(url)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .header("Cookie", "SOCS=CAI")
        .send_json(body)
        .map_err(|e| anyhow!("request failed: {e}"))?;
    resp.into_body()
        .read_json::<Value>()
        .context("invalid JSON from YouTube Music")
}

pub fn artist_top_songs(name: &str) -> Result<Vec<Track>, String> {
    let fetch = || -> Result<Vec<Track>> {
        let found = post(ENDPOINT, json!({ "query": name, "params": ARTISTS_FILTER }))?;
        let Some(id) = pick_artist_id(&found, name) else {
            return Ok(Vec::new());
        };
        let page = post(BROWSE_ENDPOINT, json!({ "browseId": id }))?;
        Ok(parse_search_response(&page))
    };
    fetch().map_err(|e| format!("{e:#}"))
}

fn pick_artist_id(v: &Value, name: &str) -> Option<String> {
    let mut items = Vec::new();
    collect_items(v, &mut items);
    let artists: Vec<(String, &str)> = items
        .into_iter()
        .filter_map(|item| {
            let id = item
                .pointer("/navigationEndpoint/browseEndpoint/browseId")?
                .as_str()?;
            let title = column_segments(item, 0).into_iter().next()?;
            id.starts_with("UC").then_some((title, id))
        })
        .collect();
    let wanted = name.to_lowercase();
    artists
        .iter()
        .find(|(title, _)| title.to_lowercase() == wanted)
        .or(artists.first())
        .map(|(_, id)| id.to_string())
}

fn ytdlp_search(query: &str) -> Result<Vec<Track>> {
    ytdlp_entries(&format!("ytsearch{FALLBACK_COUNT}:{query}"))
}

fn ytdlp_entries(target: &str) -> Result<Vec<Track>> {
    let mut cmd = Command::new("yt-dlp");
    cmd.args([
        "--flat-playlist",
        "--dump-json",
        "--no-warnings",
        "--ignore-errors",
        "--socket-timeout",
        "15",
    ])
    .arg(target)
    .stdin(Stdio::null());
    let out = crate::media::player::run_ytdlp(crate::sys::no_window(&mut cmd), YTDLP_TIMEOUT)
        .map_err(anyhow::Error::msg)?;

    let tracks = parse_ytdlp_lines(&String::from_utf8_lossy(&out.stdout));
    if tracks.is_empty() && !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let last = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("unknown error");
        bail!("yt-dlp failed: {}", last.trim());
    }
    Ok(tracks)
}
