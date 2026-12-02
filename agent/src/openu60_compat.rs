//! Compatibility routes for the OpenU60 web panel and touchscreen.
//!
//! The OpenU60 UI was written against a different agent API. This module maps
//! its paths onto the OpenUI agent's modules and a few direct ubus/sysfs reads.
//! Only paths listed here are intercepted; everything else falls through to the
//! stock OpenUI routes.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tiny_http::Method;

use crate::handlers::AppState;
use crate::ubus;

fn ok(data: Value) -> (u16, Value) {
    (200, json!({"ok": true, "data": data}))
}

fn bad(status: u16, message: impl Into<String>) -> (u16, Value) {
    (status, json!({"ok": false, "error": message.into()}))
}

fn body_json(body: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(body).map_err(|e| format!("invalid JSON: {e}"))
}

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

fn active_usb_functions() -> Vec<String> {
    let dir = std::path::Path::new("/sys/kernel/config/usb_gadget/g1/configs/c.1");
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

fn usb_active_mode() -> Option<&'static str> {
    let f = active_usb_functions();
    if f.iter().any(|v| v == "ncm.0") { Some("ncm") }
    else if f.iter().any(|v| v == "gsi.ecm" || v == "ecm.ecm") { Some("ecm") }
    else if f.iter().any(|v| v == "gsi.rndis" || v == "rndis.rndis") { Some("rndis") }
    else { None }
}

fn usb_op() -> i64 {
    read_trim("/sys/class/android_usb/android0/usb_op").parse().unwrap_or(0)
}

fn adb_enabled() -> bool {
    usb_op() >= 1 && active_usb_functions().iter().any(|f| f == "ffs.adb")
}

fn decode_ucs2_hex(value: &str) -> Option<String> {
    if value.is_empty() || value.len() % 4 != 0 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let units: Vec<u16> = (0..value.len())
        .step_by(4)
        .map(|i| u16::from_str_radix(&value[i..i + 4], 16).ok())
        .collect::<Option<Vec<u16>>>()?;
    Some(String::from_utf16_lossy(&units))
}

fn ids_from(value: &Value) -> Result<Vec<u64>, String> {
    if let Some(arr) = value["ids"].as_array() {
        return Ok(arr.iter().filter_map(Value::as_u64).collect());
    }
    let id = value["id"].clone();
    if let Some(n) = id.as_u64() {
        return Ok(vec![n]);
    }
    if let Some(s) = id.as_str() {
        let ids: Vec<u64> = s
            .split(';')
            .filter_map(|p| p.trim().parse::<u64>().ok())
            .collect();
        if !ids.is_empty() {
            return Ok(ids);
        }
    }
    Err("missing ids".into())
}

// ---- Wi-Fi uplink ---------------------------------------------------------

fn uplink_data() -> Option<Value> {
    match crate::wifi_uplink::get() {
        (200, v) => v.get("data").cloned(),
        _ => None,
    }
}

fn uplink_status() -> Value {
    let Some(d) = uplink_data() else {
        return json!({"mode": "hotspot", "connected": false, "connecting": false,
            "hotspot_2g": "on", "hotspot_5g": "on", "device": "",
            "station": {"signal": 0, "freq": 0, "sta_ssid": ""}});
    };
    let enabled = d["enabled"].as_bool().unwrap_or(false);
    let state = d["state"].as_str().unwrap_or("off");
    let connected = d["online"].as_bool().unwrap_or(false) || state == "online";
    let connecting = matches!(state, "connecting" | "obtaining_ip" | "checking" | "logging_in");
    json!({
        "mode": if enabled { "repeater" } else { "hotspot" },
        "connected": connected,
        "connecting": connecting,
        "hotspot_2g": "on",
        "hotspot_5g": "on",
        "device": "",
        "station": {
            "signal": d["signal"],
            "freq": d["frequency"],
            "sta_ssid": d["ssid"],
        },
        "state": state,
        "revision": d["revision"],
    })
}

fn scan_networks() -> Result<Value, String> {
    match crate::wifi_uplink::scan() {
        (200, v) => {
            let list = v["data"]["networks"].as_array().cloned().unwrap_or_default();
            let out: Vec<Value> = list.iter().filter_map(|n| {
                let ssid = n["ssid"].as_str()?.to_string();
                Some(json!({
                    "ssid": ssid,
                    "signal": n["signal"],
                    "security": n["security"],
                    "freq": n["frequency"],
                }))
            }).collect();
            Ok(json!({"networks": out}))
        }
        (_, v) => Err(v["error"].as_str().unwrap_or("scan failed").to_string()),
    }
}

fn wan_update(mode: &str, ssid: Option<&str>, psk: Option<&str>) -> Result<Value, String> {
    let d = uplink_data().ok_or("cannot read the Wi-Fi uplink settings")?;
    let revision = d["revision"].as_u64().unwrap_or(0);
    let mut networks: Vec<Value> = d["networks"].as_array().cloned().unwrap_or_default()
        .into_iter()
        .map(|n| json!({
            "id": n["id"],
            "ssid": n["ssid"],
            "security": n["security"],
            "hidden": n["hidden"],
        }))
        .collect();
    if let Some(ssid) = ssid.filter(|s| !s.is_empty()) {
        networks.retain(|n| n["ssid"].as_str() != Some(ssid));
        let security = if psk.unwrap_or("").is_empty() { "open" } else { "wpa2" };
        networks.insert(0, json!({
            "ssid": ssid,
            "security": security,
            "password": psk.unwrap_or(""),
            "hidden": false,
        }));
    }
    let payload = json!({
        "expected_revision": revision,
        "enabled": mode != "hotspot",
        "networks": networks,
    });
    match crate::wifi_uplink::update(payload.to_string().as_bytes()) {
        (200, _) | (202, _) => Ok(uplink_status()),
        (_, v) => Err(v["error"].as_str().unwrap_or("Wi-Fi uplink update failed").to_string()),
    }
}

// ---- routes ---------------------------------------------------------------

pub fn route(method: &Method, path: &str, state: &AppState, body: &[u8]) -> Option<(u16, Value)> {
    if let Some(r) = crate::openu60_routes::route(method, path, state, body) {
        return Some(r);
    }
    let r = match (method, path) {
        // ---- screen / web status ----
        (&Method::Get, "/api/battery") => match crate::system::read_battery() {
            Some(b) => ok(json!(b)),
            None => bad(503, "battery info not available"),
        },
        (&Method::Get, "/api/network/signal") => {
            match ubus::call("zte_nwinfo_api", "nwinfo_get_netinfo", Some("{}")) {
                Ok(v) => ok(v),
                Err(e) => bad(503, e),
            }
        }
        (&Method::Get, "/api/network/speed") => ok(json!(state.speed.sample())),
        (&Method::Get, "/api/network/traffic") => ok(json!(crate::system::read_network_traffic())),
        (&Method::Get, "/api/data-usage") => {
            let (_, v) = crate::handlers::dashboard(state);
            ok(v["data"]["data_usage"].clone())
        }
        (&Method::Get, "/api/device/system") => ok(json!(crate::system::read_device_info())),
        (&Method::Get, "/api/device/thermal") => {
            let (_, v) = crate::device_ext::device_thermal_all(state);
            let sensors = v["data"].clone();
            let cpu = sensors.as_object().map(|m| {
                m.iter().filter(|(k, _)| k.starts_with("cpu_"))
                    .filter_map(|(_, v)| v.as_f64()).fold(0.0, f64::max)
            }).unwrap_or(0.0);
            ok(json!({"cpuss_temp": cpu, "sensors": sensors}))
        }
        (&Method::Get, "/api/system/time") => crate::openu60_clock::get(),
        (&Method::Put, "/api/system/time") => crate::openu60_clock::set(body),
        (&Method::Get, "/api/system/timezones") => crate::openu60_clock::zones(),

        // ---- SMS ----
        (&Method::Get, "/api/sms/capacity") => {
            match ubus::call("zwrt_wms", "zwrt_wms_get_wms_capacity", Some("{}")) {
                Ok(v) => ok(v),
                Err(e) => bad(503, e),
            }
        }
        (&Method::Post, "/api/sms/list") => {
            let v = body_json(body).unwrap_or_else(|_| json!({}));
            let page = v["page"].as_u64().unwrap_or(0).min(u16::MAX as u64) as u16;
            let per = v["data_per_page"].as_u64().or_else(|| v["per_page"].as_u64())
                .unwrap_or(500).clamp(1, 500) as u16;
            crate::sms::sms_list(state, json!({"page": page, "per_page": per}).to_string().as_bytes())
        }
        (&Method::Post, "/api/sms/send") => {
            let Ok(v) = body_json(body) else { return Some(bad(400, "invalid JSON")); };
            let number = v["number"].as_str().unwrap_or("").to_string();
            let text = v["message_body"].as_str().and_then(decode_ucs2_hex)
                .or_else(|| v["message"].as_str().map(str::to_string));
            let Some(text) = text else { return Some(bad(400, "missing message")) };
            crate::sms::sms_send(state, json!({"number": number, "message": text}).to_string().as_bytes())
        }
        (&Method::Post, "/api/sms/delete") => {
            let Ok(v) = body_json(body) else { return Some(bad(400, "invalid JSON")); };
            match ids_from(&v) {
                Ok(ids) => crate::sms::sms_delete(state, json!({"ids": ids}).to_string().as_bytes()),
                Err(e) => bad(400, e),
            }
        }
        (&Method::Post, "/api/sms/read") => {
            let Ok(v) = body_json(body) else { return Some(bad(400, "invalid JSON")); };
            match ids_from(&v) {
                Ok(ids) => crate::sms::sms_mark_read(state, json!({"ids": ids}).to_string().as_bytes()),
                Err(e) => bad(400, e),
            }
        }

        // ---- Wi-Fi guest ----
        (&Method::Get, "/api/wifi/guest") => {
            let g = |k: &str| ubus::uci_get(&format!("wireless.guest_2g.{k}")).unwrap_or_default();
            ok(json!({
                "disabled_2g": g("disabled"),
                "disabled_5g": ubus::uci_get("wireless.guest_5g.disabled").unwrap_or_default(),
                "ssid": g("ssid"),
                "key": g("key"),
                "encryption": g("encryption"),
                "hidden": g("hidden"),
                "isolate": g("isolate"),
                "guest_active_time": g("guest_active_time"),
            }))
        }
        (&Method::Put, "/api/wifi/guest") => {
            let Ok(v) = body_json(body) else { return Some(bad(400, "invalid JSON")); };
            let set = |key: &str, val: &str| -> Result<(), String> {
                ubus::uci_set_no_commit(key, val).map_err(|e| format!("{key}: {e}"))
            };
            let map = |v: &Value, k: &str| v[k].as_str().map(str::to_string)
                .or_else(|| v[k].as_bool().map(|b| if b { "1".into() } else { "0".into() }));
            let result = (|| -> Result<(), String> {
                if let Some(x) = map(&v, "guest_disabled") {
                    set("wireless.guest_2g.disabled", &x)?;
                    set("wireless.guest_5g.disabled", &x)?;
                }
                if let Some(x) = map(&v, "guest_ssid") {
                    set("wireless.guest_2g.ssid", &x)?;
                    set("wireless.guest_5g.ssid", &x)?;
                }
                if let Some(x) = map(&v, "guest_key") {
                    set("wireless.guest_2g.key", &x)?;
                    set("wireless.guest_5g.key", &x)?;
                }
                if let Some(x) = map(&v, "guest_encryption") {
                    set("wireless.guest_2g.encryption", &x)?;
                    set("wireless.guest_5g.encryption", &x)?;
                }
                if let Some(x) = map(&v, "guest_hidden") {
                    set("wireless.guest_2g.hidden", &x)?;
                    set("wireless.guest_5g.hidden", &x)?;
                }
                if let Some(x) = map(&v, "guest_isolate") {
                    set("wireless.guest_2g.isolate", &x)?;
                    set("wireless.guest_5g.isolate", &x)?;
                }
                if let Some(x) = map(&v, "guest_active_time") {
                    set("wireless.guest_2g.guest_active_time", &x)?;
                    set("wireless.guest_5g.guest_active_time", &x)?;
                }
                ubus::uci_commit("wireless")?;
                Ok(())
            })();
            match result {
                Ok(()) => {
                    let _ = ubus::call("zwrt_wlan", "reload", Some("{}"));
                    ok(json!({"saved": true}))
                }
                Err(e) => bad(500, e),
            }
        }

        // ---- Wi-Fi uplink (OpenU60 API -> OpenUI uplink) ----
        (&Method::Get, "/api/wifi/wan/status") => ok(uplink_status()),
        (&Method::Post, "/api/wifi/wan/scan") => match scan_networks() {
            Ok(v) => { *SCAN.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), v.clone())); ok(v) }
            Err(e) => bad(503, e),
        },
        (&Method::Get, "/api/wifi/wan/scan") => {
            let cached = SCAN.lock().unwrap_or_else(|e| e.into_inner()).clone();
            match cached {
                Some((at, v)) if at.elapsed() < Duration::from_secs(10) => ok(v),
                _ => match scan_networks() { Ok(v) => ok(v), Err(e) => bad(503, e) },
            }
        }
        (&Method::Put, "/api/wifi/wan/mode") => {
            let Ok(v) = body_json(body) else { return Some(bad(400, "invalid JSON")); };
            let mode = v["mode"].as_str().unwrap_or("hotspot");
            match wan_update(mode, v["ssid"].as_str(), v["psk"].as_str()) {
                Ok(s) => ok(s),
                Err(e) => bad(409, e),
            }
        }
        (&Method::Post, "/api/wifi/wan/connect") => {
            let Ok(v) = body_json(body) else { return Some(bad(400, "invalid JSON")); };
            match wan_update("repeater", v["ssid"].as_str(), v["psk"].as_str()) {
                Ok(s) => ok(s),
                Err(e) => bad(409, e),
            }
        }
        (&Method::Post, "/api/wifi/wan/disconnect") => {
            match wan_update("hotspot", None, None) {
                Ok(s) => ok(s),
                Err(e) => bad(409, e),
            }
        }

        // ---- USB mode (OpenU60 names -> B31 reality) ----
        (&Method::Put, "/api/usb/mode") => {
            let Ok(v) = body_json(body) else { return Some(bad(400, "invalid JSON")); };
            let mode = v["mode"].as_str().unwrap_or("");
            if cn_firmware() {
                match mode {
                    "user" => match usb_active_mode() {
                        Some("rndis") => ok(json!({"mode": "rndis", "changed": false})),
                        Some(other) => bad(501, format!("B31 currently uses {other}; configfs switching is not enabled")),
                        None => bad(503, "cannot read the USB composition"),
                    },
                    "debug" => {
                        if adb_enabled() {
                            ok(json!({"mode": "debug", "changed": false, "adb": true}))
                        } else {
                            bad(501, "B31: ADB is enabled by the usb_op line in rc.local; change it there and reboot")
                        }
                    }
                    "charging" => bad(501, "B31: charging-only USB composition is not supported"),
                    _ => bad(400, "unsupported USB mode"),
                }
            } else {
                match mode {
                    "user" => crate::usb::usb_mode_set(state, json!({"mode": "rndis"}).to_string().as_bytes()),
                    _ => crate::usb::usb_mode_set(state, body),
                }
            }
        }

        _ => return None,
    };
    Some(r)
}

static SCAN: Mutex<Option<(Instant, Value)>> = Mutex::new(None);