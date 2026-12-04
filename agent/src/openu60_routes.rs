//! Additional OpenU60 compatibility routes: cells, router/firewall, device
//! extras, speed test, LAN test, scheduler, SIM/USSD/STK.

use serde_json::{json, Value};
use tiny_http::Method;

use crate::handlers::AppState;

pub fn route(method: &Method, path: &str, state: &AppState, body: &[u8]) -> Option<(u16, Value)> {
    let r = match (method, path) {
        // ---- Cells ----
        (&Method::Post, "/api/cell/lock/nr") => crate::openu60_cell::cell_lock_nr(state, body),
        (&Method::Post, "/api/cell/lock/lte") => crate::openu60_cell::cell_lock_lte(state, body),
        (&Method::Post, "/api/cell/lock/reset") => crate::openu60_cell::cell_lock_reset(state),
        (&Method::Post, "/api/cell/neighbors/scan") => crate::openu60_cell::cell_neighbors_scan(state),
        (&Method::Get, "/api/cell/neighbors/nr") => crate::openu60_cell::cell_neighbors_nr(state),
        (&Method::Get, "/api/cell/neighbors/lte") => crate::openu60_cell::cell_neighbors_lte(state),
        (&Method::Post, "/api/cell/band/nr") => crate::openu60_cell::cell_band_nr(state, body),
        (&Method::Post, "/api/cell/band/lte") => crate::openu60_cell::cell_band_lte(state, body),
        (&Method::Post, "/api/cell/band/reset") => crate::openu60_cell::cell_band_reset(state),
        (&Method::Get, "/api/cell/stc/params") => crate::openu60_cell::cell_stc_params_get(state),
        (&Method::Put, "/api/cell/stc/params") => crate::openu60_cell::cell_stc_params_set(state, body),
        (&Method::Get, "/api/cell/stc/status") => crate::openu60_cell::cell_stc_status(state),
        (&Method::Post, "/api/cell/stc/enable") => crate::openu60_cell::cell_stc_enable(state),
        (&Method::Post, "/api/cell/stc/disable") => crate::openu60_cell::cell_stc_disable(state),
        (&Method::Post, "/api/cell/stc/reset") => crate::openu60_cell::cell_stc_reset(state),
        (&Method::Post, "/api/cell/signal-detect/start") => crate::openu60_cell::cell_signal_detect_start(state),
        (&Method::Post, "/api/cell/signal-detect/stop") => crate::openu60_cell::cell_signal_detect_stop(state),
        (&Method::Get, "/api/cell/signal-detect/results") => crate::openu60_cell::cell_signal_detect_results(state),
        (&Method::Get, "/api/cell/signal-detect/progress") => crate::openu60_cell::cell_signal_detect_progress(state),

        // ---- Router / firewall / APN ----
        (&Method::Get, "/api/router/dns") => crate::openu60_router::router_dns_get(state),
        (&Method::Put, "/api/router/dns") => crate::openu60_router::router_dns_set(state, body),
        (&Method::Get, "/api/router/lan") => crate::openu60_router::router_lan_get(state),
        (&Method::Put, "/api/router/lan") => crate::openu60_router::router_lan_set(state, body),
        (&Method::Get, "/api/router/firewall") => crate::openu60_router::router_firewall_get(state),
        (&Method::Put, "/api/router/firewall/switch") => crate::openu60_router::router_firewall_switch_set(state, body),
        (&Method::Put, "/api/router/firewall/level") => crate::openu60_router::router_firewall_level_set(state, body),
        (&Method::Put, "/api/router/firewall/nat") => crate::openu60_router::router_firewall_nat_set(state, body),
        (&Method::Put, "/api/router/firewall/dmz") => crate::openu60_router::router_firewall_dmz_set(state, body),
        (&Method::Get, "/api/router/firewall/upnp") => crate::openu60_router::router_firewall_upnp_get(state),
        (&Method::Put, "/api/router/firewall/upnp") => crate::openu60_router::router_firewall_upnp_set(state, body),
        (&Method::Get, "/api/router/firewall/port-forward") => crate::openu60_router::router_firewall_port_forward_get(state),
        (&Method::Post, "/api/router/firewall/port-forward") => crate::openu60_router::router_firewall_port_forward_set(state, body),
        (&Method::Put, "/api/router/firewall/port-forward/switch") => crate::openu60_router::router_firewall_port_forward_switch(state, body),
        (&Method::Get, "/api/router/firewall/filter-rules") => crate::openu60_router::router_firewall_filter_rules(state),
        (&Method::Get, "/api/router/vpn") => crate::openu60_router::router_vpn_get(state),
        (&Method::Put, "/api/router/vpn") => crate::openu60_router::router_vpn_set(state, body),
        (&Method::Get, "/api/router/qos") => crate::openu60_router::router_qos_get(state),
        (&Method::Put, "/api/router/qos") => crate::openu60_router::router_qos_set(state, body),
        (&Method::Get, "/api/router/domain-filter") => crate::openu60_router::router_domain_filter_get(state),
        (&Method::Put, "/api/router/domain-filter") => crate::openu60_router::router_domain_filter_set(state, body),
        (&Method::Get, "/api/router/apn/mode") => crate::openu60_router::router_apn_mode_get(state),
        (&Method::Put, "/api/router/apn/mode") => crate::openu60_router::router_apn_mode_set(state, body),
        (&Method::Get, "/api/router/apn/profiles") => crate::openu60_router::router_apn_profiles_get(state),
        (&Method::Post, "/api/router/apn/profiles") => crate::openu60_router::router_apn_profiles_add(state, body),
        (&Method::Put, "/api/router/apn/profiles") => crate::openu60_router::router_apn_profiles_modify(state, body),
        (&Method::Get, "/api/router/apn/auto-profiles") => crate::openu60_router::router_apn_auto_profiles(state),
        (&Method::Post, "/api/router/apn/profiles/delete") => crate::openu60_router::router_apn_profiles_delete(state, body),
        (&Method::Post, "/api/router/apn/profiles/activate") => crate::openu60_router::router_apn_profiles_activate(state, body),

        // ---- Device extras ----
        (&Method::Post, "/api/device/factory-reset") => crate::openu60_device::device_factory_reset(state),
        (&Method::Post, "/api/device/power-save") => crate::openu60_device::device_power_save_get(state, body),
        (&Method::Put, "/api/device/power-save") => crate::openu60_device::device_power_save_set(state, body),
        (&Method::Get, "/api/device/fast-boot") => crate::openu60_device::device_fast_boot_get(state),
        (&Method::Put, "/api/device/fast-boot") => crate::openu60_device::device_fast_boot_set(state, body),
        (&Method::Get, "/api/device/auto-sleep") => crate::openu60_device::device_auto_sleep_get(state),
        (&Method::Put, "/api/device/auto-sleep") => crate::openu60_device::device_auto_sleep_set(state, body),

        // ---- Speed test / LAN / scheduler ----
        (&Method::Get, "/api/speedtest/servers") => crate::openu60_speedtest::servers(state),
        (&Method::Post, "/api/speedtest/start") => crate::openu60_speedtest::start(state, body),
        (&Method::Get, "/api/speedtest/progress") => crate::openu60_speedtest::progress(state),
        (&Method::Post, "/api/speedtest/stop") => crate::openu60_speedtest::stop(state, body),
        (&Method::Get, "/api/lan/ping") => crate::openu60_lan::ping(),
        (&Method::Get, "/api/scheduler/jobs") => crate::openu60_scheduler::jobs_list(state),
        (&Method::Post, "/api/scheduler/jobs") => crate::openu60_scheduler::jobs_create(state, body),
        (&Method::Put, "/api/scheduler/jobs") => crate::openu60_scheduler::jobs_update(state, body),
        (&Method::Delete, "/api/scheduler/jobs") => crate::openu60_scheduler::jobs_delete(state, body),
        (&Method::Put, "/api/scheduler/jobs/toggle") => crate::openu60_scheduler::jobs_toggle(state, body),

        // ---- SIM / USSD / STK ----
        (&Method::Get, "/api/sim/info") => crate::openu60_sim::sim_info(state),
        (&Method::Get, "/api/sim/imei") => crate::openu60_sim::sim_imei(state),
        (&Method::Get, "/api/sim/slot") => crate::openu60_sim::sim_slot(state),
        (&Method::Post, "/api/sim/slot") => crate::openu60_sim::sim_slot_switch(state, body),
        (&Method::Post, "/api/sim/pin/verify") => crate::openu60_sim::sim_pin_verify(state, body),
        (&Method::Post, "/api/sim/pin/change") => crate::openu60_sim::sim_pin_change(state, body),
        (&Method::Post, "/api/sim/pin/mode") => crate::openu60_sim::sim_pin_mode(state, body),
        (&Method::Post, "/api/sim/unlock") => crate::openu60_sim::sim_unlock(state, body),
        (&Method::Get, "/api/sim/lock-trials") => crate::openu60_sim::sim_lock_trials(state),
        (&Method::Post, "/api/ussd/send") => crate::openu60_telephony::ussd_send(state, body),
        (&Method::Post, "/api/ussd/respond") => crate::openu60_telephony::ussd_respond(state, body),
        (&Method::Post, "/api/ussd/cancel") => crate::openu60_telephony::ussd_cancel(state),
        (&Method::Get, "/api/stk/menu") => crate::openu60_telephony::stk_menu(state),
        (&Method::Post, "/api/stk/select") => crate::openu60_telephony::stk_select(state, body),
        (&Method::Get, "/api/stk/session") => state.stk.request("status", &[]),
        (&Method::Post, "/api/stk/respond") => state.stk.request("respond", body),
        (&Method::Post, "/api/stk/cancel") => state.stk.request("cancel", body),
        (&Method::Post, "/api/stk/back") => state.stk.request("back", body),


        // ---- DoH ----
        (&Method::Get, "/api/doh/status") => (200, json!({"ok": true, "data": state.doh.status()})),
        (&Method::Put, "/api/doh/config") => match state.doh.update_config(body) {
            Ok(()) => (200, json!({"ok": true})),
            Err(e) => (400, json!({"ok": false, "error": e})),
        },
        (&Method::Post, "/api/doh/enable") => {
            if let Err(e) = state.doh.start() {
                (500, json!({"ok": false, "error": e}))
            } else {
                let _ = std::fs::write("/tmp/dnsmasq.d/doh.conf", "server=127.0.0.1#5353
no-resolv
");
                let _ = std::process::Command::new("sh").args(["-c", "/etc/init.d/dnsmasq restart"]).output();
                state.doh.set_enabled(true);
                (200, json!({"ok": true, "data": {"status": "enabled"}}))
            }
        },
        (&Method::Post, "/api/doh/disable") => {
            state.doh.stop();
            crate::server::dnsmasq_restore_defaults();
            state.doh.set_enabled(false);
            (200, json!({"ok": true, "data": {"status": "disabled"}}))
        },
        (&Method::Get, "/api/doh/cache") => (200, json!({"ok": true, "data": state.doh.cache_entries()})),
        (&Method::Post, "/api/doh/cache/clear") => {
            state.doh.clear_cache();
            (200, json!({"ok": true}))
        },

        // ---- SMS forwarding ----
        (&Method::Get, "/api/sms/forward/config") => crate::openu60_sms_forward::config_get(state),
        (&Method::Put, "/api/sms/forward/config") => crate::openu60_sms_forward::config_set(state, body),
        (&Method::Post, "/api/sms/forward/rules") => crate::openu60_sms_forward::rules_create(state, body),
        (&Method::Put, "/api/sms/forward/rules") => crate::openu60_sms_forward::rules_update(state, body),
        (&Method::Delete, "/api/sms/forward/rules") => crate::openu60_sms_forward::rules_delete(state, body),
        (&Method::Put, "/api/sms/forward/rules/toggle") => crate::openu60_sms_forward::rules_toggle(state, body),
        (&Method::Post, "/api/sms/forward/test") => crate::openu60_sms_forward::test_forward(state, body),
        (&Method::Get, "/api/sms/forward/log") => crate::openu60_sms_forward::log_get(state),
        (&Method::Post, "/api/sms/forward/log/clear") => crate::openu60_sms_forward::log_clear(state),
        (&Method::Post, "/api/sms/forward/retry") => crate::openu60_sms_forward::retry_forward(state, body),


        // ---- Modem / mobile network ----
        (&Method::Get, "/api/modem/data") => crate::openu60_modem::modem_data_get(state),
        (&Method::Put, "/api/modem/data") => crate::openu60_modem::modem_data_set(state, body),
        (&Method::Post, "/api/modem/online") => crate::openu60_modem::modem_online_user(state),
        (&Method::Post, "/api/modem/airplane") => crate::openu60_modem::modem_airplane(state, body),
        (&Method::Put, "/api/modem/network-mode") => crate::openu60_modem::modem_network_mode_set(state, body),
        (&Method::Post, "/api/modem/scan") => crate::openu60_modem::modem_scan(state),
        (&Method::Get, "/api/modem/scan/status") => crate::openu60_modem::modem_scan_status(state),
        (&Method::Get, "/api/modem/scan/results") => crate::openu60_modem::modem_scan_results(state),
        (&Method::Post, "/api/modem/register") => crate::openu60_modem::modem_register(state, body),
        (&Method::Get, "/api/modem/register/result") => crate::openu60_modem::modem_register_result(state),
        (&Method::Get, "/api/modem/status") => {
            match crate::ubus::uci_get("zte_nwinfo.sys_info.operate_mode") {
                Ok(mode) => (200, json!({"ok": true, "data": {"operate_mode": mode}})),
                Err(e) => (503, json!({"ok": false, "error": e})),
            }
        },
        (&Method::Get, "/api/network/wan") => {
            match crate::ubus::call("network.interface.zte_wan", "status", Some("{}")) {
                Ok(v) => (200, json!({"ok": true, "data": v})),
                Err(e) => (503, json!({"ok": false, "error": e})),
            }
        },
        (&Method::Get, "/api/network/wan6") => {
            match crate::ubus::call("network.interface.zte_wan6", "status", Some("{}")) {
                Ok(v) => (200, json!({"ok": true, "data": v})),
                Err(e) => (503, json!({"ok": false, "error": e})),
            }
        },
        (&Method::Get, "/api/network/lan-status") => {
            match crate::ubus::call("network.interface.lan", "status", Some("{}")) {
                Ok(v) => (200, json!({"ok": true, "data": v})),
                Err(e) => (503, json!({"ok": false, "error": e})),
            }
        },

        _ => return None,
    };
    Some(r)
}