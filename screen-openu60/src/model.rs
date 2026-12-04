//! What the screen shows, filled from zte-agent (or mock data in previews).

#[derive(Clone, Default)]
pub struct Status {
    pub hour: u32,
    pub minute: u32,
    pub month: u32,
    pub day: u32,
    pub weekday: u32, // 0 = Sunday
    pub carrier: String,
    pub net_type: String, // "4G", "5G", "无服务"
    pub band: String,     // "B3", "N78"
    pub bandwidth_mhz: f32,
    pub rsrp: f32,
    pub sinr: f32,
    pub bars: u8, // 0..=4
    pub roaming: bool,
    pub down_bps: f64,
    pub up_bps: f64,
    pub down_hist: Vec<f32>,
    pub up_hist: Vec<f32>,
    pub today_bytes: f64,
    pub month_bytes: f64,
    pub total_bytes: f64,
    /// Per-period rx/tx for the traffic page.
    pub day_rx: f64,
    pub day_tx: f64,
    pub month_rx: f64,
    pub month_tx: f64,
    pub total_rx: f64,
    pub total_tx: f64,
    /// The firmware's monthly allowance and the percentage that warns.
    pub limit_bytes: f64,
    pub limit_enabled: bool,
    /// Day of the month the cycle restarts, from the firmware.
    pub reset_day: u8,
    pub clients: u32,
    pub clients_band: String, // "5G" / "2.4G" / "混合"
    pub battery: u8,
    pub charging: bool,
    pub battery_hours: Option<f32>,
    pub memory_pct: f32,
    pub cpu_pct: f32,
    pub temp_c: f32,
    pub unread_sms: u32,
    pub missed: Vec<(String, u64)>,
    /// Messages, newest first (read for the SMS page while the screen is on).
    pub sms: Vec<Sms>,
    pub sms_loaded: bool,
    /// Data received from the router at least once.
    pub live: bool,
    // Charging
    pub battery_temp_c: f32,
    pub battery_watts: f32,
    pub charge_limit_enabled: bool,
    pub charge_limit: u32,
    pub powerbank: bool,
    pub charger_connected: bool,
    /// The firmware's `direct_power_supply_mode`: charging is deliberately off
    /// and the device runs from the charger. Only meaningful while plugged in.
    pub direct_supply: bool,
    /// The firmware's USB mode: "user" (network sharing), "debug" (ADB) or "charging".
    pub usb_mode: String,
    // Mobile data / network mode
    /// Mobile data connection is up (the data call is connected).
    pub mobile_data: bool,
    /// The firmware's net_select, e.g. "WL_AND_5G".
    pub net_select: String,
    /// Modem is online (not in low-power/airplane).
    pub modem_online: bool,
    /// Data roaming is allowed (`roam_enable`).
    pub data_roaming: bool,
    /// The active SIM slot (1 = pull-out tray, 2 = built-in) and what each holds.
    pub sim_slot: u8,
    pub sim_dual: bool,
    pub sim_slots: Vec<SimSlot>,
    /// Whether a USB cable is in (Type-C CC detected); None until the first reading.
    pub usb_cable: Option<bool>,
    /// Set when a cable is plugged in: show the USB choices for a while.
    pub usb_prompt: Option<std::time::Instant>,
    // Hotspot (for the pairing QR code)
    pub hotspot_ssid: String,
    pub hotspot_key: String,
    pub hotspot_enc: String,
    /// Last action result shown as a toast.
    pub toast: Option<(String, std::time::Instant)>,
    /// Hours from UTC the clock is shown in (agent's time-zone setting, else NITZ).
    pub tz_hours: f64,
    pub clock: ClockInfo,
    // Mirrored from the screen settings for the drawing code.
    pub speed_bytes: bool,
    pub battery_pct: bool,
}

/// The agent's time settings (GET /api/system/time).
#[derive(Clone, Default)]
pub struct ClockInfo {
    pub loaded: bool,
    pub offset_min: i32,
    /// "network", "phone", "manual" or "utc".
    pub source: String,
    pub zone: String,
    pub manual: bool,
    pub time_auto: bool,
    pub last_sync: u64,
    pub sync_error: String,
}

/// One SIM slot as the firmware reports it.
#[derive(Clone, Default, Debug)]
pub struct SimSlot {
    pub id: u8,
    /// "tray" for the pull-out socket, "builtin" for the soldered eSIM.
    pub kind: String,
    pub ready: bool,
    pub provisioned: bool,
    pub carrier: String,
}

#[derive(Clone, Default, Debug)]
pub struct Sms {
    pub id: i64,
    pub number: String,
    pub text: String,
    /// "11-11 18:29" as the network stamped it.
    pub time: String,
    pub incoming: bool,
    pub unread: bool,
}

#[derive(Clone, Default)]
pub struct Net {
    pub ssid: String,
    pub signal: i32,
    pub secure: bool,
    pub freq: u32,
}

impl Status {
    pub fn mock() -> Self {
        let down: Vec<f32> = (0..60)
            .map(|i| {
                let t = i as f32;
                let base = 420_000.0 + 180_000.0 * (t / 5.0).sin().abs();
                if i == 41 { base * 5.0 } else if i == 42 { base * 2.2 } else { base }
            })
            .collect();
        let up: Vec<f32> = (0..60).map(|i| 40_000.0 + 25_000.0 * ((i as f32) / 3.0).cos().abs()).collect();
        Self {
            hour: 13,
            minute: 49,
            month: 11,
            day: 7,
            weekday: 6,
            carrier: "中国移动".into(),
            net_type: "4G".into(),
            band: "B3".into(),
            bandwidth_mhz: 20.0,
            rsrp: -102.0,
            sinr: 8.0,
            bars: 2,
            roaming: true,
            down_bps: 1_430_000.0,
            up_bps: 60_000.0,
            down_hist: down,
            up_hist: up,
            today_bytes: 6.35e9,
            month_bytes: 28.8e9,
            total_bytes: 549e9,
            day_rx: 6.1e9,
            day_tx: 0.25e9,
            month_rx: 28.1e9,
            month_tx: 0.7e9,
            total_rx: 535e9,
            total_tx: 14e9,
            limit_bytes: 200e9,
            limit_enabled: true,
            reset_day: 6,
            clients: 2,
            clients_band: "5G".into(),
            battery: 74,
            charging: false,
            battery_hours: Some(12.0),
            memory_pct: 70.0,
            cpu_pct: 56.0,
            temp_c: 52.0,
            unread_sms: 2,
            missed: Vec::new(),
            sms: vec![
                Sms { id: 6, number: "10086".into(), text: "【中国移动】尊敬的客户，您本月套餐内国内流量已使用 80%，剩余 4.0GB。".into(), time: "11-12 09:12".into(), incoming: true, unread: true },
                Sms { id: 5, number: "+61 412 345 678".into(), text: "马上到，大概十分钟".into(), time: "11-11 21:42".into(), incoming: false, unread: false },
                Sms { id: 4, number: "+61 412 345 678".into(), text: "到了吗？我在门口等你".into(), time: "11-11 21:40".into(), incoming: true, unread: false },
                Sms { id: 3, number: "1069 0000 1234".into(), text: "【银行】验证码 482913，5 分钟内有效，请勿泄露。".into(), time: "11-11 18:29".into(), incoming: true, unread: false },
                Sms { id: 2, number: "+61 412 345 678".into(), text: "晚上一起吃饭吗".into(), time: "11-11 17:05".into(), incoming: true, unread: false },
            ],
            sms_loaded: true,
            live: true,
            battery_temp_c: 28.0,
            battery_watts: 1.2,
            charge_limit_enabled: true,
            charge_limit: 80,
            powerbank: false,
            charger_connected: false,
            direct_supply: false,
            usb_mode: "user".into(),
            mobile_data: true,
            net_select: "WL_AND_5G".into(),
            modem_online: true,
            data_roaming: false,
            sim_slot: 2,
            sim_dual: true,
            sim_slots: vec![
                SimSlot { id: 1, ready: false, provisioned: false, carrier: String::new(), kind: "tray".into() },
                SimSlot { id: 2, ready: true, provisioned: true, carrier: "CMCC".into(), kind: "builtin".into() },
            ],
            usb_cable: None,
            usb_prompt: None,
            hotspot_ssid: "U60Pro-8A2F".into(),
            hotspot_key: "12345678".into(),
            hotspot_enc: "psk2".into(),
            toast: None,
            tz_hours: 11.0,
            clock: ClockInfo {
                loaded: true,
                offset_min: 660,
                source: "network".into(),
                zone: "UTC+11:00".into(),
                manual: false,
                time_auto: true,
                last_sync: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0).saturating_sub(3 * 3600),
                sync_error: String::new(),
            },
            speed_bytes: false,
            battery_pct: true,
        }
    }
}

/// The three internet modes as shown everywhere (screen and app use the same words).
pub fn mode_name(mode: &str) -> &'static str {
    match mode {
        "repeater" => "Wi-Fi 中继",
        "client" => "连接 Wi-Fi",
        _ => "热点",
    }
}

pub fn weekday_cn(d: u32) -> &'static str {
    ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"][(d % 7) as usize]
}

/// Speed in the unit the user picked: bits (Mbps) or bytes (MB/s).
pub fn speed(bps: f64, bytes: bool) -> (String, &'static str) {
    if !bytes {
        return rate(bps);
    }
    let b = bps / 8.0;
    if b >= 1e6 {
        (format!("{:.1}", b / 1e6), "MB/s")
    } else if b >= 1e3 {
        (format!("{:.0}", b / 1e3), "KB/s")
    } else {
        (format!("{:.0}", b), "B/s")
    }
}

/// "1.4" + "Mbps" style split for big numbers.
pub fn rate(bps: f64) -> (String, &'static str) {
    if bps >= 1e9 {
        (format!("{:.2}", bps / 1e9), "Gbps")
    } else if bps >= 1e6 {
        (format!("{:.1}", bps / 1e6), "Mbps")
    } else if bps >= 1e3 {
        (format!("{:.0}", bps / 1e3), "Kbps")
    } else {
        (format!("{:.0}", bps), "bps")
    }
}

pub fn bytes(b: f64) -> (String, &'static str) {
    let (v, unit) = if b >= 1e12 { (b / 1e12, "TB") } else if b >= 1e9 { (b / 1e9, "GB") } else if b >= 1e6 { (b / 1e6, "MB") } else { (b / 1e3, "KB") };
    // Three significant digits at most: 6.35, 28.8, 100.
    let s = if v >= 100.0 { format!("{v:.0}") } else if v >= 10.0 { format!("{v:.1}") } else { format!("{v:.2}") };
    (s, unit)
}

/// Signal quality word and colour key from RSRP/SINR.
pub fn quality(rsrp: f32, sinr: f32) -> (&'static str, u8) {
    if rsrp >= -90.0 && sinr >= 13.0 {
        ("信号很好", 0)
    } else if rsrp >= -100.0 && sinr >= 5.0 {
        ("信号良好", 1)
    } else if rsrp >= -110.0 {
        ("信号较弱", 2)
    } else {
        ("信号很差", 3)
    }
}

/// Signal strength as 0-100 %, from RSRP with SINR as a quality modifier.
///
/// RSRP alone maps linearly from the 3GPP "cell edge" (-120 dBm) to "excellent"
/// (-70 dBm). SINR then scales the result between 0.7x (0 dB, unusable) and 1.0x
/// (20 dB and above), so two cells with the same RSRP but different interference
/// do not read the same. A missing RSRP (0.0) yields 0.
///
/// -70 rather than -80 for the top: on this device a sighted cell sits at
/// -55…-65 dBm, so -80 pinned the ring at 100 % almost everywhere.
pub fn signal_percent(rsrp: f32, sinr: f32) -> f32 {
    if rsrp >= 0.0 {
        return 0.0;
    }
    let level = ((rsrp + 120.0) / 50.0).clamp(0.0, 1.0);
    let quality = if sinr <= 0.0 {
        0.7
    } else {
        (0.7 + (sinr / 20.0).min(1.0) * 0.3) as f32
    };
    (level * quality * 100.0).clamp(0.0, 100.0)
}

/// NR channel bandwidths (TS 38.101), in MHz.
const NR_BW: [u32; 17] = [5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 60, 70, 80, 90, 100, 200, 400];

/// Secondary NR carriers from the agent's `nrca`: (band, bandwidth MHz). The U60 Pro firmware
/// writes "SCC index, PCI, state, band, NR-ARFCN, bandwidth, UL, RSRP, RSRQ, SINR, RSSI" per
/// secondary; a bandwidth that is not a real NR channel width counts as 0.
pub fn nr_secondaries(nrca: &str) -> Vec<(String, f32)> {
    nrca.split(';')
        .filter_map(|e| {
            let f: Vec<&str> = e.split(',').map(str::trim).collect();
            if f.len() < 11 || f[3].is_empty() {
                return None;
            }
            let bw = f[5].trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<u32>().ok().filter(|v| NR_BW.contains(v)).unwrap_or(0);
            Some((f[3].to_string(), bw as f32))
        })
        .collect()
}

#[cfg(test)]
mod nr_tests {
    use super::*;

    #[test]
    fn parses_china_unicom_3cc() {
        let v = nr_secondaries("0, 892,1,1,428910,20,0,-80.5,-11.0,9.5,-70.0;1, 366,1,78,627264,100,0,-79.0,-10.5,12.0,-68.0;");
        assert_eq!(v, vec![("1".to_string(), 20.0), ("78".to_string(), 100.0)]);
        assert!(nr_secondaries("").is_empty());
        assert!(nr_secondaries("412,78,0,638688,60").is_empty());
    }
}