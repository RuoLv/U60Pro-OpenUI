//! OpenU60 router agent — touchscreen UI, Wi-Fi uplink, and the diagnostic tools
//! in the web panel (speed test, LAN test, process list, AT terminal, scheduler,
//! SIM/cell/router settings, OTA update).
//!
//! SMS, MMS, calls, push, remote tunnels, Tailscale, Mihomo, ad blocking and
//! eSIM remain out of this build.

mod at_cmd;
mod at_terminal;
mod auth;
mod bearer;
mod cache;
mod cell;
mod charge_policy;
mod clock;
mod device_ext;
mod doh;
mod event_bus;
mod handlers;
mod lan_test;
mod modem_ext;
mod network_ext;
mod router;
mod scheduler;
mod screen_api;
mod screen_watch;
mod server;
mod sim;
mod sms;
mod sms_crypto;
mod sms_forward;
mod sms_store;
mod speedtest;
mod stk;
mod system;
mod telephony;
mod ubus;
mod update;
mod usb;
mod wifi;
mod wifi_wan;

use std::sync::Arc;

use event_bus::EventBus;
use handlers::AppState;

const DEFAULT_BIND: &str = "0.0.0.0:9090";
// Long polls are gone; four workers are enough for the screen and a browser.
const DEFAULT_THREADS: usize = 4;

fn main() {
    // Support: ask every update source and print what each one answers.
    if std::env::args().nth(1).as_deref() == Some("update-check") {
        update::print_check();
        return;
    }
    let bind = std::env::var("ZTE_AGENT_BIND").unwrap_or_else(|_| DEFAULT_BIND.to_string());
    let threads: usize = std::env::var("ZTE_AGENT_THREADS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_THREADS);

    let state = Arc::new(AppState::new());

    // Set password from environment if provided.
    if let Ok(pw) = std::env::var("ZTE_AGENT_PASSWORD") {
        state.auth.set_password(&pw);
    }
    // On-device clients (the touchscreen UI) read this to reach the API over loopback.
    state.auth.publish_local_token();

    // Event bus: one `ubus listen` process dispatches to subscribers.
    let event_bus = EventBus::new();
    let charger_rx = event_bus.subscribe("BSP_CHARGER_EVENT");
    let cache_events = cache::EVENTS
        .iter()
        .map(|&name| (name, event_bus.subscribe(name)))
        .collect();
    // The firmware restarts Wi-Fi on every wake from sleep, which re-runs the
    // zte_post_wifi.sh script that can spin forever; check 150 s after each.
    let power_rx = event_bus.subscribe("zwrt_device_power_state_event");
    let sms_rx = event_bus.subscribe("zwrt_wms_status_event");
    let service_rx = event_bus.subscribe("zwrt_servicestatus");
    let wan_status_rx = event_bus.subscribe("router_event_wan_connect_status");
    event_bus.start();

    system::spawn_named("wifi-power-watch", move || {
        for event in power_rx.iter() {
            if event["action"].as_str() == Some("mode_power_on") {
                system::arm_post_wifi_watchdog(std::time::Duration::from_secs(150));
            }
        }
    });

    Arc::clone(&state.cache).start_event_invalidation(cache_events);

    state
        .charge_limit
        .start(charger_rx, Arc::clone(&state.cache));
    state.doh.auto_start();
    state.sms_forward.start(sms_rx, service_rx, wan_status_rx);
    sms_store::start();
    state.scheduler.start(Arc::clone(&state));
    clock::start();
    update::start();
    screen_watch::start();
    wifi_wan::start_guard();

    // Firmware bug guard: zte_post_wifi.sh can spin forever after any Wi-Fi
    // reconfiguration (see system::kill_stuck_post_wifi); sweep every 5 min.
    system::start_post_wifi_watchdog();

    server::start(&bind, threads, state);
}
