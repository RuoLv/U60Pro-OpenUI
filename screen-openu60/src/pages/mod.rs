pub mod charge;
pub mod cover;
pub mod more;
pub mod network;
pub mod sms;
pub mod traffic;
pub mod usb;

use crate::gfx::{palette, Align, Canvas, FontId, Rgba};
use crate::model::Status;

/// Something a tap on the screen asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Brightness(i32),
    Timeout(u32),
    StockUi,
    PowerMenu,
    /// Turn mobile data on or off.
    MobileData(bool),
    /// Allow or forbid data roaming.
    DataRoaming(bool),
    /// Pick a net_select value, e.g. "WL_AND_5G".
    NetSelect(String),
    /// Move the monthly billing-cycle reset day by this many days.
    ResetDay(i32),
    /// Switch the active SIM slot (1 = pull-out tray, 2 = built-in).
    SimSlot(u8),
    ChargeLimitToggle,
    ChargeLimit(i32),
    PowerbankToggle,
    /// USB mode: "user", "debug" or "charging".
    UsbMode(String),
    /// Close the plug-in prompt without changing anything.
    UsbPromptClose,
    Open(Sub),
    /// Open a conversation on the SMS page (its `sms::thread_key`).
    SmsOpen(u64),
    /// -1 up / 1 down: list pages, or older / newer messages in a conversation.
    SmsScroll(i32),
    /// Mark these messages read on the router.
    SmsMarkRead(Vec<i64>),
    Back,
    Theme(String),
    ToggleWakeCover,
    ToggleBatteryPct,
    ToggleSpeedUnit,
    Reboot,
    PowerOff,
    /// Automatic time zone on/off.
    TzAuto(bool),
    /// Manual time zone: move the offset by this many minutes.
    TzStep(i32),
    TimeAutoToggle,
    SyncNow,
}

pub type Hits = Vec<(Action, [f32; 4])>;

/// Sub-pages of the settings page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sub {
    Appearance,
    Display,
    Advanced,
    Time,
    Usb,
    /// Mobile data and network mode.
    Mobile,
    /// SIM slot selection.
    Sim,
    /// A conversation on the SMS page.
    Sms(u64),
}

/// "‹ 设置" back link at the top left of a sub-page.
pub fn back_header(c: &mut Canvas, title: &str, hits: &mut Hits) {
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(26.0, 52.0);
    pb.line_to(19.0, 59.0);
    pb.line_to(26.0, 66.0);
    if let Some(p) = pb.finish() {
        c.stroke_path(&p, palette::SKY, 2.2);
    }
    c.text(FontId::Sans, title, 38.0, 66.0, 20.0, palette::WHITE, Align::Left);
    hits.push((Action::Back, [0.0, 36.0, 200.0, 44.0]));
}

/// Small tile with an icon square, a title and a note; `on` adds a switch.
pub fn tile(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, icon: (&str, Rgba), title: &str, note: &str, on: Option<bool>) -> [f32; 4] {
    c.glass(x, y, w, h, 16.0);
    let mut tx = x + 12.0;
    if !icon.0.is_empty() {
        c.rrect(x + 10.0, y + (h - 30.0) / 2.0, 30.0, 30.0, 9.0, icon.1);
        c.text(FontId::Sans, icon.0, x + 25.0, y + h / 2.0 + 5.0, 14.0, palette::WHITE, Align::Center);
        tx = x + 48.0;
    }
    let (ty, has_note) = if note.is_empty() { (y + h / 2.0 + 5.0, false) } else { (y + h / 2.0 - 1.0, true) };
    c.text(FontId::Sans, title, tx, ty, 13.0, palette::TEXT, Align::Left);
    if has_note {
        c.text(FontId::Sans, note, tx, ty + 16.0, 10.0, palette::DIM, Align::Left);
    }
    if let Some(v) = on {
        let sx = x + w - 44.0;
        c.rrect(sx, y + (h - 22.0) / 2.0, 36.0, 22.0, 11.0, if v { palette::BLUE } else { Rgba(255, 255, 255, 50) });
        c.circle(if v { sx + 25.0 } else { sx + 11.0 }, y + h / 2.0, 9.0, palette::WHITE);
    }
    [x, y, w, h]
}

pub fn chevron(c: &mut Canvas, x: f32, y: f32) {
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(x - 4.0, y - 6.0);
    pb.line_to(x + 2.0, y);
    pb.line_to(x - 4.0, y + 6.0);
    if let Some(p) = pb.finish() {
        c.stroke_path(&p, palette::DIM, 1.8);
    }
}

/// Page titles in swipe order (the cover comes before them).
pub const TITLES: [&str; 5] = ["网络", "流量", "短信", "充电", "设置"];

pub fn header(c: &mut Canvas, title: &str) {
    c.text(FontId::Sans, title, 18.0, 66.0, 22.0, palette::WHITE, Align::Left);
}

/// Card row with a label, an optional note and a switch on the right; returns its hit box.
pub fn switch_row(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, note: &str, on: bool) -> [f32; 4] {
    let h = if note.is_empty() { 52.0 } else { 62.0 };
    c.glass(x, y, w, h, 16.0);
    let ty = if note.is_empty() { y + 32.0 } else { y + 27.0 };
    c.text(FontId::Sans, label, x + 14.0, ty, 14.0, palette::TEXT, Align::Left);
    if !note.is_empty() {
        c.text(FontId::Sans, note, x + 14.0, y + 47.0, 11.0, palette::DIM, Align::Left);
    }
    c.toggle(x + w - 58.0, y + (h - 26.0) / 2.0, on);
    [x, y, w, h]
}

/// Top bar. `clock` shows the time on the left (inner pages); the cover shows the carrier
/// there instead because its big clock is right below.
pub fn status_bar(c: &mut Canvas, s: &Status, clock: bool) {
    let y = 24.0;
    if clock {
        c.text(FontId::Digits, &format!("{:02}:{:02}", s.hour, s.minute), 18.0, y + 2.0, 19.0, palette::TEXT, Align::Left);
    } else {
        signal_bars(c, 18.0, y - 11.0, s.bars);
        c.text(FontId::Sans, &format!("{} {}", s.carrier, s.net_type), 42.0, y, 13.0, palette::TEXT, Align::Left);
    }
    let mut x = 302.0;
    battery_icon(c, x - 30.0, y - 10.0, s.battery, power_state(s));
    x -= 30.0;
    if clock && s.battery_pct {
        x -= c.text(FontId::Digits, &format!("{}%", s.battery), x, y + 1.0, 13.0, palette::TEXT, Align::Right) + 8.0;
    }
    if clock {
        signal_bars(c, x - 16.0, y - 11.0, s.bars);
        x -= 20.0;
        x -= c.text(FontId::Digits, &s.net_type, x, y + 1.0, 14.0, palette::TEXT, Align::Right) + 4.0;
        if s.roaming {
            let r = c.text(FontId::Sans, "R", x, y, 10.0, palette::AMBER, Align::Right);
            let _ = r;
        }
    } else {
        c.text(FontId::Digits, &format!("{}%", s.battery), x, y + 1.0, 14.0, palette::TEXT, Align::Right);
    }
}

pub fn signal_bars(c: &mut Canvas, x: f32, y: f32, bars: u8) {
    for i in 0..4u8 {
        // 3.5 … 10 px, the cap height of the 13 px status text, bottoms on its baseline.
        let h = 3.5 + i as f32 * 2.2;
        let col = if i < bars { palette::TEXT } else { Rgba(255, 255, 255, 70) };
        c.rrect(x + i as f32 * 4.0, y + 11.0 - h, 3.0, h, 1.0, col);
    }
}

pub fn wifi_bars(c: &mut Canvas, x: f32, y: f32, dbm: i32) {
    let bars = if dbm >= -55 { 3 } else if dbm >= -67 { 2 } else if dbm >= -78 { 1 } else { 0 };
    for i in 0..3 {
        let r = 2.8 + i as f32 * 2.8;
        let col = if i < bars.max(1) { palette::TEXT } else { Rgba(255, 255, 255, 60) };
        let mut pb = tiny_skia::PathBuilder::new();
        let steps = 10;
        for k in 0..=steps {
            let a = -std::f32::consts::FRAC_PI_4 * 3.0 + std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
            let (px, py) = (x + r * a.cos(), y + r * a.sin());
            if k == 0 { pb.move_to(px, py) } else { pb.line_to(px, py) }
        }
        if let Some(p) = pb.finish() {
            c.stroke_path(&p, col, 1.7);
        }
    }
    c.circle(x, y, 1.5, palette::TEXT);
}

/// What the power path is doing, as the firmware reports it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PowerState {
    /// No charger attached.
    Discharging,
    /// A charger is attached and the battery is taking current.
    Charging,
    /// Direct supply: the charger runs the device and the battery is held.
    DirectSupply,
    /// The USB-C port is feeding another device.
    Powerbank,
}

/// Battery glyph. The mark for the power path is drawn *inside* the cell and
/// follows its long (horizontal) axis:
///   charging      — a horizontal lightning bolt
///   direct supply — a horizontal plug (body on the right, prongs pointing left)
///   powerbank     — a rightward arrow (power leaves through USB-C)
///   discharging   — nothing, just the white fill
/// All shapes are drawn, never typed: the bundled font has no suitable symbols.
pub fn battery_icon(c: &mut Canvas, x: f32, y: f32, pct: u8, power: PowerState) {
    let body = Rgba(255, 255, 255, 150);
    c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, 21.0, 11.0, 3.0), body, 1.0);
    c.rrect(x + 22.5, y + 3.5, 2.0, 4.0, 1.0, body);

    let fill = if pct <= 15 {
        palette::RED
    } else if power == PowerState::Discharging {
        palette::TEXT
    } else {
        // Dimmed so the mark stays readable on top of it.
        Rgba(255, 255, 255, 70)
    };
    let w = 17.0 * pct.min(100) as f32 / 100.0;
    if w > 0.5 {
        c.rrect(x + 2.5, y + 2.5, w, 7.0, 1.5, fill);
    }

    let (cx, cy) = (x + 11.0, y + 6.0);
    match power {
        PowerState::Charging => {
            // Bolt lying on its side: 12 px wide, 8 px tall, reading left to right.
            let mut pb = tiny_skia::PathBuilder::new();
            pb.move_to(cx - 5.5, cy + 0.6);
            pb.line_to(cx - 1.6, cy - 3.6);
            pb.line_to(cx - 1.2, cy - 0.6);
            pb.line_to(cx + 5.5, cy - 0.6);
            pb.line_to(cx + 1.6, cy + 3.6);
            pb.line_to(cx + 1.2, cy + 0.6);
            pb.close();
            if let Some(p) = pb.finish() {
                c.fill_path(&p, palette::GREEN);
            }
        }
        PowerState::DirectSupply => {
            // Plug on its side: body on the right, two prongs pointing left.
            c.rrect(cx - 5.0, cy - 2.6, 2.6, 1.4, 0.5, palette::SKY);
            c.rrect(cx - 5.0, cy + 1.2, 2.6, 1.4, 0.5, palette::SKY);
            c.rrect(cx - 2.0, cy - 3.2, 5.4, 6.4, 1.4, palette::SKY);
        }
        PowerState::Powerbank => {
            // Rightward arrow: power leaves the device.
            let mut pb = tiny_skia::PathBuilder::new();
            pb.move_to(cx - 5.0, cy);
            pb.line_to(cx + 5.0, cy);
            pb.move_to(cx + 1.6, cy - 3.4);
            pb.line_to(cx + 5.0, cy);
            pb.line_to(cx + 1.6, cy + 3.4);
            if let Some(p) = pb.finish() {
                c.stroke_path(&p, palette::AMBER, 1.6);
            }
        }
        PowerState::Discharging => {}
    }
}

/// The power state the battery glyph should show, from the status snapshot.
pub fn power_state(s: &Status) -> PowerState {
    if s.powerbank {
        PowerState::Powerbank
    } else if s.direct_supply {
        PowerState::DirectSupply
    } else if s.charging {
        PowerState::Charging
    } else {
        PowerState::Discharging
    }
}

pub fn button(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, label: &str, fill: Rgba) -> [f32; 4] {
    c.rrect(x, y, w, h, 12.0, fill);
    c.text(FontId::Sans, label, x + w / 2.0, y + h / 2.0 + 5.0, 13.0, palette::WHITE, Align::Center);
    [x, y, w, h]
}
