//! Traffic page: today, this billing cycle and all-time, each with its split.

use super::{button, Action, Hits};
use crate::gfx::{palette, Align, Canvas, FontId, Rgba};
use crate::model::{bytes, Status};

pub fn draw(c: &mut Canvas, s: &Status, page: usize, pages: usize) -> Hits {
    let mut hits = Hits::new();
    super::status_bar(c, s, true);
    super::header(c, "流量");
    let (x, w) = (14.0, 292.0);

    // Today, the biggest number on the page.
    let y = 82.0;
    c.glass(x, y, w, 106.0, 18.0);
    c.text(FontId::Sans, "今日", x + 14.0, y + 24.0, 12.0, palette::DIM, Align::Left);
    let (v, u) = bytes(s.today_bytes);
    let a = c.text(FontId::Digits, &v, x + 14.0, y + 66.0, 40.0, palette::WHITE, Align::Left);
    c.text(FontId::Sans, u, x + 20.0 + a, y + 66.0, 13.0, palette::DIM, Align::Left);
    split(c, x + 14.0, y + 82.0, s.day_rx, s.day_tx);

    // This cycle and all time side by side.
    let y = 200.0;
    let cw = (w - 8.0) / 2.0;
    for (i, (label, rx, tx, total)) in [
        ("本周期", s.month_rx, s.month_tx, s.month_bytes),
        ("累计", s.total_rx, s.total_tx, s.total_bytes),
    ]
    .iter()
    .enumerate()
    {
        let cx = x + i as f32 * (cw + 8.0);
        c.glass(cx, y, cw, 92.0, 16.0);
        c.text(FontId::Sans, label, cx + 12.0, y + 22.0, 11.0, palette::DIM, Align::Left);
        let (v, u) = bytes(*total);
        let a = c.text(FontId::Digits, &v, cx + 12.0, y + 54.0, 24.0, palette::WHITE, Align::Left);
        c.text(FontId::Sans, u, cx + 15.0 + a, y + 54.0, 10.0, palette::DIM, Align::Left);
        split(c, cx + 12.0, y + 72.0, *rx, *tx);
    }

    // The firmware's monthly allowance, set in the stock web UI. Without one the
    // card still explains which day the cycle restarts.
    let y = 312.0;
    c.glass(x, y, w, 84.0, 18.0);
    if s.limit_enabled && s.limit_bytes > 1.0 {
        let frac = (s.month_bytes / s.limit_bytes).min(1.0) as f32;
        let col = if frac >= 0.9 { palette::RED } else if frac >= 0.75 { palette::AMBER } else { palette::SKY };
        c.text(FontId::Sans, "本月套餐", x + 14.0, y + 22.0, 11.0, palette::DIM, Align::Left);
        let (lv, lu) = bytes(s.limit_bytes);
        c.text(FontId::Sans, &format!("上限 {lv} {lu}"), x + w - 14.0, y + 22.0, 11.0, palette::DIM, Align::Right);
        c.level_bar(x + 14.0, y + 38.0, w - 28.0, 14.0, frac, col);
        c.text(FontId::Sans, &format!("已用 {:.1}%", frac * 100.0), x + 14.0, y + 70.0, 11.0, palette::TEXT, Align::Left);
    } else {
        c.text(FontId::Sans, "本月套餐", x + 14.0, y + 30.0, 11.0, palette::DIM, Align::Left);
        c.text(FontId::Sans, "固件未设置流量上限", x + 14.0, y + 56.0, 12.0, palette::TEXT, Align::Left);
    }
    c.text(FontId::Sans, &format!("每月 {} 号结算", s.reset_day), x + w - 92.0, y + 70.0, 11.0, palette::DIM, Align::Right);
    hits.push((Action::ResetDay(-1), button(c, x + w - 84.0, y + 56.0, 30.0, 24.0, "-", Rgba(255, 255, 255, 28))));
    hits.push((Action::ResetDay(1), button(c, x + w - 48.0, y + 56.0, 30.0, 24.0, "+", Rgba(255, 255, 255, 28))));

    c.page_dots(160.0, 462.0, pages, page);
    hits
}

/// "↓ 3.2 GB　↑ 241 MB" in one line, under a total.
fn split(c: &mut Canvas, x: f32, y: f32, rx: f64, tx: f64) {
    let (rv, ru) = bytes(rx);
    let (tv, tu) = bytes(tx);
    let down = format!("↓ {rv} {ru}");
    let w = c.text(FontId::Sans, &down, x, y, 10.0, palette::MINT, Align::Left);
    c.text(FontId::Sans, &format!("↑ {tv} {tu}"), x + w + 10.0, y, 10.0, palette::AMBER, Align::Left);
}
