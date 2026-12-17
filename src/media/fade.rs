use std::f64::consts::FRAC_PI_2;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::media::player::Handle;

/// How often the ramp thread updates the volumes.
const STEP: Duration = Duration::from_millis(20);

/// The shape of one side of a fade, as the gain over the progress `t` (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FadeCurve {
    /// Straight line. Keeps the summed amplitude constant for related material.
    Linear,
    /// Quarter sine and cosine. Keeps the perceived loudness constant.
    #[default]
    #[serde(alias = "equal_power")]
    EqualPower,
    /// Smoothstep: gentle at both ends, steep in the middle.
    #[serde(alias = "s_curve")]
    SCurve,
    /// `t²`: slow start, fast finish.
    Quadratic,
    /// `√t`: fast start, slow finish.
    Sqrt,
}

impl FadeCurve {
    /// Gain of a rising fade (0 at `t = 0`, 1 at `t = 1`).
    pub fn rise(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            FadeCurve::Linear => t,
            FadeCurve::EqualPower => (t * FRAC_PI_2).sin(),
            FadeCurve::SCurve => t * t * (3.0 - 2.0 * t),
            FadeCurve::Quadratic => t * t,
            FadeCurve::Sqrt => t.sqrt(),
        }
    }

    /// Gain of a falling fade: the same curve run backwards.
    pub fn fall(self, t: f64) -> f64 {
        self.rise(1.0 - t.clamp(0.0, 1.0))
    }
}

/// State shared between the app and the ramp thread.
pub struct Shared {
    pub cancel: AtomicBool,
    pub paused: AtomicBool,
    /// The user's volume, which the gains scale.
    pub volume: AtomicU8,
    /// Gain of the incoming player, as `f32` bits.
    in_gain: AtomicU32,
}

impl Shared {
    pub fn new(volume: u8) -> Arc<Shared> {
        Arc::new(Shared {
            cancel: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            volume: AtomicU8::new(volume),
            in_gain: AtomicU32::new(0f32.to_bits()),
        })
    }

    pub fn in_gain(&self) -> f64 {
        f64::from(f32::from_bits(self.in_gain.load(Ordering::SeqCst)))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Spec {
    /// Seconds the fade takes.
    pub len: f64,
    pub in_curve: FadeCurve,
    pub out_curve: FadeCurve,
    /// Gain the outgoing player already has, so an interrupted fade continues smoothly.
    pub out_start: f64,
}

/// Incoming and outgoing gain at progress `t`.
pub fn gains(spec: &Spec, t: f64) -> (f64, f64) {
    (
        spec.in_curve.rise(t),
        spec.out_start * spec.out_curve.fall(t),
    )
}

/// Ramps the volumes until the fade is done, then calls `done`. A cancelled
/// ramp stops without calling it. Time stands still while `paused` is set.
pub fn spawn(
    spec: Spec,
    shared: Arc<Shared>,
    incoming: Handle,
    outgoing: Option<Handle>,
    done: impl FnOnce() + Send + 'static,
) {
    std::thread::spawn(move || {
        let mut elapsed = 0.0;
        let mut last = Instant::now();
        loop {
            std::thread::sleep(STEP);
            let now = Instant::now();
            let dt = now.duration_since(last).as_secs_f64();
            last = now;
            if shared.cancel.load(Ordering::SeqCst) {
                return;
            }
            if shared.paused.load(Ordering::SeqCst) {
                continue;
            }
            elapsed += dt;
            let t = if spec.len > 0.0 {
                (elapsed / spec.len).min(1.0)
            } else {
                1.0
            };
            let (gain_in, gain_out) = gains(&spec, t);
            shared.in_gain.store((gain_in as f32).to_bits(), Ordering::SeqCst);
            let volume = f64::from(shared.volume.load(Ordering::SeqCst));
            let alive = incoming.set_volume(volume * gain_in).is_ok();
            if let Some(out) = &outgoing {
                // The outgoing song may already be gone; that is not an error.
                let _ = out.set_volume(volume * gain_out);
            }
            if !alive || t >= 1.0 {
                break;
            }
        }
        if !shared.cancel.load(Ordering::SeqCst) {
            done();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [FadeCurve; 5] = [
        FadeCurve::Linear,
        FadeCurve::EqualPower,
        FadeCurve::SCurve,
        FadeCurve::Quadratic,
        FadeCurve::Sqrt,
    ];

    #[test]
    fn every_curve_runs_from_silence_to_full() {
        for curve in ALL {
            assert_eq!(curve.rise(0.0), 0.0, "{curve:?}");
            assert!((curve.rise(1.0) - 1.0).abs() < 1e-12, "{curve:?}");
            assert!((curve.fall(0.0) - 1.0).abs() < 1e-12, "{curve:?}");
            assert!(curve.fall(1.0).abs() < 1e-12, "{curve:?}");
        }
    }

    #[test]
    fn curves_never_decrease_and_stay_in_range() {
        for curve in ALL {
            let mut previous = 0.0;
            for i in 0..=100 {
                let g = curve.rise(f64::from(i) / 100.0);
                assert!((0.0..=1.0 + 1e-12).contains(&g), "{curve:?} at {i}");
                assert!(g + 1e-12 >= previous, "{curve:?} drops at {i}");
                previous = g;
            }
        }
    }

    #[test]
    fn out_of_range_progress_is_clamped() {
        for curve in ALL {
            assert_eq!(curve.rise(-3.0), curve.rise(0.0));
            assert_eq!(curve.rise(7.0), curve.rise(1.0));
            assert_eq!(curve.fall(-3.0), curve.fall(0.0));
        }
    }

    #[test]
    fn equal_power_keeps_the_power_constant() {
        let spec = Spec {
            len: 6.0,
            in_curve: FadeCurve::EqualPower,
            out_curve: FadeCurve::EqualPower,
            out_start: 1.0,
        };
        for i in 0..=20 {
            let (a, b) = gains(&spec, f64::from(i) / 20.0);
            assert!((a * a + b * b - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn linear_keeps_the_amplitude_constant() {
        let spec = Spec {
            len: 6.0,
            in_curve: FadeCurve::Linear,
            out_curve: FadeCurve::Linear,
            out_start: 1.0,
        };
        for i in 0..=20 {
            let (a, b) = gains(&spec, f64::from(i) / 20.0);
            assert!((a + b - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn an_interrupted_fade_continues_from_its_gain() {
        let spec = Spec {
            len: 2.0,
            in_curve: FadeCurve::Linear,
            out_curve: FadeCurve::Linear,
            out_start: 0.4,
        };
        assert_eq!(gains(&spec, 0.0), (0.0, 0.4));
        assert_eq!(gains(&spec, 1.0), (1.0, 0.0));
    }

    /// Needs mpv: `cargo test -- --ignored ramp_moves_two_real_mpv`.
    #[test]
    #[ignore]
    fn ramp_moves_two_real_mpv_volumes() {
        use crate::media::player::{Player, PlayerEvent};
        use std::sync::mpsc;

        std::env::set_var("DRIFT_MPV_ARGS", "--ao=null");
        let (tx_a, rx_a) = mpsc::channel();
        let (tx_b, rx_b) = mpsc::channel();
        let a = Player::spawn(80, move |e| {
            let _ = tx_a.send(e);
        })
        .expect("spawn mpv a");
        let b = Player::spawn(0, move |e| {
            let _ = tx_b.send(e);
        })
        .expect("spawn mpv b");
        let (done_tx, done_rx) = mpsc::channel();
        spawn(
            Spec {
                len: 0.6,
                in_curve: FadeCurve::Linear,
                out_curve: FadeCurve::Linear,
                out_start: 1.0,
            },
            Shared::new(80),
            b.handle(),
            Some(a.handle()),
            move || {
                let _ = done_tx.send(());
            },
        );
        done_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the ramp finishes");
        std::thread::sleep(Duration::from_millis(300));
        let volumes = |rx: &mpsc::Receiver<PlayerEvent>| -> Vec<f64> {
            rx.try_iter()
                .filter_map(|e| match e {
                    PlayerEvent::Volume(v) => Some(v),
                    _ => None,
                })
                .collect()
        };
        let (va, vb) = (volumes(&rx_a), volumes(&rx_b));
        assert!(vb.len() >= 5 && va.len() >= 5, "{va:?} {vb:?}");
        assert!(vb.windows(2).all(|w| w[0] <= w[1]), "{vb:?}");
        assert!(va.windows(2).all(|w| w[0] >= w[1]), "{va:?}");
        assert_eq!(vb.last(), Some(&80.0));
        assert_eq!(va.last(), Some(&0.0));
    }

    #[test]
    fn curve_names_parse() {
        #[derive(Deserialize)]
        struct T {
            curve: FadeCurve,
        }
        let parse = |name: &str| toml::from_str::<T>(&format!("curve = \"{name}\""));
        assert_eq!(parse("linear").unwrap().curve, FadeCurve::Linear);
        assert_eq!(parse("equal-power").unwrap().curve, FadeCurve::EqualPower);
        assert_eq!(parse("equal_power").unwrap().curve, FadeCurve::EqualPower);
        assert_eq!(parse("s-curve").unwrap().curve, FadeCurve::SCurve);
        assert_eq!(parse("quadratic").unwrap().curve, FadeCurve::Quadratic);
        assert_eq!(parse("sqrt").unwrap().curve, FadeCurve::Sqrt);
        assert!(parse("bouncy").is_err());
    }
}
