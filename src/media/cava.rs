use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::config::Visualizer;
use crate::data::store::{write_atomic, Store};

const RANGE: f32 = 1000.0;

pub struct Cava {
    child: Child,
    levels: Arc<Mutex<Vec<f32>>>,
    alive: Arc<AtomicBool>,
}

fn config_text(bars: usize) -> String {
    format!(
        "[general]\nbars = {bars}\nframerate = 30\n\n[output]\nmethod = raw\nraw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = {RANGE}\nbar_delimiter = 59\nframe_delimiter = 10\n"
    )
}

fn parse_frame(line: &str) -> Vec<f32> {
    line.split(';')
        .filter_map(|v| v.trim().parse::<f32>().ok())
        .map(|v| (v / RANGE).clamp(0.0, 1.0))
        .collect()
}

impl Cava {
    pub fn spawn(cfg: &Visualizer) -> Result<Cava, String> {
        let path = Store::dir()
            .map_err(|e| e.to_string())?
            .join("cava.conf");
        write_atomic(&path, &config_text(cfg.bars)).map_err(|e| e.to_string())?;
        let command = cfg.command.trim();
        let mut child = Command::new(command)
            .arg("-p")
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run {command}: {e}"))?;
        let stdout = child.stdout.take().ok_or("cava gave no output")?;
        let levels = Arc::new(Mutex::new(Vec::new()));
        let alive = Arc::new(AtomicBool::new(true));
        {
            let levels = Arc::clone(&levels);
            let alive = Arc::clone(&alive);
            thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    let frame = parse_frame(&line);
                    if !frame.is_empty() {
                        *levels.lock().unwrap_or_else(|p| p.into_inner()) = frame;
                    }
                }
                alive.store(false, Ordering::Relaxed);
            });
        }
        Ok(Cava {
            child,
            levels,
            alive,
        })
    }

    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
    }

    pub fn levels(&self) -> Vec<f32> {
        self.levels
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

impl Drop for Cava {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_is_scaled_and_clamped() {
        assert_eq!(parse_frame("0;500;1000;2000;"), vec![0.0, 0.5, 1.0, 1.0]);
    }

    #[test]
    fn junk_is_skipped() {
        assert_eq!(parse_frame("x;250;;"), vec![0.25]);
        assert!(parse_frame("").is_empty());
    }

    #[test]
    fn config_requests_raw_ascii_on_stdout() {
        let text = config_text(24);
        assert!(text.contains("bars = 24"));
        assert!(text.contains("method = raw"));
        assert!(text.contains("raw_target = /dev/stdout"));
        assert!(text.contains("data_format = ascii"));
    }
}
