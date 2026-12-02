//! Screen setting shared with the watcher. The touchscreen UI edits its own
//! file; the agent only needs `enabled` to decide whether to start it.

const SETTINGS: &str = "/data/openu60/screen/settings.json";

/// The OpenU60 screen can be turned off completely: then neither the UI nor its
/// power-key watcher runs, and the stock UI stays.
pub fn enabled() -> bool {
    std::fs::read_to_string(SETTINGS)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("enabled").and_then(serde_json::Value::as_bool))
        .unwrap_or(true)
}