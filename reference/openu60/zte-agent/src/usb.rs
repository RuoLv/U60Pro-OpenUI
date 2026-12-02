use serde_json::{json, Value};

use std::path::Path;
use std::sync::OnceLock;

fn cn_firmware() -> bool {
    static CN: OnceLock<bool> = OnceLock::new();
    *CN.get_or_init(|| {
        let v = ubus::uci_get("zwrt_common_info.common_config.integrate_version").unwrap_or_default();
        v.starts_with("CN_ZTE") || v.starts_with("BD_CN")
    })
}

fn read_trim(path: &str) -> String {
    std::fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// Active function targets in configs/c.1 (e.g. "gsi.rndis", "ffs.adb").
fn active_functions() -> Vec<String> {
    let dir = Path::new("/sys/kernel/config/usb_gadget/g1/configs/c.1");
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return out };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with('f') { continue; }
        if let Ok(target) = std::fs::read_link(entry.path()) {
            if let Some(last) = target.file_name().and_then(|s| s.to_str()) {
                out.push(last.to_string());
            }
        }
    }
    out.sort();
    out
}

fn active_mode() -> Option<&'static str> {
    let f = active_functions();
    if f.iter().any(|v| v == "ncm.0") { Some("ncm") }
    else if f.iter().any(|v| v == "gsi.ecm" || v == "ecm.ecm") { Some("ecm") }
    else if f.iter().any(|v| v == "gsi.rndis" || v == "rndis.rndis") { Some("rndis") }
    else { None }
}

fn usb_op() -> Option<i64> {
    read_trim("/sys/class/android_usb/android0/usb_op").parse().ok()
}

fn adb_enabled() -> bool {
    usb_op().unwrap_or(0) >= 1 && active_functions().iter().any(|f| f == "ffs.adb")
}



use crate::handlers::AppState;
use crate::ubus;

pub fn usb_status(_state: &AppState) -> (u16, Value) {
    let ubus = ubus::call("zwrt_bsp.usb", "list", Some("{}"));
    if !cn_firmware() {
        return match ubus {
            Ok(data) => (200, json!({"ok": true, "data": data})),
            Err(e) => (503, json!({"ok": false, "error": e})),
        };
    }
    // B31: the old RPC still reports `mode`/`typec_cc`, but composition lives in configfs.
    let mut data = ubus.unwrap_or_else(|_| json!({}));
    if let Some(obj) = data.as_object_mut() {
        obj.insert("active_mode".into(), json!(active_mode()));
        obj.insert("functions".into(), json!(active_functions()));
        obj.insert("usb_op".into(), json!(usb_op()));
        obj.insert("adb".into(), json!(adb_enabled()));
        obj.insert("available_modes".into(), json!(["user", "debug"]));
    }
    (200, json!({"ok": true, "data": data}))
}

pub fn usb_mode_set(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    if cn_firmware() {
        let mode = parsed["mode"].as_str().unwrap_or("");
        return match mode {
            // B31 stock composition is RNDIS; switching between network compositions goes
            // through configfs, not the removed `zwrt_bsp.usb.set` RPC.
            "user" => match active_mode() {
                Some("rndis") => (200, json!({"ok": true, "data": {"mode": "rndis", "changed": false}})),
                Some(other) => (501, json!({"ok": false, "error": format!(
                    "B31 currently uses {other}; switch composition via configfs is not enabled in this build")})),
                None => (503, json!({"ok": false, "error": "cannot read the USB composition"})),
            },
            // Debug is driven by /sys/class/android_usb/android0/usb_op in rc.local.
            // Writing it live is a documented B31 safety red line; require a reboot.
            "debug" => {
                if adb_enabled() {
                    (200, json!({"ok": true, "data": {"mode": "debug", "changed": false, "adb": true}}))
                } else {
                    (501, json!({"ok": false, "error": "B31: ADB is enabled by the usb_op line in rc.local; change it there and reboot"}))
                }
            }
            "charging" => (501, json!({"ok": false, "error": "B31: charging-only USB composition is not supported by this build"})),
            _ => (400, json!({"ok": false, "error": "unsupported USB mode"})),
        };
    }
    match ubus::call("zwrt_bsp.usb", "set", Some(&parsed.to_string())) {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

pub fn usb_powerbank_set(state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let result = ubus::call("zwrt_bsp.powerbank", "set", Some(&parsed.to_string()));
    // The charger view changes with powerbank mode; make the next read fresh
    // even if BSP_POWERBANK_EVENT lags.
    state.cache.invalidate(crate::cache::CHARGER);
    match result {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}
