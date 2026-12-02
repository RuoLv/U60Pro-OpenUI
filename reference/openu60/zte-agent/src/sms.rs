use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use serde_json::{json, Value};

use crate::handlers::AppState;
use crate::ubus;

const SMS_DB_PATH: &str = "/etc_rw/ztembb/ztesms/sms_db/sms.db";

pub fn sms_list(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let mut data = match ubus::call("zwrt_wms", "zte_libwms_get_sms_data", Some(&parsed.to_string())) {
        Ok(data) => data,
        Err(e) => return (503, json!({"ok": false, "error": e})),
    };
    // STD firmware encrypts number/content with a session key; a browser login replaces
    // that key, so one re-key + refetch covers the stale-key case.
    if let Err(first) = crate::sms_crypto::decrypt_messages(&mut data) {
        eprintln!("[sms] decrypt failed ({first}); re-keying");
        if let Err(e) = crate::sms_crypto::rekey() {
            return (503, json!({"ok": false, "error": format!("sms key: {e}")}));
        }
        data = match ubus::call("zwrt_wms", "zte_libwms_get_sms_data", Some(&parsed.to_string())) {
            Ok(data) => data,
            Err(e) => return (503, json!({"ok": false, "error": e})),
        };
        if let Err(e) = crate::sms_crypto::decrypt_messages(&mut data) {
            return (503, json!({"ok": false, "error": format!("sms decrypt: {e}")}));
        }
    }
    crate::sms_store::merge_into(&mut data, &parsed);
    (200, json!({"ok": true, "data": data}))
}

pub fn sms_capacity(_state: &AppState) -> (u16, Value) {
    match ubus::call("zwrt_wms", "zwrt_wms_get_wms_capacity", Some("{}")) {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

pub fn sms_send(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    match send_request(parsed) {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(SendError::BadNumber) => (400, json!({"ok": false, "error": "invalid phone number"})),
        Err(SendError::Firmware(e)) => (503, json!({"ok": false, "error": e})),
    }
}

pub(crate) enum SendError {
    BadNumber,
    Firmware(String),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SendError::BadNumber => f.write_str("invalid phone number"),
            SendError::Firmware(e) => f.write_str(e),
        }
    }
}

/// The firmware rejects anything but digits and a leading "+" ("Invalid argument"); numbers
/// picked from Contacts carry spaces, dashes, brackets and invisible direction marks.
/// Several recipients are separated by ";". None when no usable number is left.
pub(crate) fn clean_numbers(raw: &str) -> Option<String> {
    let cleaned: Vec<String> = raw
        .split([';', ','])
        .map(|n| {
            let n = n.trim();
            let plus = n.starts_with('+') || n.starts_with('\u{ff0b}');
            let digits: String = n.chars().filter(|c| c.is_ascii_digit()).collect();
            if plus { format!("+{digits}") } else { digits }
        })
        .filter(|n| n.trim_start_matches('+').len() >= 3)
        .collect();
    (!cleaned.is_empty()).then(|| cleaned.join(";"))
}


/// B31/China firmware stores and sends SMS as plain UCS-2 hex, while the
/// overseas STD firmware encrypts fields with a session key. Detect once.
fn plain_sms_firmware() -> bool {
    static PLAIN: OnceLock<bool> = OnceLock::new();
    *PLAIN.get_or_init(|| {
        let v = ubus::uci_get("zwrt_common_info.common_config.integrate_version")
            .unwrap_or_default();
        v.starts_with("CN_ZTE") || v.starts_with("BD_CN")
    })
}

/// Conservative GSM 03.38 subset; anything else is sent as UNICODE.
fn encode_type_for(message: &str) -> &'static str {
    const GSM7: &str = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞ ÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà^{}[~]|€";
    if message.chars().all(|c| GSM7.contains(c)) { "GSM7_default" } else { "UNICODE" }
}

fn is_ucs2_hex(value: &str) -> bool {
    !value.is_empty() && value.len() % 4 == 0 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn command_status(cmd: u8) -> Result<i64, String> {
    let payload = json!({"sms_cmd": cmd}).to_string();
    let r = ubus::call("zwrt_wms", "zwrt_wms_get_cmd_status", Some(&payload))?;
    r["sms_cmd_status_result"]
        .as_i64()
        .or_else(|| r["sms_cmd_status_result"].as_str().and_then(|s| s.parse().ok()))
        .ok_or_else(|| "WMS returned no command status".to_string())
}

/// 3 = success, 2 = failed; poll for up to 10 s like the stock UI.
fn wait_for_command(cmd: u8) -> Result<(), String> {
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(500));
        match command_status(cmd)? {
            3 => return Ok(()),
            2 => return Err(format!("WMS command {cmd} failed")),
            _ => {}
        }
    }
    Err(format!("WMS command {cmd} timed out"))
}

/// Sends one `zte_libwms_send_sms` request the way the firmware wants it: cleaned number(s),
/// then `number` and `message_body` encrypted with a session key registered just before.
/// Every sender in the agent goes through here (the app's messages, SMS forwarding): the
/// firmware refuses a request whose fields are not encrypted with its current key.
pub(crate) fn send_request(mut parsed: Value) -> Result<Value, SendError> {
    if let Some(raw) = parsed["number"].as_str() {
        parsed["number"] = Value::String(clean_numbers(raw).ok_or(SendError::BadNumber)?);
    }

    // China B28+/B31: plain UCS-2 hex, no session-key encryption. The web panel and SMS
    // forwarding already send this shape; fill in the fields they may omit.
    if plain_sms_firmware() {
        if parsed.get("sms_time").and_then(Value::as_str).unwrap_or("").is_empty() {
            parsed["sms_time"] = json!(crate::sms_forward::format_sms_time());
        }
        if parsed.get("id").and_then(Value::as_str).unwrap_or("").is_empty() {
            parsed["id"] = json!("-1");
        }
        let has_type = parsed.get("encode_type").and_then(Value::as_str).map(|s| !s.is_empty()).unwrap_or(false);
        let body = parsed.get("message_body").and_then(Value::as_str).map(str::to_string)
            .or_else(|| parsed.get("message").and_then(Value::as_str).map(str::to_string));
        let Some(body) = body else {
            return Err(SendError::Firmware("missing message_body".into()));
        };
        if !has_type || !is_ucs2_hex(&body) {
            parsed["message_body"] = json!(crate::sms_forward::encode_ucs2_hex(&body));
            parsed["encode_type"] = json!(encode_type_for(&body));
        }
        ubus::call("zwrt_wms", "zte_libwms_send_sms", Some(&parsed.to_string()))
            .map_err(SendError::Firmware)?;
        wait_for_command(4).map_err(SendError::Firmware)?;
        return Ok(json!({"result": "success"}));
    }

    // Overseas STD firmware: register a fresh key and encrypt number/message_body.
    crate::sms_crypto::rekey().map_err(|e| SendError::Firmware(format!("sms key: {e}")))?;
    crate::sms_crypto::encrypt_send_request(&mut parsed).map_err(|e| SendError::Firmware(format!("sms encrypt: {e}")))?;
    ubus::call("zwrt_wms", "zte_libwms_send_sms", Some(&parsed.to_string())).map_err(SendError::Firmware)
}

/// Delete one or more SMS by id.
///
/// Body shape (legacy ZTE format): `{"id": "3681;3682;"}` — semicolon-joined ids with trailing `;`.
///
/// Firmware bug: `zwrt_wms_delete_sms` works for NV-stored messages but silently returns
/// `{"result": 3}` without deleting SIM-stored rows. The daemon's listing reads from
/// `/etc_rw/ztembb/ztesms/sms_db/sms.db`, so we fall back to a direct SQLite DELETE for any
/// id that survived the ubus call.
pub fn sms_delete(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let Some(field) = parsed.get("id").and_then(Value::as_str) else {
        return (400, json!({"ok": false, "error": "'id' must be a string"}));
    };
    delete_ids(field)
}

/// Deletes "id;id;…": archived messages from the archive, the rest from the modem.
pub fn delete_ids(field: &str) -> (u16, Value) {
    let ids = match parse_ids(Some(&json!(field))) {
        Ok(v) if !v.is_empty() => v,
        Ok(_) => return (400, json!({"ok": false, "error": "no ids in 'id' field"})),
        Err(e) => return (400, json!({"ok": false, "error": e})),
    };
    let (archived, ids): (Vec<i64>, Vec<i64>) = ids.into_iter().partition(|&id| crate::sms_store::is_archive_id(id));
    if !archived.is_empty() {
        if let Err(e) = crate::sms_store::delete(&archived) {
            return (503, json!({"ok": false, "error": e}));
        }
        if ids.is_empty() {
            return (200, json!({"ok": true, "deleted_via": "archive"}));
        }
    }
    let field: String = ids.iter().map(|id| format!("{id};")).collect();
    let ubus_result = ubus::call("zwrt_wms", "zwrt_wms_delete_sms", Some(&json!({"id": field}).to_string()));

    let survivors = match db_filter_existing(&ids) {
        Ok(v) => v,
        Err(e) => {
            return match ubus_result {
                Ok(data) => (200, json!({"ok": true, "data": data, "warning": format!("db check skipped: {e}")})),
                Err(ubus_err) => (503, json!({"ok": false, "error": format!("ubus: {ubus_err}; db: {e}")})),
            };
        }
    };

    if survivors.is_empty() {
        return (
            200,
            json!({"ok": true, "data": ubus_result.unwrap_or(Value::Null), "deleted_via": "ubus"}),
        );
    }

    match db_delete_ids(&survivors) {
        Ok(()) => (
            200,
            json!({"ok": true, "deleted_via": "sqlite", "ids": survivors}),
        ),
        Err(e) => (503, json!({"ok": false, "error": format!("sqlite delete failed: {e}")})),
    }
}

/// Parse the legacy ZTE id format (semicolon-joined with trailing `;`).
fn parse_ids(field: Option<&Value>) -> Result<Vec<i64>, String> {
    let raw = field.ok_or_else(|| "missing 'id' field".to_string())?;
    let s = raw.as_str().ok_or_else(|| "'id' must be a string".to_string())?;
    let mut out = Vec::new();
    for part in s.split(';') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let n: i64 = p
            .parse()
            .map_err(|_| format!("invalid id '{p}' (must be integer)"))?;
        out.push(n);
    }
    Ok(out)
}

/// Return the subset of `ids` still present in the WMS sms table.
fn db_filter_existing(ids: &[i64]) -> Result<Vec<i64>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let in_clause = ids
        .iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!("SELECT id FROM sms WHERE id IN ({in_clause});");
    let output = Command::new("/usr/bin/sqlite3")
        .args(["-cmd", ".timeout 2000", "-readonly", SMS_DB_PATH, &sql])
        .output()
        .map_err(|e| format!("spawn sqlite3: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let mut out = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        if let Ok(n) = l.parse::<i64>() {
            out.push(n);
        }
    }
    Ok(out)
}

/// Direct DELETE bypassing the broken ubus path.
fn db_delete_ids(ids: &[i64]) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    let in_clause = ids
        .iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!("DELETE FROM sms WHERE id IN ({in_clause});");
    let output = Command::new("/usr/bin/sqlite3")
        .args(["-cmd", ".timeout 2000", SMS_DB_PATH, &sql])
        .output()
        .map_err(|e| format!("spawn sqlite3: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(())
}

pub fn sms_mark_read(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let mut parsed = parsed;
    // Archived messages are always read; only the modem's own ids go to the firmware.
    if let Some(field) = parsed.get("id").and_then(Value::as_str).map(str::to_string) {
        let kept: String = field
            .split(';')
            .filter(|p| !p.trim().is_empty())
            .filter(|p| !p.trim().parse::<i64>().is_ok_and(crate::sms_store::is_archive_id))
            .map(|p| format!("{};", p.trim()))
            .collect();
        if kept.is_empty() {
            return (200, json!({"ok": true, "data": null}));
        }
        parsed["id"] = json!(kept);
    }
    match ubus::call("zwrt_wms", "zwrt_wms_modify_tag", Some(&parsed.to_string())) {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

#[cfg(test)]
mod send_tests {
    use super::clean_numbers;

    #[test]
    fn numbers_are_reduced_to_what_the_firmware_accepts() {
        assert_eq!(clean_numbers("+86 138-0000 0000").as_deref(), Some("+8613800000000"));
        assert_eq!(clean_numbers("(02) 9000 0000; 10086 ,").as_deref(), Some("0290000000;10086"));
        assert_eq!(clean_numbers("\u{ff0b}8613800000000").as_deref(), Some("+8613800000000"));
        // Direction marks around a number copied from Contacts.
        assert_eq!(clean_numbers("\u{202a}10086\u{202c}").as_deref(), Some("10086"));
        assert_eq!(clean_numbers(""), None);
        assert_eq!(clean_numbers("ab; +1"), None);
    }
}
