use serde_json::{json, Value};

use crate::handlers::AppState;
use crate::ubus;

pub fn sim_info(state: &AppState) -> (u16, Value) {
    let fetch = || ubus::call("zwrt_zte_mdm.api", "get_sim_info", Some("{}"));
    match fetch() {
        Ok(mut data) => {
            fill_plain_identities(state, &mut data);
            (200, json!({"ok": true, "data": data}))
        }
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

/// This firmware returns `sim_imsi` and `msisdn` encrypted for its own web page. Replace
/// anything that is not a plain number with what the modem reports over AT.
fn fill_plain_identities(state: &AppState, data: &mut Value) {
    let plain = |v: &Value| {
        v.as_str()
            .map(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '+'))
            .unwrap_or(false)
    };
    let Some(obj) = data.as_object_mut() else { return };
    if !obj.get("sim_imsi").map(plain).unwrap_or(false) {
        let imsi = crate::at_cmd::send(&state.at_port, "AT+CIMI", 2)
            .ok()
            .and_then(|r| r.lines().map(str::trim).find(|l| l.len() >= 6 && l.chars().all(|c| c.is_ascii_digit())).map(String::from))
            .unwrap_or_default();
        obj.insert("sim_imsi".into(), Value::String(imsi));
    }
    if !obj.get("msisdn").map(plain).unwrap_or(false) {
        // +CNUM: "","+8613800000000",145
        let number = crate::at_cmd::send(&state.at_port, "AT+CNUM", 2)
            .ok()
            .and_then(|r| {
                r.lines()
                    .find_map(|l| l.strip_prefix("+CNUM:"))
                    .and_then(|rest| rest.split(',').nth(1))
                    .map(|n| n.trim().trim_matches('"').to_string())
            })
            .unwrap_or_default();
        obj.insert("msisdn".into(), Value::String(number));
    }
}

/// PIN/PUK/lock operations change `get_sim_info` (state, remaining tries)
/// and the modem re-registers afterwards; drop the entry and keep reads
/// near-fresh for the settle window. Applied on failure too: a wrong PIN
/// still decrements the counter.
fn settle_sim_info(_state: &AppState) {}

pub fn sim_imei(_state: &AppState) -> (u16, Value) {
    match ubus::call("zwrt_zte_mdm.api", "get_imei", Some("{}")) {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

pub fn sim_pin_verify(state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let result = ubus::call(
        "zwrt_zte_mdm.api",
        "sim_verify_pin_puk",
        Some(&parsed.to_string()),
    );
    settle_sim_info(state);
    match result {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

pub fn sim_pin_change(state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let result = ubus::call(
        "zwrt_zte_mdm.api",
        "sim_change_pin",
        Some(&parsed.to_string()),
    );
    settle_sim_info(state);
    match result {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

pub fn sim_pin_mode(state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let result = ubus::call(
        "zwrt_zte_mdm.api",
        "sim_change_pin_mode",
        Some(&parsed.to_string()),
    );
    settle_sim_info(state);
    match result {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

pub fn sim_unlock(state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let result = ubus::call(
        "zwrt_zte_mdm.api",
        "set_simlock_nck",
        Some(&parsed.to_string()),
    );
    settle_sim_info(state);
    match result {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

pub fn sim_lock_trials(_state: &AppState) -> (u16, Value) {
    match ubus::call("zwrt_zte_mdm.api", "get_simlock_available_trials", Some("{}")) {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(e) => (503, json!({"ok": false, "error": e})),
    }
}

/// Per-slot view for the UI: which slot is active, and each slot's carrier and
/// readiness. The firmware names the pull-out tray's fields without a suffix and
/// the built-in eSIM's with `sim2_`.
pub fn sim_slot(state: &AppState) -> (u16, Value) {
    let fetch = || ubus::call("zwrt_zte_mdm.api", "get_sim_info", Some("{}"));
    let Ok(d) = fetch() else {
        return (503, json!({"ok": false, "error": "cannot read SIM info"}));
    };
    let s = |k: &str| d.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let current: u8 = s("current_sim_slot").parse().unwrap_or(0);
    let dual = s("support_dual_sim") == "1";
    let _ = state;
    (
        200,
        json!({
            "ok": true,
            "data": {
                "supported": dual,
                "current": current,
                "slots": [
                    {
                        "id": 1,
                        "kind": "tray",
                        "ready": s("sim_states") == "sim ready",
                        "carrier": s("Operator"),
                        "iccid": s("sim_iccid"),
                        "provisioned": s("sim1_provision_state") == "1",
                    },
                    {
                        "id": 2,
                        "kind": "builtin",
                        "ready": s("sim2_states") == "sim ready",
                        "carrier": s("Operator2"),
                        "iccid": s("sim2_iccid"),
                        "provisioned": s("sim2_provision_state") == "1",
                    },
                ],
            }
        }),
    )
}

/// POST /api/sim/slot — `{slot: 1|2}`. The firmware's own sequence is to activate
/// the target and then deactivate the source; `sim_switch_slot` alone does nothing.
/// Returns as soon as the calls are made: the modem needs 10-30 s to re-register.
pub fn sim_slot_switch(state: &AppState, body: &[u8]) -> (u16, Value) {
    let Ok(v) = serde_json::from_slice::<Value>(body) else {
        return (400, json!({"ok": false, "error": "invalid JSON"}));
    };
    let Some(target) = v.get("slot").and_then(|s| s.as_u64()) else {
        return (400, json!({"ok": false, "error": "missing slot"}));
    };
    if !(1..=2).contains(&target) {
        return (400, json!({"ok": false, "error": "slot must be 1 or 2"}));
    }
    // Refuse to switch to an empty slot: the firmware accepts the call and then
    // leaves the modem without service.
    let (_, info) = sim_slot(state);
    let Some(slots) = info["data"]["slots"].as_array() else {
        return (503, json!({"ok": false, "error": "cannot read SIM info"}));
    };
    let target_ready = slots
        .iter()
        .find(|s| s["id"].as_u64() == Some(target))
        .map(|s| s["ready"].as_bool() == Some(true))
        .unwrap_or(false);
    if !target_ready {
        return (409, json!({"ok": false, "error": "that slot has no SIM card"}));
    }
    if info["data"]["current"].as_u64() == Some(target) {
        return (200, json!({"ok": true, "data": {"changed": false, "slot": target}}));
    }

    let base = "zwrt_zte_mdm.api";
    let call = |slot: u64, flag: u64| {
        ubus::call(
            base,
            "zwrt_mdm_change_provision_session",
            Some(&json!({"active_slot": slot, "active_flag": flag}).to_string()),
        )
    };
    if let Err(e) = call(target, 1) {
        return (503, json!({"ok": false, "error": format!("activate slot {target}: {e}")}));
    }
    std::thread::sleep(std::time::Duration::from_secs(2));
    let other = if target == 1 { 2 } else { 1 };
    if let Err(e) = call(other, 0) {
        return (503, json!({"ok": false, "error": format!("deactivate slot {other}: {e}")}));
    }
    (200, json!({"ok": true, "data": {"changed": true, "slot": target}}))
}
