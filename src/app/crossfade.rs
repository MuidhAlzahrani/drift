use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::navigation::Pick;
use super::{App, AppEvent, PlayState, Sleep};
use crate::data::model::{RepeatMode, Track};
use crate::integrations::hooks::Event;
use crate::media::fade::{self, Shared, Spec};
use crate::media::player::Player;

/// Fades shorter than this are not worth it; the song just starts.
const MIN_FADE: f64 = 0.25;
/// The outgoing song must still have this much left when its fade ends.
const END_MARGIN: f64 = 0.15;
/// The next song is fetched this long before the fade starts.
const PRELOAD: f64 = 25.0;
/// The next song starts loading this long before the fade should start.
const LOAD_LEAD: f64 = 2.5;
/// A gain below this counts as silent.
const SILENT: f64 = 0.02;
/// Volume reports from mpv are ignored this long after a fade.
const GUARD: Duration = Duration::from_millis(600);

/// How the song that is about to start should fade.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    pub(super) len: f64,
    /// Whether another song is fading out (false: only fade in).
    pub(super) fade_out: bool,
    /// Seconds of the outgoing song left at `at`, in real time.
    pub(super) remaining: f64,
    at: Instant,
}

/// What `check_crossfade` decided about the song after the current one.
#[derive(Clone, Copy, Default)]
pub(super) enum Next {
    #[default]
    Idle,
    Picked(Pick),
    /// Not crossfaded: it plays the normal way.
    Skip,
}

/// A fade in progress, or about to start.
pub(super) struct Xfade {
    out: Option<Player>,
    plan: Plan,
    /// Gain the outgoing player already has.
    out_gain: f64,
    shared: Arc<Shared>,
    token: u64,
    started: bool,
}

enum Mode {
    Cross,
    FadeIn,
    Plain,
}

impl App {
    /// Decides, as a song is about to start, how it should fade. Must run
    /// before the playback state is changed to the new song.
    pub(super) fn plan_fade(&mut self) {
        let auto = std::mem::take(&mut self.xf_auto);
        let ended = std::mem::take(&mut self.track_ended);
        self.xf_state = Next::Idle;
        // A second skip while the first is still loading keeps its plan.
        if self.play_state == PlayState::Loading && self.fade_plan.is_some() {
            return;
        }
        self.fade_plan = None;
        let cfg = self.crossfade;
        if !cfg.enabled {
            return;
        }
        match self.play_state {
            PlayState::Playing if !ended => {
                let mut len = if auto { cfg.duration } else { cfg.skip_duration };
                if self.duration > 0.0 {
                    len = len.min(self.duration / 2.0);
                }
                if len < MIN_FADE {
                    return;
                }
                let remaining = if self.duration > 0.0 {
                    ((self.duration - self.position) / self.speed.max(0.25)).max(0.0)
                } else {
                    f64::INFINITY
                };
                self.fade_plan = Some(Plan {
                    len,
                    fade_out: true,
                    remaining,
                    at: Instant::now(),
                });
            }
            PlayState::Stopped if cfg.start_fade >= MIN_FADE => {
                self.fade_plan = Some(Plan {
                    len: cfg.start_fade,
                    fade_out: false,
                    remaining: 0.0,
                    at: Instant::now(),
                });
            }
            _ => {}
        }
    }

    /// Issues the load that starts the new song, fading if a plan is pending.
    pub(super) fn load_faded(&mut self, f: impl Fn(&mut Player) -> Result<()>) -> Result<()> {
        let Some(plan) = self.fade_plan.take().filter(|_| self.crossfade.enabled) else {
            self.finish_fade();
            return self.with_player(f);
        };
        // A fade that is still running is interrupted: its incoming song becomes
        // the outgoing one, from the gain it has reached.
        let out_gain = match &self.xfade {
            Some(x) if x.started => x.shared.in_gain(),
            Some(_) => 0.0,
            None => 1.0,
        };
        self.end_fade(false);
        let left = plan.remaining - plan.at.elapsed().as_secs_f64();
        let mode = match (plan.fade_out, out_gain >= SILENT, left >= MIN_FADE + END_MARGIN) {
            (true, true, true) => Mode::Cross,
            (true, true, false) => Mode::Plain,
            _ => Mode::FadeIn,
        };
        match mode {
            Mode::Plain => {
                self.restore_volume();
                self.with_player(f)
            }
            Mode::FadeIn => {
                let result = self.with_player(|p| {
                    p.set_volume_f(0.0)?;
                    f(p)
                });
                match result {
                    Ok(()) => {
                        self.begin_fade(None, plan, 0.0);
                        Ok(())
                    }
                    Err(e) => {
                        self.restore_volume();
                        Err(e)
                    }
                }
            }
            Mode::Cross => {
                let mut old = self.player.take();
                if old.as_mut().is_some_and(|p| !p.is_alive()) {
                    old = None;
                }
                let Some(old) = old else {
                    return self.with_player(f);
                };
                match self.spawn_player(0) {
                    Ok(mut new) => match f(&mut new) {
                        Ok(()) => {
                            self.player = Some(new);
                            self.begin_fade(Some(old), plan, out_gain);
                            Ok(())
                        }
                        Err(_) => {
                            drop(new);
                            self.player = Some(old);
                            self.restore_volume();
                            self.with_player(f)
                        }
                    },
                    Err(_) => {
                        self.player = Some(old);
                        self.restore_volume();
                        self.with_player(f)
                    }
                }
            }
        }
    }

    fn begin_fade(&mut self, out: Option<Player>, plan: Plan, out_gain: f64) {
        self.fade_token += 1;
        self.xfade = Some(Xfade {
            out,
            plan,
            out_gain,
            shared: Shared::new(self.volume),
            token: self.fade_token,
            started: false,
        });
    }

    /// Starts ramping the volumes. Runs when the new song has loaded.
    pub(super) fn start_ramp(&mut self) {
        let cfg = self.crossfade;
        let Some(x) = self.xfade.as_mut().filter(|x| !x.started) else {
            return;
        };
        x.started = true;
        let mut len = x.plan.len;
        if x.out.is_some() {
            // The overlap has to end before the outgoing song does.
            let left = x.plan.remaining - x.plan.at.elapsed().as_secs_f64();
            len = len.min(left - END_MARGIN);
        }
        let Some(incoming) = self.player.as_ref().map(Player::handle) else {
            return;
        };
        if len < MIN_FADE {
            self.finish_fade();
            return;
        }
        x.shared.volume.store(self.volume, Ordering::SeqCst);
        let spec = Spec {
            len,
            in_curve: cfg.in_curve(),
            out_curve: cfg.out_curve(),
            out_start: x.out_gain,
        };
        let outgoing = x.out.as_ref().map(Player::handle);
        let token = x.token;
        let tx = self.tx.clone();
        fade::spawn(spec, Arc::clone(&x.shared), incoming, outgoing, move || {
            let _ = tx.send(AppEvent::FadeDone(token));
        });
    }

    pub(super) fn on_fade_done(&mut self, token: u64) {
        if self.xfade.as_ref().is_some_and(|x| x.token == token) {
            self.finish_fade();
        }
    }

    /// Ends a fade, if there is one: drops the outgoing song and puts the
    /// volume back to what the user set.
    pub(super) fn finish_fade(&mut self) {
        if self.xfade.is_some() {
            self.end_fade(true);
        }
    }

    fn end_fade(&mut self, restore_volume: bool) {
        let Some(x) = self.xfade.take() else {
            return;
        };
        x.shared.cancel.store(true, Ordering::SeqCst);
        if let Some(out) = x.out {
            // Dropping a player waits for mpv to quit.
            std::thread::spawn(move || drop(out));
        }
        if restore_volume {
            self.restore_volume();
        }
    }

    fn restore_volume(&mut self) {
        self.volume_guard = Some(Instant::now() + GUARD);
        let volume = self.volume;
        if let Some(p) = self.player.as_mut() {
            let _ = p.set_volume(volume);
        }
    }

    /// mpv reports its volume while it is being faded; that is not the user's.
    pub(super) fn volume_events_ignored(&self) -> bool {
        self.xfade.is_some() || self.volume_guard.is_some_and(|t| Instant::now() < t)
    }

    pub(super) fn fade_set_volume(&mut self, volume: u8) {
        if let Some(x) = &self.xfade {
            x.shared.volume.store(volume, Ordering::SeqCst);
        }
    }

    pub(super) fn fade_set_pause(&mut self, pause: bool) {
        if let Some(x) = self.xfade.as_mut() {
            x.shared.paused.store(pause, Ordering::SeqCst);
            if let Some(out) = x.out.as_mut() {
                let _ = out.set_pause(pause);
            }
        }
    }

    /// Starts the next song early, so that it overlaps the end of this one.
    pub(super) fn check_crossfade(&mut self) {
        let cfg = self.crossfade;
        if !cfg.enabled
            || cfg.duration < MIN_FADE
            || self.xfade.is_some()
            || self.want.is_some()
            || self.play_state != PlayState::Playing
            || self.duration <= 0.0
            || self.duration < cfg.min_track
            || matches!(self.xf_state, Next::Skip)
        {
            return;
        }
        let len = cfg.duration.min(self.duration / 2.0);
        let left = (self.duration - self.position) / self.speed.max(0.25);
        if left > len + PRELOAD {
            return;
        }
        if matches!(self.xf_state, Next::Idle) {
            self.xf_state = self.pick_for_crossfade();
        }
        let Next::Picked(pick) = self.xf_state else {
            return;
        };
        if left > len + LOAD_LEAD {
            return;
        }
        self.fire_hook(Event::SongEnd);
        self.xf_auto = true;
        match pick {
            Pick::Queue(i) => self.play_index(i),
            Pick::Radio(i) => self.play_radio(i),
        }
    }

    fn pick_for_crossfade(&mut self) -> Next {
        if self.sleep == Some(Sleep::AfterSong) || self.repeat == RepeatMode::One {
            return Next::Skip;
        }
        let Some(pick) = self.next_pick() else {
            return Next::Skip;
        };
        let Some(next) = self.pick_track(pick).cloned() else {
            return Next::Skip;
        };
        if self.crossfade.gapless_albums {
            let current = self.now_track().and_then(|t| t.album.as_deref());
            if current.is_some() && current == next.album.as_deref() {
                return Next::Skip;
            }
        }
        self.prefetch_track(&next);
        Next::Picked(pick)
    }

    fn pick_track(&self, pick: Pick) -> Option<&Track> {
        match pick {
            Pick::Queue(i) => self.queue.get(i),
            Pick::Radio(i) => self.radio.get(i),
        }
    }
}
