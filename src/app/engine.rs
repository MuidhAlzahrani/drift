use anyhow::Result;

use super::{App, AppEvent, Level, PlayState, Sleep};
use crate::integrations::hooks::Event;
use crate::media::local;
use crate::data::model::{RepeatMode, Track};
use crate::media::player::{Player, PlayerEvent};
use crate::media::ytdlp;

/// Fresh stream URLs to try for a song before skipping it.
const MAX_STREAM_RETRIES: u8 = 3;

impl App {
    pub(super) fn ensure_player(&mut self) -> Result<&mut Player> {
        if let Some(p) = self.player.as_mut() {
            if !p.is_alive() {
                self.player = None;
            }
        }
        if self.player.is_none() {
            let p = self.spawn_player(self.volume)?;
            self.player = Some(p);
        }
        Ok(self.player.as_mut().expect("player was just created"))
    }

    /// Starts an mpv at `volume`. Its events carry a new generation, so those of
    /// the player it replaces (or fades out beside) are ignored.
    pub(super) fn spawn_player(&mut self, volume: u8) -> Result<Player> {
        self.player_gen += 1;
        let generation = self.player_gen;
        let tx = self.tx.clone();
        let mut p = Player::spawn(volume, move |ev| {
            let _ = tx.send(AppEvent::Player(generation, ev));
        })?;
        if self.speed != 1.0 {
            let _ = p.set_speed(self.speed);
        }
        Ok(p)
    }

    pub(super) fn with_player(&mut self, f: impl Fn(&mut Player) -> Result<()>) -> Result<()> {
        match self.ensure_player().and_then(&f) {
            Ok(()) => Ok(()),
            Err(error) => {
                // A running mpv that rejects a cmd needs
                // to be left alone, since restarting it drops the
                // loaded track while the state is still `playing`
                if self.player.as_mut().is_some_and(|p| p.is_alive()) {
                    return Err(error);
                }
                
                self.player = None;
                self.ensure_player().and_then(f)
            }
        }
    }

    pub(super) fn on_player(&mut self, ev: PlayerEvent) {
        // While resolving the next track, mpv can still report events for
        // the previous one. Those must not update or advance the new track.
        if (self.want.is_some() || self.play_state == PlayState::Stopped)
            && matches!(
                &ev,
                PlayerEvent::Position(_)
                    | PlayerEvent::Duration(_)
                    | PlayerEvent::FileLoaded
                    | PlayerEvent::EndOfFile
                    | PlayerEvent::LoadError(_)
            )
        {
            return;
        }
        match ev {
            PlayerEvent::Position(Some(p)) => {
                self.position = p;
                self.check_crossfade();
            }
            PlayerEvent::Position(None) => {}
            PlayerEvent::Duration(Some(d)) => self.duration = d,
            PlayerEvent::Duration(None) => {}
            PlayerEvent::Paused(p) => match (self.play_state, p) {
                (PlayState::Playing, true) => self.play_state = PlayState::Paused,
                (PlayState::Paused, false) => self.play_state = PlayState::Playing,
                _ => {}
            },
            PlayerEvent::Volume(v) => {
                if !self.volume_events_ignored() {
                    self.volume = v.round().clamp(0.0, 130.0) as u8;
                }
            }
            PlayerEvent::FileLoaded => {
                self.play_state = PlayState::Playing;
                self.fail_streak = 0;
                self.stream_retries = 0;
                self.track_ended = false;
                self.start_ramp();
                self.record_play();
                self.fire_hook(Event::SongStart);
                self.prefetch_next();
                self.queue_next();
                if let Some((id, pos)) = self.resume.take() {
                    let ok = self.now_track().is_some_and(|t| {
                        t.id == id && t.duration.is_none_or(|d| pos < f64::from(d) - 1.0)
                    });
                    if ok && pos > 1.0 {
                        let _ = self.with_player(|p| p.seek_absolute(pos));
                        self.position = pos;
                    }
                }
            }
            PlayerEvent::EndOfFile => {
                if self.play_state != PlayState::Stopped {
                    self.track_ended = true;
                    self.fire_hook(Event::SongEnd);
                    if self.sleep == Some(Sleep::AfterSong) {
                        self.stop_playback();
                        self.info("Sleep timer: playback stopped");
                    } else if !self.enter_queued() {
                        self.advance(true);
                    }
                }
            }
            PlayerEvent::LoadError(msg) => {
                self.finish_fade();
                if self.retry_stream() {
                    return;
                }
                let name = self.now_track().map(Track::label).unwrap_or_default();
                self.fail_streak = self.fail_streak.saturating_add(1);
                if self.fail_streak >= 3 {
                    self.stop_playback();
                    self.error(format!("Playback failed 3 times in a row: {msg}"));
                } else {
                    self.advance(true);
                    // Reported last, or the next song's message would hide it.
                    if self.status.as_ref().is_none_or(|s| s.level != Level::Error) {
                        self.error(format!(
                            "Can't play \u{201c}{name}\u{201d} ({msg}) — skipping"
                        ));
                    }
                }
            }
            PlayerEvent::Died => {
                self.player = None;
                self.finish_fade();
                self.queued = None;
                self.gapless_want = None;
                if self.play_state != PlayState::Stopped && self.want.is_none() {
                    self.play_state = PlayState::Stopped;
                    self.error("mpv exited unexpectedly; it will restart on next play");
                }
            }
        }
    }

    /// YouTube sometimes hands out a stream URL that answers 403 for good, while
    /// a new one for the same song works. Drops the URL that failed and loads the
    /// current song again. False if it wasn't streamed or is out of retries.
    fn retry_stream(&mut self) -> bool {
        let Some((id, duration)) = self.now_track().map(|t| (t.id.clone(), t.duration)) else {
            return false;
        };
        if !ytdlp::forget_stream(&id) || self.stream_retries >= MAX_STREAM_RETRIES {
            return false;
        }
        self.stream_retries += 1;
        self.play_state = PlayState::Loading;
        self.load_track(&id, duration);
        true
    }

    pub(super) fn record_play(&mut self) {
        let Some(track) = self.now_track().cloned() else {
            return;
        };
        self.history_data.record(&track);
        if let Err(e) = self.history_data.save() {
            self.error(format!("Could not save history: {e:#}"));
        }
        if let Some(s) = self.scrobbler.as_mut() {
            s.start(&track);
        }
    }

    pub(super) fn fetch_audio(&mut self, id: &str) {
        if self.fetching.as_deref() == Some(id) {
            return;
        }
        self.fetching = Some(id.to_string());
        let tx = self.tx.clone();
        let id = id.to_string();
        let audio = self.audio.clone();
        std::thread::spawn(move || {
            let result = ytdlp::fetch_audio(&id, &audio);
            let _ = tx.send(AppEvent::Audio { id, result });
        });
    }

    pub(super) fn load_track(&mut self, id: &str, duration: Option<u32>) {
        self.want = Some(id.to_string());
        self.queued = None;
        self.gapless_want = None;
        /* boot mpv while the stream URL resolves */
        let _ = self.ensure_player();
        let on_disk = if self.local.prefer_local || local::is_local_id(id) {
            local::path_for(id)
        } else {
            None
        };
        match on_disk.or_else(|| ytdlp::cached_audio(id)) {
            Some(path) => self.on_audio(id.to_string(), Ok(path)),
            None if local::is_local_id(id) => self.on_audio(
                id.to_string(),
                Err("This file is gone from your music folder (try :scan)".into()),
            ),
            None if self.audio.should_download(duration) => self.fetch_audio(id),
            None => self.resolve_stream(id),
        }
    }

    /* Start playing from the network right away; no full download first. */

    pub(super) fn resolve_stream(&mut self, id: &str) {
        if self.resolving.as_deref() == Some(id) {
            return;
        }
        self.resolving = Some(id.to_string());
        let tx = self.tx.clone();
        let id = id.to_string();
        let audio = self.audio.clone();
        std::thread::spawn(move || {
            let result = ytdlp::resolve_stream(&id, &audio);
            let _ = tx.send(AppEvent::Stream { id, result });
        });
    }

    pub(super) fn on_stream(&mut self, id: String, result: Result<ytdlp::Stream, String>) {
        if self.resolving.as_deref() == Some(id.as_str()) {
            self.resolving = None;
        }
        if self.want.as_deref() != Some(id.as_str()) {
            if self.gapless_want.as_deref() == Some(id.as_str()) {
                self.gapless_want = None;
                if let Ok(stream) = result {
                    self.append_next(&id, |p| p.append_stream(&stream.url, stream.user_agent));
                }
            }
            return;
        }
        self.want = None;
        match result {
            Ok(stream) => {
                if let Err(e) =
                    self.load_faded(|p| p.load_with_agent(&stream.url, stream.user_agent))
                {
                    self.play_state = PlayState::Stopped;
                    self.error(format!("Playback failed: {e:#}"));
                }
            }
            Err(msg) => self.on_player(PlayerEvent::LoadError(msg)),
        }
    }

    pub(super) fn on_audio(&mut self, id: String, result: Result<std::path::PathBuf, String>) {
        if self.fetching.as_deref() == Some(id.as_str()) {
            self.fetching = None;
        }
        if self.want.as_deref() != Some(id.as_str()) {
            if self.gapless_want.as_deref() == Some(id.as_str()) {
                self.gapless_want = None;
                if let Ok(path) = result {
                    let path = path.to_string_lossy().into_owned();
                    self.append_next(&id, |p| p.append_file(&path));
                }
            }
            return;
        }
        self.want = None;
        match result {
            Ok(path) => {
                let path = path.to_string_lossy().into_owned();
                if let Err(e) = self.load_faded(|p| p.load(&path)) {
                    self.play_state = PlayState::Stopped;
                    self.error(format!("Playback failed: {e:#}"));
                }
            }
            Err(msg) => self.on_player(PlayerEvent::LoadError(msg)),
        }
    }

    pub(super) fn queue_next(&mut self) {
        self.queued = None;
        self.gapless_want = None;
        if self.shuffle
            || self.on_radio
            || self.repeat == RepeatMode::One
            || self.sleep == Some(Sleep::AfterSong)
        {
            return;
        }
        let Some(next) = self.current.and_then(|c| self.queue.get(c + 1)) else {
            return;
        };
        let id = next.id.clone();
        let duration = next.duration;
        let on_disk = if self.local.prefer_local || local::is_local_id(&id) {
            local::path_for(&id)
        } else {
            None
        };
        match on_disk.or_else(|| ytdlp::cached_audio(&id)) {
            Some(path) => {
                let path = path.to_string_lossy().into_owned();
                self.append_next(&id, |p| p.append_file(&path));
            }
            None if local::is_local_id(&id) => {}
            None if self.audio.should_download(duration) => {
                if self.fetching.as_deref().is_none_or(|f| f == id) {
                    self.gapless_want = Some(id.clone());
                    self.fetch_audio(&id);
                }
            }
            None => {
                self.gapless_want = Some(id.clone());
                self.resolve_stream(&id);
            }
        }
    }

    fn append_next(&mut self, id: &str, f: impl FnOnce(&mut Player) -> Result<bool>) {
        let Some(idx) = self.current.map(|c| c + 1) else {
            return;
        };
        if !matches!(self.play_state, PlayState::Playing | PlayState::Paused)
            || self.queue.get(idx).is_none_or(|t| t.id != id)
        {
            return;
        }
        let Some(player) = self.player.as_mut() else {
            return;
        };
        if f(player).unwrap_or(false) {
            self.queued = Some((idx, id.to_string()));
        }
    }

    fn enter_queued(&mut self) -> bool {
        let Some((idx, id)) = self.queued.take() else {
            return false;
        };
        if self.shuffle || self.repeat == RepeatMode::One || self.current != idx.checked_sub(1) {
            return false;
        }
        let Some(track) = self.queue.get(idx).filter(|t| t.id == id).cloned() else {
            return false;
        };
        self.resume = None;
        self.stream_retries = 0;
        self.current = Some(idx);
        self.played.insert(idx);
        self.position = 0.0;
        self.duration = track.duration.map_or(0.0, f64::from);
        self.info(format!("♪ {}", track.label()));
        true
    }

    pub(super) fn prefetch_next(&mut self) {
        if self.shuffle || self.on_radio {
            return;
        }
        let Some(next) = self
            .current
            .and_then(|c| self.queue.get(c + 1))
            .cloned()
        else {
            return;
        };
        self.prefetch_track(&next);
    }

    /// Gets a song ready ahead of time: warms its stream URL, or downloads it.
    pub(super) fn prefetch_track(&mut self, next: &Track) {
        if self.fetching.is_some() {
            return;
        }
        let id = next.id.clone();
        if local::is_local_id(&id) || (self.local.prefer_local && local::path_for(&id).is_some()) {
            return;
        }
        if !self.audio.should_download(next.duration) {
            let audio = self.audio.clone();
            std::thread::spawn(move || ytdlp::warm_stream(&id, &audio));
            return;
        }
        if ytdlp::cached_audio(&id).is_none() {
            self.fetch_audio(&id);
        }
    }
}
