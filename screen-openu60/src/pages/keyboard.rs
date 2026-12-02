//! On-screen password keyboard for the 320x480 panel.
//!
//! Layout: a title, the password field, then four letter rows and a bottom bar
//! (shift, space, delete, cancel, connect). Digits share the top row so a normal
//! Wi-Fi passphrase needs no separate page.
//!
//! `Layout::new()` is the single source of truth: `draw()` paints from it and the
//! tap handler resolves touches through the same rectangles, so the two cannot
//! drift apart.

use crate::gfx::{palette, Align, Canvas, FontId, Rgba};

pub const KEY_H: f32 = 40.0;
pub const GAP: f32 = 4.0;
pub const PAD: f32 = 6.0;
/// First key row; the title and the field sit above it.
pub const TOP: f32 = 188.0;

/// Rows of keys, top to bottom. Lowercase; shift uppercases what it types.
pub const ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Char(char),
    Shift,
    Space,
    Delete,
    Cancel,
    Ok,
}

pub struct Layout {
    /// x, y, w, h, key — every key including the bottom bar.
    pub keys: Vec<(f32, f32, f32, f32, Key)>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

impl Layout {
    pub fn new() -> Self {
        let mut keys = Vec::new();
        for (r, row) in ROWS.iter().enumerate() {
            let y = TOP + r as f32 * (KEY_H + GAP);
            let n = row.chars().count() as f32;
            let w = (320.0 - 2.0 * PAD - (n - 1.0) * GAP) / n;
            for (i, ch) in row.chars().enumerate() {
                keys.push((PAD + i as f32 * (w + GAP), y, w, KEY_H, Key::Char(ch)));
            }
        }
        // Bottom bar: shift | space | delete | cancel | connect.
        let y = TOP + 4.0 * (KEY_H + GAP);
        let small = 40.0;
        let cancel_w = 54.0;
        let ok_w = 62.0;
        let space_w = 320.0 - 2.0 * PAD - small * 2.0 - cancel_w - ok_w - 4.0 * GAP;
        let mut x = PAD;
        keys.push((x, y, small, KEY_H, Key::Shift));
        x += small + GAP;
        keys.push((x, y, space_w, KEY_H, Key::Space));
        x += space_w + GAP;
        keys.push((x, y, small, KEY_H, Key::Delete));
        x += small + GAP;
        keys.push((x, y, cancel_w, KEY_H, Key::Cancel));
        x += cancel_w + GAP;
        keys.push((x, y, ok_w, KEY_H, Key::Ok));
        Self { keys }
    }

    /// The key under a point, if any.
    pub fn hit(&self, x: f32, y: f32) -> Option<Key> {
        self.keys
            .iter()
            .find(|(kx, ky, kw, kh, _)| x >= *kx && x <= kx + kw && y >= *ky && y <= ky + kh)
            .map(|(_, _, _, _, k)| *k)
    }

    /// Bottom edge of the last row.
    pub fn bottom() -> f32 {
        TOP + 5.0 * (KEY_H + GAP)
    }
}

/// Paints the keyboard. `text` is shown as dots; `title` names the network.
pub fn draw(c: &mut Canvas, title: &str, text: &str, shift: bool) {
    c.rect(0.0, 0.0, 320.0, 480.0, Rgba(8, 11, 18, 246));
    c.text(FontId::Sans, title, 160.0, 54.0, 15.0, palette::TEXT, Align::Center);
    c.glass(16.0, 74.0, 288.0, 50.0, 14.0);
    let shown = if text.is_empty() { "输入密码".to_string() } else { "●".repeat(text.chars().count().min(24)) };
    let col = if text.is_empty() { palette::FAINT } else { palette::TEXT };
    c.text(FontId::Sans, &shown, 30.0, 106.0, 16.0, col, Align::Left);
    c.text(FontId::Sans, "⇧ 切换大小写 · ⌫ 删除", 160.0, 156.0, 10.0, palette::FAINT, Align::Center);

    for (x, y, w, h, k) in &Layout::new().keys {
        let (label, fill, fg, size) = match k {
            Key::Char(ch) => (
                if shift { ch.to_ascii_uppercase().to_string() } else { ch.to_string() },
                Rgba(255, 255, 255, 32),
                palette::TEXT,
                16.0,
            ),
            Key::Shift => ("⇧".into(), Rgba(255, 255, 255, 22), if shift { palette::SKY } else { palette::TEXT }, 14.0),
            Key::Delete => ("⌫".into(), Rgba(255, 255, 255, 22), palette::TEXT, 14.0),
            Key::Space => ("空格".into(), Rgba(255, 255, 255, 22), palette::TEXT, 12.0),
            Key::Cancel => ("取消".into(), Rgba(255, 255, 255, 18), palette::DIM, 12.0),
            Key::Ok => ("连接".into(), palette::BLUE, palette::WHITE, 13.0),
        };
        c.rrect(*x, *y, *w, *h, 8.0, fill);
        c.text(FontId::Sans, &label, x + w / 2.0, y + h / 2.0 + 5.0, size, fg, Align::Center);
    }
}
