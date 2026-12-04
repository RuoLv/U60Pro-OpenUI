//! Runs what a tap asked for against zte-agent, off the UI thread, then asks the data
//! thread to refresh at once and shows the outcome as a toast.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::{json, Value};

use crate::data::{Api, REFRESH};
use crate::model::Status;
use crate::pages::Action;

fn toast(status: &Arc<Mutex<Status>>, text: impl Into<String>) {
    status.lock().unwrap().toast = Some((text.into(), Instant::now()));
}

fn result(v: Option<Value>, ok: &str, fail: &str) -> String {
    match v {
        Some(_) => ok.to_string(),
        None => fail.to_string(),
    }
}

pub fn run(action: Action, status: Arc<Mutex<Status>>) {
    std::thread::spawn(move || {
        let mut api = Api::new();
        let snapshot = status.lock().unwrap().clone();
        let msg = match action {
            Action::MobileData(on) => {
                let r = api.send("PUT", "/api/modem/data", json!({
                    "cid": 1,
                    "connect_mode": 1,
                    "roam_enable": 0,
                    "enable": if on { 1 } else { 0 },
                }));
                match r {
                    Some(_) => { status.lock().unwrap().mobile_data = on; String::new() }
                    None => "移动数据切换失败".to_string(),
                }
            }
            Action::SimSlot(slot) => {
                let r = api.send("POST", "/api/sim/slot", json!({ "slot": slot }));
                match r {
                    Some(_) => format!("正在切换到卡 {slot}，等网络重新注册"),
                    None => "切换失败".to_string(),
                }
            }
            Action::ResetDay(delta) => {
                let day = (snapshot.reset_day as i32 + delta).clamp(1, 31) as u32;
                let r = api.send("PUT", "/api/data-usage/reset-day", json!({ "reset_day": day }));
                match r {
                    Some(_) => { status.lock().unwrap().reset_day = day as u8; String::new() }
                    None => "设置失败".to_string(),
                }
            }
            Action::DataRoaming(on) => {
                let r = api.send("PUT", "/api/modem/data", json!({
                    "cid": 1,
                    "connect_mode": 1,
                    "roam_enable": if on { 1 } else { 0 },
                    "enable": if snapshot.mobile_data { 1 } else { 0 },
                }));
                match r {
                    Some(_) => { status.lock().unwrap().data_roaming = on; String::new() }
                    None => "设置失败".to_string(),
                }
            }
            Action::NetSelect(mode) => {
                let r = api.send("PUT", "/api/modem/network-mode", json!({ "net_select": mode }));
                match r {
                    Some(_) => { status.lock().unwrap().net_select = mode; "网络模式已切换，等调制解调器重新注册".to_string() }
                    None => "切换失败".to_string(),
                }
            }
            Action::ChargeLimitToggle => {
                // "直供电" is the firmware's direct_power_supply_mode, controlled
                // through the manual stop flag. Toggling the limit policy instead
                // only stops charging once the battery reaches the limit, which is
                // why the switch looked like it did nothing at 75%.
                let on = !snapshot.direct_supply;
                let r = api.send("PUT", "/api/device/charge-control", json!({"charging_stopped": on}));
                if r.is_some() { status.lock().unwrap().direct_supply = on; }
                match r {
                    Some(_) => if on { "已打开直供电".to_string() } else { "已关闭直供电".to_string() },
                    None => "设置失败".to_string(),
                }
            }
            Action::ChargeLimit(delta) => {
                let limit = (snapshot.charge_limit as i32 + delta).clamp(50, 100) as u32;
                // Only publish the new limit once the agent confirms it. A local
                // write followed by a failed PUT made the number jump and snap
                // back on the next poll, which read as "the limit does not stick".
                let r = api.send("PUT", "/api/device/charge-control", json!({"charge_limit": limit, "charge_limit_enabled": snapshot.charge_limit_enabled}));
                match r {
                    Some(_) => { status.lock().unwrap().charge_limit = limit; String::new() }
                    None => "设置失败".to_string(),
                }
            }
            Action::PowerbankToggle => {
                let on = !snapshot.powerbank;
                let r = api.send("PUT", "/api/usb/powerbank", json!({"state": if on { 1 } else { 0 }}));
                if r.is_some() { status.lock().unwrap().powerbank = on; }
                result(r, if on { "已打开反向供电" } else { "已关闭反向供电" }, "设置失败")
            }
            Action::UsbPromptClose => {
                status.lock().unwrap().usb_prompt = None;
                String::new()
            }
            Action::UsbMode(mode) => {
                let r = api.send("PUT", "/api/usb/mode", json!({"mode": mode}));
                {
                    let mut st = status.lock().unwrap();
                    st.usb_prompt = None;
                    if r.is_some() { st.usb_mode = mode.clone(); }
                }
                let done = match mode.as_str() {
                    "debug" => "已切到调试模式（ADB），USB 共享网络暂停",
                    "charging" => "已切到仅充电",
                    _ => "已切到网络共享（正常模式）",
                };
                result(r, done, "切换失败")
            }
            Action::SmsMarkRead(ids) => {
                let id = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(";") + ";";
                if api.send("POST", "/api/sms/read", json!({"id": id, "tag": 0})).is_some() {
                    let mut s = status.lock().unwrap();
                    for m in s.sms.iter_mut().filter(|m| ids.contains(&m.id)) {
                        m.unread = false;
                    }
                }
                String::new()
            }
            Action::TzAuto(on) => {
                // Turning automatic off starts from the offset shown now.
                let body = if on {
                    json!({"tz_mode": "auto"})
                } else {
                    json!({"tz_mode": "manual", "zone": crate::clock_label(snapshot.clock.offset_min)})
                };
                let r = api.send("PUT", "/api/system/time", body);
                result(r, if on { "已改成自动时区" } else { "已改成手动时区" }, "设置失败")
            }
            Action::TzStep(step) => {
                let off = (snapshot.clock.offset_min + step).clamp(-12 * 60, 14 * 60);
                status.lock().unwrap().clock.offset_min = off;
                let r = api.send("PUT", "/api/system/time", json!({"tz_mode": "manual", "zone": crate::clock_label(off)}));
                if r.is_none() { "设置失败".to_string() } else { String::new() }
            }
            Action::TimeAutoToggle => {
                let on = !snapshot.clock.time_auto;
                let r = api.send("PUT", "/api/system/time", json!({"time_auto": on}));
                result(r, if on { "已打开自动校时" } else { "已关闭自动校时" }, "设置失败")
            }
            Action::SyncNow => {
                let r = api.send("PUT", "/api/system/time", json!({"sync_now": true}));
                match r {
                    Some(v) if v["last_sync_error"].as_str().map(|e| e.is_empty()).unwrap_or(true) => "时间已校准".to_string(),
                    Some(_) => "校准失败，请检查网络".to_string(),
                    None => "校准失败".to_string(),
                }
            }
            _ => String::new(),
        };
        if !msg.is_empty() {
            toast(&status, msg);
        }
        REFRESH.store(true, Ordering::SeqCst);
    });
}
