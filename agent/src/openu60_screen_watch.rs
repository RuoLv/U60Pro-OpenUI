//! Keeps the OpenU60 touchscreen watcher running when it is installed.
//! The OpenUI agent's own C screen supervisor is disabled while this binary exists.

use std::process::Command;
use std::time::{Duration, Instant};

const BIN: &str = "/data/openu60/screen/openu60-screen";
const SETTINGS: &str = "/data/openu60/screen/settings.json";

fn enabled() -> bool {
    std::fs::read_to_string(SETTINGS)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("enabled").and_then(serde_json::Value::as_bool))
        .unwrap_or(true)
}

fn spawn<F: FnOnce() + Send + 'static>(name: &str, f: F) {
    let _ = std::thread::Builder::new().name(name.to_string()).spawn(f);
}

pub fn start() {
    spawn("openu60-screen-watch", || {
        std::thread::sleep(Duration::from_secs(30));
        loop {
            if !std::path::Path::new(BIN).exists() {
                std::thread::sleep(Duration::from_secs(60));
                continue;
            }
            if !enabled() {
                std::thread::sleep(Duration::from_secs(10));
                continue;
            }
            let started = Instant::now();
            match Command::new(BIN).arg("watch").status() {
                Ok(s) => eprintln!("[openu60-screen] watcher exited ({s})"),
                Err(e) => eprintln!("[openu60-screen] watcher failed to start: {e}"),
            }
            let pause = if started.elapsed() < Duration::from_secs(10) { 60 } else { 5 };
            std::thread::sleep(Duration::from_secs(pause));
        }
    });
}
