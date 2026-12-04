//! Settings: a tile grid like the reference design, with sub-pages for appearance, display,
//! screen lock and advanced options.

use super::{back_header, button, chevron, header, switch_row, tile, Action, Hits, Sub};
use crate::gfx::{hgradient, palette, rounded_rect, Align, Canvas, FontId, Rgba};
use crate::model::Status;
use crate::settings::{Settings, THEMES, TIMEOUTS};

fn theme_name(key: &str) -> &'static str {
    THEMES.iter().find(|(k, _)| *k == key).map(|(_, n)| *n).unwrap_or("地球")
}

fn timeout_label(t: u32) -> String {
    if t < 60 { format!("{t} 秒") } else { format!("{} 分钟", t / 60) }
}

pub fn draw(c: &mut Canvas, s: &Status, set: &Settings, sub: Option<Sub>, page: usize, pages: usize) -> Hits {
    super::status_bar(c, s, true);
    let hits = match sub {
        None => home(c, s, set),
        Some(Sub::Appearance) => appearance(c, set),
        Some(Sub::Display) => display(c, set),
        Some(Sub::Advanced) => advanced(c, s),
        Some(Sub::Time) => time(c, s),
        Some(Sub::Usb) => usb(c, s),
        Some(Sub::Mobile) => mobile(c, s),
        Some(Sub::Sim) => sim(c, s),
        Some(Sub::Sms(_)) => home(c, s, set),
    };
    if sub.is_none() {
        c.page_dots(160.0, 466.0, pages, page);
    }
    hits
}

fn home(c: &mut Canvas, s: &Status, set: &Settings) -> Hits {
    header(c, "设置");
    let mut hits = Hits::new();
    let (x, w) = (14.0, 292.0);
    let half = (w - 8.0) / 2.0;
    let x2 = x + half + 8.0;

    // Appearance row with a tiny preview.
    let y = 80.0;
    c.glass(x, y, w, 62.0, 16.0);
    c.rrect(x + 12.0, y + 11.0, 26.0, 40.0, 6.0, Rgba(30, 60, 120, 255));
    c.rrect(x + 42.0, y + 11.0, 26.0, 40.0, 6.0, Rgba(20, 40, 80, 255));
    c.text(FontId::Digits, &format!("{:02}:{:02}", s.hour, s.minute), x + 25.0, y + 30.0, 9.0, palette::WHITE, Align::Center);
    c.text(FontId::Sans, "外观", x + 80.0, y + 28.0, 14.0, palette::TEXT, Align::Left);
    c.text(FontId::Sans, &format!("主题 {} · 唤醒{}", theme_name(&set.theme), if set.wake_cover { "显示封面" } else { "回到原页面" }), x + 80.0, y + 46.0, 10.0, palette::DIM, Align::Left);
    chevron(c, x + w - 18.0, y + 31.0);
    hits.push((Action::Open(Sub::Appearance), [x, y, w, 62.0]));

    let row = |i: f32| 148.0 + i * 52.0;
    let pct = (set.brightness as u32 * 100 / 255).max(1);
    hits.push((Action::Open(Sub::Display), tile(c, x, row(0.0), half, 46.0, ("亮", palette::AMBER), "屏幕", &format!("{pct}% · {}", timeout_label(set.timeout_secs)), None)));
    hits.push((Action::ToggleWakeCover, tile(c, x2, row(0.0), half, 46.0, ("", palette::BLUE), "唤醒封面", "", Some(set.wake_cover))));
    hits.push((Action::ToggleBatteryPct, tile(c, x, row(1.0), half, 46.0, ("", palette::BLUE), "电量百分比", "", Some(set.battery_pct))));
    let unit = if set.speed_bytes { "MB/s" } else { "Mbps" };
    let r = tile(c, x2, row(1.0), half, 46.0, ("", palette::BLUE), "速率单位", "", None);
    c.text(FontId::Sans, unit, x2 + half - 12.0, row(1.0) + 28.0, 12.0, palette::SKY, Align::Right);
    hits.push((Action::ToggleSpeedUnit, r));
    let note = if s.mobile_data { "数据已开" } else { "数据已关" };
    let r = tile(c, x, row(2.0), half, 46.0, ("", palette::BLUE), "移动网络", note, None);
    chevron(c, x + half - 16.0, row(2.0) + 23.0);
    hits.push((Action::Open(Sub::Mobile), r));
    let r = tile(c, x2, row(2.0), half, 46.0, ("", palette::BLUE), "SIM 卡", &format!("卡 {}", s.sim_slot), None);
    chevron(c, x2 + half - 16.0, row(2.0) + 23.0);
    hits.push((Action::Open(Sub::Sim), r));

    let r = tile(c, x, row(3.0), w, 44.0, ("", palette::BLUE), "高级设置", "USB 模式、时间与系统操作", None);
    chevron(c, x + w - 16.0, row(3.0) + 22.0);
    hits.push((Action::Open(Sub::Advanced), r));

    // Device line.
    let y = row(4.0);
    c.glass(x, y, w, 32.0, 14.0);
    c.text(FontId::Sans, "本机", x + 12.0, y + 21.0, 11.0, palette::TEXT, Align::Left);
    let info = format!("CPU {:.0}% · {:.0}°C · 内存 {:.0}%", s.cpu_pct, s.temp_c, s.memory_pct);
    c.text(FontId::Sans, &info, x + w - 12.0, y + 21.0, 11.0, palette::DIM, Align::Right);
    hits
}

fn appearance(c: &mut Canvas, set: &Settings) -> Hits {
    let mut hits = Hits::new();
    back_header(c, "外观", &mut hits);
    let (x, w) = (14.0, 292.0);
    let tw = (w - 16.0) / 3.0;
    let swatches: [(&str, [Rgba; 2]); 3] = [
        ("earth", [Rgba::rgb(8, 16, 40), Rgba::rgb(60, 140, 255)]),
        ("space", [Rgba::rgb(6, 6, 16), Rgba::rgb(90, 50, 140)]),
        ("aurora", [Rgba::rgb(4, 14, 24), Rgba::rgb(40, 220, 150)]),
    ];
    for (i, (key, cols)) in swatches.iter().enumerate() {
        let tx = x + i as f32 * (tw + 8.0);
        let y = 84.0;
        let sel = set.theme == *key;
        c.fill_path_shader(&rounded_rect(tx, y, tw, 150.0, 14.0), crate::gfx::vgradient(y, y + 150.0, &[(0.0, cols[0]), (0.6, cols[0]), (1.0, cols[1])]));
        if sel {
            c.stroke_path(&rounded_rect(tx + 1.0, y + 1.0, tw - 2.0, 148.0, 14.0), palette::SKY, 2.5);
        }
        c.text(FontId::Sans, theme_name(key), tx + tw / 2.0, y + 172.0, 13.0, if sel { palette::SKY } else { palette::TEXT }, Align::Center);
        hits.push((Action::Theme(key.to_string()), [tx, y, tw, 180.0]));
    }
    let y = 280.0;
    let custom = std::path::Path::new(&format!("{}/wallpaper.png", crate::settings::HOME)).exists();
    let note = if custom { "已设置自定义壁纸" } else { "把 wallpaper.png 放进 /data/openu60/screen" };
    let r = tile(c, x, y, w, 56.0, ("", palette::PURPLE), "自定义壁纸", note, None);
    if custom {
        if set.theme == "custom" {
            c.text(FontId::Sans, "使用中", x + w - 14.0, y + 33.0, 11.0, palette::SKY, Align::Right);
        }
        hits.push((Action::Theme("custom".into()), r));
    }
    hits.push((Action::ToggleWakeCover, tile(c, x, 344.0, w, 56.0, ("", palette::BLUE), "唤醒封面", "亮屏时先显示时间封面", Some(set.wake_cover))));
    hits
}

fn display(c: &mut Canvas, set: &Settings) -> Hits {
    let mut hits = Hits::new();
    back_header(c, "屏幕", &mut hits);
    let (x, w) = (14.0, 292.0);
    let y = 84.0;
    c.glass(x, y, w, 86.0, 18.0);
    c.text(FontId::Sans, "亮度", x + 14.0, y + 24.0, 13.0, palette::TEXT, Align::Left);
    c.text(FontId::Digits, &format!("{}%", (set.brightness as u32 * 100 / 255).max(1)), x + w - 14.0, y + 24.0, 15.0, palette::TEXT, Align::Right);
    let (bx, by, bw) = (x + 60.0, y + 46.0, w - 120.0);
    c.rrect(bx, by, bw, 22.0, 11.0, Rgba(255, 255, 255, 30));
    let frac = set.brightness as f32 / 255.0;
    c.fill_path_shader(&rounded_rect(bx, by, (bw * frac).max(22.0), 22.0, 11.0), hgradient(bx, bx + bw, &[(0.0, palette::AMBER), (1.0, Rgba::rgb(255, 230, 120))]));
    hits.push((Action::Brightness(-25), button(c, x + 12.0, y + 40.0, 40.0, 34.0, "-", Rgba(255, 255, 255, 28))));
    hits.push((Action::Brightness(25), button(c, x + w - 52.0, y + 40.0, 40.0, 34.0, "+", Rgba(255, 255, 255, 28))));

    let y = 180.0;
    c.glass(x, y, w, 84.0, 18.0);
    c.text(FontId::Sans, "自动熄屏", x + 14.0, y + 24.0, 13.0, palette::TEXT, Align::Left);
    let tw = (w - 28.0 - 18.0) / 4.0;
    for (i, t) in TIMEOUTS.iter().enumerate() {
        let tx = x + 14.0 + i as f32 * (tw + 6.0);
        let fill = if *t == set.timeout_secs { palette::BLUE } else { Rgba(255, 255, 255, 24) };
        hits.push((Action::Timeout(*t), button(c, tx, y + 40.0, tw, 32.0, &timeout_label(*t), fill)));
    }
    // The battery-percentage and speed-unit switches live on the settings page
    // itself; they used to be repeated here.
    hits
}

fn advanced(c: &mut Canvas, s: &Status) -> Hits {
    let mut hits = Hits::new();
    back_header(c, "高级设置", &mut hits);
    let (x, w) = (14.0, 292.0);
    let r = tile(c, x, 84.0, w, 56.0, ("", palette::PURPLE), "时间与时区", &format!("{} · {}", crate::clock_label(s.clock.offset_min), source_label(&s.clock.source)), None);
    chevron(c, x + w - 16.0, 112.0);
    hits.push((Action::Open(Sub::Time), r));
    hits.push((Action::StockUi, tile(c, x, 146.0, w, 54.0, ("", palette::BLUE), "回到原厂界面", "在原厂界面长按电源键 1 秒回来", None)));
    let r = tile(c, x, 206.0, w, 54.0, ("", palette::AMBER), "USB 模式", usb_label(&s.usb_mode), None);
    chevron(c, x + w - 16.0, 233.0);
    hits.push((Action::Open(Sub::Usb), r));
    let half = (w - 8.0) / 2.0;
    hits.push((Action::Reboot, button(c, x, 266.0, half, 42.0, "重启", Rgba(255, 190, 70, 80))));
    hits.push((Action::PowerOff, button(c, x + half + 8.0, 266.0, half, 42.0, "关机", Rgba(255, 95, 90, 80))));
    c.glass(x, 326.0, w, 76.0, 16.0);
    let lines = [
        format!("CPU {:.0}% · 温度 {:.0}°C · 内存 {:.0}%", s.cpu_pct, s.temp_c, s.memory_pct),
        format!("电池 {}% · {:.1} W", s.battery, s.battery_watts),
        format!("屏幕程序 v{}", env!("CARGO_PKG_VERSION")),
    ];
    for (i, l) in lines.iter().enumerate() {
        c.text(FontId::Sans, l, x + 14.0, 346.0 + i as f32 * 21.0, 11.0, palette::DIM, Align::Left);
    }
    hits
}

fn usb_label(mode: &str) -> &'static str {
    match mode {
        "debug" => "调试（ADB）",
        "charging" => "仅充电",
        "user" => "网络共享（正常）",
        _ => "未知",
    }
}

/// USB mode: what the USB-C port does when a cable to a computer or phone is plugged in.
fn usb(c: &mut Canvas, s: &Status) -> Hits {
    let mut hits = Hits::new();
    back_header(c, "USB 模式", &mut hits);
    let (x, w) = (14.0, 292.0);
    let options: [(&str, &str, &str); 3] = [
        ("user", "网络共享（正常）", "电脑、iPhone 用 USB 线上网"),
        ("debug", "调试（ADB）", "安装程序要用；USB 共享网络暂停"),
        ("charging", "仅充电", "USB 线只充电"),
    ];
    for (i, (mode, title, note)) in options.iter().enumerate() {
        let y = 84.0 + i as f32 * 66.0;
        let r = tile(c, x, y, w, 58.0, ("", palette::BLUE), title, note, None);
        if s.usb_mode == *mode {
            c.stroke_path(&rounded_rect(x + 1.0, y + 1.0, w - 2.0, 56.0, 16.0), palette::SKY, 2.0);
            c.text(FontId::Sans, "使用中", x + w - 14.0, y + 34.0, 11.0, palette::SKY, Align::Right);
        }
        hits.push((Action::UsbMode(mode.to_string()), r));
    }
    c.glass(x, 290.0, w, 70.0, 16.0);
    c.text(FontId::Sans, "调试模式就是中兴的工厂模式，开着时", x + 14.0, 314.0, 11.0, palette::DIM, Align::Left);
    c.text(FontId::Sans, "iPhone 不能用 USB 线上网。装好后切回正常。", x + 14.0, 336.0, 11.0, palette::DIM, Align::Left);
    hits
}

fn source_label(source: &str) -> &'static str {
    match source {
        "network" => "跟随蜂窝网络",
        "phone" => "跟随手机",
        "manual" => "手动设置",
        _ => "未获取到时区",
    }
}

fn ago(t: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let d = now.saturating_sub(t);
    if d < 120 { "刚刚".into() } else if d < 3600 { format!("{} 分钟前", d / 60) } else if d < 86_400 { format!("{} 小时前", d / 3600) } else { format!("{} 天前", d / 86_400) }
}

const WEEKDAYS: [&str; 7] = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

fn time(c: &mut Canvas, s: &Status) -> Hits {
    let mut hits = Hits::new();
    back_header(c, "时间与时区", &mut hits);
    let (x, w) = (14.0, 292.0);
    let k = &s.clock;

    // Current time as the router shows it.
    let y = 84.0;
    c.glass(x, y, w, 92.0, 18.0);
    c.text(FontId::Digits, &format!("{:02}:{:02}", s.hour, s.minute), x + 16.0, y + 52.0, 40.0, palette::WHITE, Align::Left);
    c.text(FontId::Sans, &format!("{}月{}日 {}", s.month, s.day, WEEKDAYS[s.weekday as usize % 7]), x + w - 14.0, y + 34.0, 12.0, palette::TEXT, Align::Right);
    c.text(FontId::Sans, &crate::clock_label(k.offset_min), x + w - 14.0, y + 54.0, 12.0, palette::SKY, Align::Right);
    let note = if k.manual && !k.zone.starts_with("UTC") { k.zone.clone() } else { source_label(&k.source).to_string() };
    c.text(FontId::Sans, &note, x + 16.0, y + 78.0, 10.0, palette::DIM, Align::Left);

    let sub = if k.manual { "关闭：用下面的 - / + 自己调" } else { "按蜂窝网络，没有时跟随手机" };
    hits.push((Action::TzAuto(k.manual), tile(c, x, 186.0, w, 52.0, ("", palette::PURPLE), "自动时区", sub, Some(!k.manual))));

    let mut y = 246.0;
    if k.manual {
        c.glass(x, y, w, 52.0, 16.0);
        hits.push((Action::TzStep(-30), button(c, x + 10.0, y + 8.0, 52.0, 36.0, "-", Rgba(255, 255, 255, 28))));
        hits.push((Action::TzStep(30), button(c, x + w - 62.0, y + 8.0, 52.0, 36.0, "+", Rgba(255, 255, 255, 28))));
        c.text(FontId::Digits, &crate::clock_label(k.offset_min), x + w / 2.0, y + 33.0, 17.0, palette::WHITE, Align::Center);
        y += 60.0;
    }

    let sync = if !k.time_auto {
        "关闭：时间只来自蜂窝网络".to_string()
    } else if !k.sync_error.is_empty() && k.last_sync == 0 {
        "还没校准成功（需要联网）".to_string()
    } else if k.last_sync > 0 {
        format!("上次校准 {}", ago(k.last_sync))
    } else {
        "联网后自动校准".to_string()
    };
    hits.push((Action::TimeAutoToggle, tile(c, x, y, w, 52.0, ("", palette::BLUE), "自动校时", &sync, Some(k.time_auto))));
    y += 60.0;
    if k.time_auto {
        hits.push((Action::SyncNow, button(c, x, y, w, 40.0, "立即校准时间", Rgba(255, 255, 255, 24))));
    }
    hits
}

/// Mobile data switch plus the firmware's network mode, mirroring the web panel's
/// "移动网络" tab. The mode list is the same six values `/api/network/signal`
/// reports in `net_select`.
fn mobile(c: &mut Canvas, s: &Status) -> Hits {
    let mut hits = Hits::new();
    back_header(c, "移动网络", &mut hits);
    let (x, w) = (14.0, 292.0);

    let y = 88.0;
    hits.push((
        Action::MobileData(!s.mobile_data),
        switch_row(c, x, y, w, "移动数据", "关闭后断开蜂窝网络，Wi-Fi 与有线不受影响", s.mobile_data),
    ));

    let y = y + 68.0;
    hits.push((
        Action::DataRoaming(!s.data_roaming),
        switch_row(c, x, y, w, "数据漫游", "在境外网络使用移动数据", s.data_roaming),
    ));

    let note = if s.modem_online { "调制解调器在线" } else { "调制解调器离线" };
    c.text(FontId::Sans, note, x + 14.0, y + 82.0, 11.0, palette::DIM, Align::Left);
    c.text(FontId::Sans, &format!("当前：{}", mode_label(&s.net_select)), x + w - 14.0, y + 82.0, 11.0, palette::SKY, Align::Right);

    let options: [(&str, &str); 6] = [
        ("WL_AND_5G", "自动（4G / 5G）"),
        ("LTE_AND_5G", "5G NSA（LTE + NR）"),
        ("Only_5G", "仅 5G SA"),
        ("Only_LTE", "仅 4G LTE"),
        ("WCDMA_AND_LTE", "4G + 3G"),
        ("Only_WCDMA", "仅 3G"),
    ];
    // Two columns so all six modes fit under the two switches.
    let top = y + 96.0;
    let colw = (w - 8.0) / 2.0;
    for (i, (value, label)) in options.iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        let bx = x + col as f32 * (colw + 8.0);
        let by = top + row as f32 * 44.0;
        let sel = s.net_select == *value;
        c.glass(bx, by, colw, 40.0, 12.0);
        if sel {
            c.fill_path(&rounded_rect(bx, by, colw, 40.0, 12.0), Rgba(64, 132, 255, 60));
            c.stroke_path(&rounded_rect(bx + 0.75, by + 0.75, colw - 1.5, 38.5, 12.0), palette::BLUE, 1.5);
        }
        c.text(FontId::Sans, label, bx + 12.0, by + 25.0, 12.0, if sel { palette::WHITE } else { palette::TEXT }, Align::Left);
        if sel {
            // Drawn, not typed: the bundled font has no U+2713 glyph and showed a box.
            let mut pb = tiny_skia::PathBuilder::new();
            let cx = bx + colw - 18.0;
            let cy = by + 20.0;
            pb.move_to(cx - 5.0, cy);
            pb.line_to(cx - 1.5, cy + 4.0);
            pb.line_to(cx + 6.0, cy - 5.0);
            if let Some(path) = pb.finish() {
                c.stroke_path(&path, palette::SKY, 2.4);
            }
        }
        if !sel {
            hits.push((Action::NetSelect((*value).to_string()), [bx, by, colw, 40.0]));
        }
    }
    hits
}

fn mode_label(v: &str) -> &'static str {
    match v {
        "WL_AND_5G" => "自动（4G / 5G）",
        "LTE_AND_5G" => "5G NSA（LTE + NR）",
        "Only_5G" => "仅 5G SA",
        "Only_LTE" => "仅 4G LTE",
        "WCDMA_AND_LTE" => "4G + 3G",
        "Only_WCDMA" => "仅 3G",
        _ => "未知",
    }
}

/// SIM slot picker. The firmware's own switch sequence is two provision-session
/// calls (activate the target, then deactivate the source), which the agent does;
/// this page only shows what each slot holds and asks for the change.
fn sim(c: &mut Canvas, s: &Status) -> Hits {
    let mut hits = Hits::new();
    back_header(c, "SIM 卡", &mut hits);
    let (x, w) = (14.0, 292.0);

    if !s.sim_dual {
        c.text(FontId::Sans, "本机不支持双卡", x + 14.0, 120.0, 13.0, palette::DIM, Align::Left);
        return hits;
    }

    c.text(FontId::Sans, "当前使用", x + 14.0, 96.0, 11.0, palette::DIM, Align::Left);
    c.text(FontId::Sans, &format!("卡 {}", s.sim_slot), x + w - 14.0, 96.0, 13.0, palette::SKY, Align::Right);

    let mut y = 118.0;
    for slot in &s.sim_slots {
        let active = slot.id == s.sim_slot;
        c.glass(x, y, w, 76.0, 16.0);
        if active {
            c.stroke_path(&rounded_rect(x + 0.75, y + 0.75, w - 1.5, 74.5, 16.0), palette::BLUE, 1.5);
        }
        let kind = if slot.kind == "builtin" { "内置卡" } else { "插拔卡" };
        c.text(FontId::Sans, &format!("卡 {} · {kind}", slot.id), x + 14.0, y + 26.0, 14.0, palette::TEXT, Align::Left);

        let (note, col) = if !slot.ready {
            ("未插卡".to_string(), palette::DIM)
        } else if active {
            (format!("使用中 · {}", if slot.carrier.is_empty() { "未知运营商" } else { &slot.carrier }), palette::GREEN)
        } else {
            (format!("待切换 · {}", if slot.carrier.is_empty() { "未知运营商" } else { &slot.carrier }), palette::DIM)
        };
        c.text(FontId::Sans, &note, x + 14.0, y + 50.0, 11.0, col, Align::Left);

        if active {
            c.text(FontId::Sans, "当前", x + w - 14.0, y + 26.0, 11.0, palette::SKY, Align::Right);
        } else if slot.ready {
            hits.push((Action::SimSlot(slot.id), [x, y, w, 76.0]));
            c.text(FontId::Sans, "切换", x + w - 14.0, y + 26.0, 12.0, palette::WHITE, Align::Right);
        }
        y += 84.0;
    }

    c.text(FontId::Sans, "切换后调制解调器需要 10-30 秒重新注册网络", x + 14.0, y + 16.0, 10.0, palette::DIM, Align::Left);
    hits
}
