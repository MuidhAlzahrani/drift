/* yt-dlp: resolving stream URLs, downloading songs and the on-disk audio cache. */

use std::collections::{HashMap, HashSet};
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;

use crate::config::Audio;

const KEEP_FILES: usize = 40;
const YTDLP_RESOLVE_TIMEOUT: Duration = Duration::from_secs(60);
const YTDLP_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

/// Base yt-dlp command with the user's cookie setting applied.
fn ytdlp(audio: &Audio) -> Command {
    let mut cmd = Command::new("yt-dlp");
    if let Some(browser) = audio.cookies() {
        cmd.arg("--cookies-from-browser").arg(browser);
    }
    cmd
}

fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    })
}

pub fn output_with_timeout(cmd: &mut Command, timeout: Duration) -> io::Result<Output> {
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    Ok(Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

pub fn run_ytdlp(cmd: &mut Command, timeout: Duration) -> Result<Output, String> {
    output_with_timeout(cmd, timeout).map_err(|e| match e.kind() {
        io::ErrorKind::TimedOut => format!("yt-dlp timed out after {}s", timeout.as_secs()),
        _ => format!("could not run yt-dlp ({e}); is it installed and on PATH?"),
    })
}

fn download_component(text: &str) -> String {
    let mut name = String::new();
    for c in text.chars() {
        let c = if c.is_control() || "/\\:*?\"<>|%~$".contains(c) {
            '_'
        } else {
            c
        };
        if name.len() + c.len_utf8() > 80 {
            break;
        }
        name.push(c);
    }
    let name = name.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if name.is_empty() {
        "Unknown".into()
    } else {
        name.into()
    }
}

fn download_command(
    track: &crate::data::model::Track,
    audio: &Audio,
    dir: &std::path::Path,
) -> Result<Command, String> {
    if track.id.len() != 11
        || !track
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("invalid YouTube track ID".into());
    }
    let filename = format!(
        "{} - {} [{}].%(ext)s",
        download_component(&track.artist),
        download_component(&track.title),
        track.id,
    );
    let mut cmd = ytdlp(audio);
    cmd.args([
        "--ignore-config",
        "-f",
        "bestaudio",
        "--no-playlist",
        "--no-overwrites",
        "--no-progress",
        "--no-warnings",
    ])
    .arg("--paths")
    .arg(dir)
    .arg(format!("--output={filename}"))
    .arg("--")
    .arg(track.url())
    .stdin(Stdio::null())
    .stdout(Stdio::null());
    crate::sys::no_window(&mut cmd);
    Ok(cmd)
}

pub fn download_track(
    track: &crate::data::model::Track,
    audio: &Audio,
    dir: &std::path::Path,
) -> Result<(), String> {
    let mut cmd = download_command(track, audio, dir)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("can't create {}: {e}", dir.display()))?;
    let out = run_ytdlp(&mut cmd, YTDLP_DOWNLOAD_TIMEOUT)?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let reason = stderr
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("ERROR: "))
        .map(ytdl_reason)
        .filter(|reason| !reason.is_empty())
        .unwrap_or_else(|| stderr.trim().to_string());
    if reason.is_empty() {
        Err(format!("yt-dlp failed ({})", out.status))
    } else {
        Err(format!("yt-dlp failed ({}): {reason}", out.status))
    }
}

fn audio_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("drift")
        .join("audio")
}

pub fn cached_audio(id: &str) -> Option<PathBuf> {
    let path = std::fs::read_dir(audio_dir())
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_stem().and_then(|s| s.to_str()) == Some(id))?;
    // Bump mtime so `prune` treats a cache hit as recently used.
    if let Ok(file) = std::fs::File::options().append(true).open(&path) {
        let _ = file.set_modified(SystemTime::now());
    }
    Some(path)
}

pub fn fetch_audio(id: &str, audio: &Audio) -> Result<PathBuf, String> {
    if let Some(path) = cached_audio(id) {
        return Ok(path);
    }
    let dir = audio_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't create {}: {e}", dir.display()))?;
    let mut cmd = ytdlp(audio);
    cmd.args([
        "-f",
        "bestaudio/best",
        "--no-playlist",
        "--no-warnings",
        "--no-progress",
        "--no-mtime",
    ])
    .arg("-P")
    .arg(&dir)
    .args(["-o", "%(id)s.%(ext)s"])
    .arg(format!("https://music.youtube.com/watch?v={id}"))
    .stdin(Stdio::null());
    crate::sys::no_window(&mut cmd);
    let out = run_ytdlp(&mut cmd, YTDLP_DOWNLOAD_TIMEOUT)?;
    if let Some(path) = cached_audio(id).filter(|_| out.status.success()) {
        prune(&dir);
        return Ok(path);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(stderr
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix("ERROR: "))
        .map(ytdl_reason)
        .unwrap_or_else(|| "yt-dlp downloaded nothing".into()))
}

const VISION_CLIENT: &str = "visionos";
const VISION_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
const URL_TTL: Duration = Duration::from_secs(4 * 3600);
const CACHE_CAPACITY: usize = 64;

/// A network stream mpv can play, with the User-Agent its URL was issued to.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub url: String,
    pub user_agent: Option<&'static str>,
}

type UrlCache = Mutex<HashMap<String, (Stream, Instant)>>;

fn url_cache() -> &'static UrlCache {
    static CACHE: OnceLock<UrlCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_get(id: &str) -> Option<Stream> {
    let cache = url_cache().lock().ok()?;
    let (stream, expires) = cache.get(id)?;
    (Instant::now() < *expires).then(|| stream.clone())
}

pub(crate) fn cache_put(id: &str, stream: Stream, ttl: Duration) {
    if let Ok(mut cache) = url_cache().lock() {
        let now = Instant::now();
        if cache.len() >= CACHE_CAPACITY {
            cache.retain(|_, (_, expires)| now < *expires);
        }
        cache.insert(id.to_string(), (stream, now + ttl));
    }
}

/// Drops the cached stream URL of `id`. Returns whether there was one.
pub fn forget_stream(id: &str) -> bool {
    url_cache()
        .lock()
        .is_ok_and(|mut cache| cache.remove(id).is_some())
}

fn inflight() -> &'static Mutex<HashSet<String>> {
    static SET: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Claims `id` while a thread resolves it, so concurrent requests wait instead.
struct Inflight(String);

impl Inflight {
    fn begin(id: &str) -> Option<Inflight> {
        let mut set = inflight().lock().ok()?;
        set.insert(id.to_string()).then(|| Inflight(id.to_string()))
    }
}

impl Drop for Inflight {
    fn drop(&mut self) {
        if let Ok(mut set) = inflight().lock() {
            set.remove(&self.0);
        }
    }
}

/// Resolve a playable stream for `id`, reusing a cached URL or an in-flight
/// resolve (e.g. the prefetcher's) when there is one.
pub fn resolve_stream(id: &str, audio: &Audio) -> Result<Stream, String> {
    let started = Instant::now();
    loop {
        if let Some(stream) = cache_get(id) {
            return Ok(stream);
        }
        if let Some(_claim) = Inflight::begin(id) {
            let stream = resolve_uncached(id, audio)?;
            cache_put(id, stream.clone(), URL_TTL);
            return Ok(stream);
        }
        // The claim holder may try two clients and then wait up to 30s for `available_at`.
        if started.elapsed() > YTDLP_RESOLVE_TIMEOUT * 2 + Duration::from_secs(45) {
            return Err("timed out waiting for stream".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Resolve `id` into the cache ahead of time. Errors are left for the real play to report.
pub fn warm_stream(id: &str, audio: &Audio) {
    if cache_get(id).is_none() {
        let _ = resolve_stream(id, audio);
    }
}

/// yt-dlp's `visionos` client needs no JS challenge and carries no pre-roll
/// ad, so it avoids the `available_at` wait of the default clients.
fn resolve_uncached(id: &str, audio: &Audio) -> Result<Stream, String> {
    let clients = match audio.stream_client() {
        Some(client) => vec![Some(client)],
        None => vec![Some(VISION_CLIENT), None],
    };
    let mut last = String::from("yt-dlp did not run");
    for client in clients {
        match ytdlp_stream(id, audio, client) {
            Ok(url) => {
                let user_agent = (client == Some(VISION_CLIENT)).then_some(VISION_UA);
                return Ok(Stream { url, user_agent });
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn ytdlp_stream(id: &str, audio: &Audio, client: Option<&str>) -> Result<String, String> {
    let mut cmd = stream_command(id, audio, client);
    crate::sys::no_window(&mut cmd);
    let out = run_ytdlp(&mut cmd, YTDLP_RESOLVE_TIMEOUT)?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if let Some(url) = stdout
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("http"))
        .filter(|_| out.status.success())
    {
        // YouTube answers 403 on a fresh stream URL until its `available_at` time.
        if let Some(at) = stdout.lines().find_map(|l| l.trim().parse::<u64>().ok()) {
            std::thread::sleep(wait_until(at, SystemTime::now()));
        }
        return Ok(url.to_string());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(stderr
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix("ERROR: "))
        .map(ytdl_reason)
        .unwrap_or_else(|| "yt-dlp returned no stream URL".into()))
}

fn stream_command(id: &str, audio: &Audio, client: Option<&str>) -> Command {
    let mut cmd = ytdlp(audio);
    if let Some(client) = client {
        cmd.arg("--extractor-args")
            .arg(format!("youtube:player_client={client}"));
    }
    cmd.args([
        "-f",
        "bestaudio/best",
        "--no-playlist",
        "--no-warnings",
        "-O",
        "%(available_at|0)s",
        "-g",
    ])
    .arg(format!("https://music.youtube.com/watch?v={id}"))
    .stdin(Stdio::null());
    cmd
}

fn wait_until(at: u64, now: SystemTime) -> Duration {
    let elapsed = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    Duration::from_secs(at)
        .saturating_sub(elapsed)
        .min(Duration::from_secs(30))
}

fn prune(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() > KEEP_FILES {
        files.sort();
        for (_, path) in &files[..files.len() - KEEP_FILES] {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn ytdl_reason(text: &str) -> String {
    let text = text.split("; please report").next().unwrap_or(text).trim();
    let text = match text.strip_prefix('[').and_then(|t| t.split_once("] ")) {
        Some((_, rest)) => match rest.split_once(": ") {
            Some((id, msg)) if id.len() == 11 && !id.contains(' ') => msg,
            _ => rest,
        },
        None => text,
    };
    text.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn download_test_track() -> crate::data::model::Track {
        crate::data::model::Track {
            id: "dQw4w9WgXcQ".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            artists: Vec::new(),
            album: None,
            duration: None,
        }
    }

    #[cfg(unix)]
    #[test]
    fn output_with_timeout_captures_both_streams() {
        let out = output_with_timeout(
            Command::new("sh").args(["-c", "echo out; echo err >&2"]),
            Duration::from_secs(5),
        )
        .unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, b"out\n");
        assert_eq!(out.stderr, b"err\n");
    }

    #[cfg(unix)]
    #[test]
    fn output_with_timeout_kills_hung_process() {
        let started = Instant::now();
        let err = output_with_timeout(Command::new("sleep").arg("30"), Duration::from_millis(200))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn stream_client_argument() {
        let args = |audio: &Audio| -> Vec<String> {
            stream_command("abc", audio, audio.stream_client())
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect()
        };
        assert!(!args(&Audio::default()).contains(&"--extractor-args".to_string()));
        let audio = Audio {
            stream_client: " android_vr ".into(),
            ..Audio::default()
        };
        let args = args(&audio);
        let i = args.iter().position(|a| a == "--extractor-args").unwrap();
        assert_eq!(args[i + 1], "youtube:player_client=android_vr");
    }

    #[test]
    fn persistent_download_arguments() {
        let audio = Audio {
            cookies_from_browser: " firefox:profile ".into(),
            ..Audio::default()
        };
        let dir = std::env::temp_dir().join("drift downloads");
        let cmd = download_command(&download_test_track(), &audio, &dir).unwrap();
        assert_eq!(cmd.get_program(), "yt-dlp");
        let args: Vec<_> = cmd.get_args().map(|arg| arg.to_string_lossy()).collect();
        assert_eq!(
            args,
            vec![
                "--cookies-from-browser",
                "firefox:profile",
                "--ignore-config",
                "-f",
                "bestaudio",
                "--no-playlist",
                "--no-overwrites",
                "--no-progress",
                "--no-warnings",
                "--paths",
                dir.to_str().unwrap(),
                "--output=Artist - Song [dQw4w9WgXcQ].%(ext)s",
                "--",
                "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            ]
        );
    }

    #[test]
    fn persistent_download_sanitizes_names_and_preserves_ids() {
        let mut track = download_test_track();
        track.artist = "../../%(title)s\\Artist".into();
        track.title = " /evil:\"*?<>|\n\0%(id)s ".into();
        let output = |track: &crate::data::model::Track| {
            download_command(track, &Audio::default(), std::path::Path::new("music"))
                .unwrap()
                .get_args()
                .find_map(|arg| arg.to_str()?.strip_prefix("--output=").map(str::to_owned))
                .unwrap()
        };
        let first = output(&track);
        assert_eq!(first.matches('%').count(), 1);
        assert!(first.ends_with(" [dQw4w9WgXcQ].%(ext)s"));
        assert_eq!(std::path::Path::new(&first).components().count(), 1);
        assert!(!first
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c)));
        assert!(!first.starts_with('.'));
        track.id = "aaaaaaaaaaa".into();
        assert_ne!(output(&track), first);
        assert_eq!(download_component("...  "), "Unknown");
        assert_eq!(download_component("Björk"), "Björk");
        assert_eq!(
            download_component("~/$HOME/${USER}/%PATH%"),
            "___HOME__{USER}__PATH_"
        );
        let long = download_component(&"音".repeat(100));
        assert!(long.len() <= 80);
        assert!(long.chars().all(|c| c == '音'));
    }

    #[test]
    fn persistent_download_rejects_invalid_ids_before_io() {
        let dir = std::env::temp_dir().join(format!(
            "drift-invalid-download-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        let mut track = download_test_track();
        for id in [
            "",
            "short",
            "aaaaaaaaaaaa",
            "../aaaaaaaa",
            "aaaaa/aaaaa",
            "aaaaa%aaaaa",
        ] {
            track.id = id.into();
            assert_eq!(
                download_track(&track, &Audio::default(), &dir).unwrap_err(),
                "invalid YouTube track ID"
            );
        }
        assert!(!dir.exists());
        track.id = "_-abcDEF012".into();
        assert!(download_command(&track, &Audio::default(), &dir).is_ok());
    }

    #[test]
    fn url_cache_honours_ttl() {
        let stream = Stream {
            url: "http://x".into(),
            user_agent: None,
        };
        cache_put("cache-test-live", stream.clone(), Duration::from_secs(60));
        cache_put("cache-test-dead", stream.clone(), Duration::ZERO);
        assert_eq!(cache_get("cache-test-live"), Some(stream));
        assert_eq!(cache_get("cache-test-dead"), None);
        assert_eq!(cache_get("cache-test-missing"), None);
        assert!(forget_stream("cache-test-live"));
        assert_eq!(cache_get("cache-test-live"), None);
        assert!(!forget_stream("cache-test-live"));
    }

    #[test]
    fn inflight_claim_is_exclusive() {
        let first = Inflight::begin("inflight-test").expect("first claim");
        assert!(Inflight::begin("inflight-test").is_none());
        drop(first);
        assert!(Inflight::begin("inflight-test").is_some());
    }

    #[test]
    fn explicit_stream_client_overrides_default() {
        let args: Vec<String> = stream_command("abc", &Audio::default(), Some(VISION_CLIENT))
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"youtube:player_client=visionos".to_string()));
    }

    #[test]
    fn wait_until_available_at() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000);
        assert_eq!(wait_until(1_004, now), Duration::from_secs(4));
        assert_eq!(wait_until(0, now), Duration::ZERO);
        assert_eq!(wait_until(999, now), Duration::ZERO);
        assert_eq!(wait_until(5_000, now), Duration::from_secs(30));
        assert_eq!(wait_until(u64::MAX, now), Duration::from_secs(30));
    }

    #[test]
    fn ytdl_reason_is_trimmed() {
        assert_eq!(
            ytdl_reason(
                "[youtube] dQw4w9WgXcQ: Sign in to confirm you're not a bot. Use --cookies. \n"
            ),
            "Sign in to confirm you're not a bot. Use --cookies."
        );
        assert_eq!(
            ytdl_reason("[youtube] dQw4w9WgXcQ: Failed to extract any player response; please report this issue on  https://x"),
            "Failed to extract any player response"
        );
        assert_eq!(ytdl_reason("Unsupported URL: foo"), "Unsupported URL: foo");
    }
}
