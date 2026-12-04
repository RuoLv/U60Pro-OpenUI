//! Raw evdev readers: the Sitronix touchscreen (event3) and the PMIC power key (event0).
//! Neither is grabbed, so the stock touch bridge and key daemon keep working.

use std::fs::OpenOptions;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::gfx::{H, W};

pub const TOUCH_DEV: &str = "/dev/input/event3";
pub const POWER_DEV: &str = "/dev/input/event0";
const KEY_POWER: u16 = 116;

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Down(f32, f32),
    Move(f32, f32),
    Up(f32, f32),
    /// Power key released after `ms` milliseconds.
    Power(u64),
}

fn records(dev: &str, mut on: impl FnMut(u16, u16, i32)) {
    let Ok(mut f) = OpenOptions::new().read(true).custom_flags(0).open(dev) else {
        eprintln!("[screen] cannot open {dev}");
        return;
    };
    let mut buf = [0u8; 24 * 64];
    loop {
        let n = match f.read(&mut buf) {
            Ok(n) if n > 0 => n,
            _ => return,
        };
        for ev in buf[..n].chunks_exact(24) {
            on(
                u16::from_le_bytes([ev[16], ev[17]]),
                u16::from_le_bytes([ev[18], ev[19]]),
                i32::from_le_bytes([ev[20], ev[21], ev[22], ev[23]]),
            );
        }
    }
}

/// Touch thread: one finger, coordinates rotated to match the upside-down panel.
pub fn touch(tx: Sender<Event>, rotate: bool) {
    let (mut x, mut y, mut down, mut was_down) = (0i32, 0i32, false, false);
    records(TOUCH_DEV, |typ, code, val| match (typ, code) {
        (3, 0x35) => x = val,
        (3, 0x36) => y = val,
        (1, 0x14a) => down = val != 0,
        (0, 0) => {
            let (fx, fy) = if rotate { ((W as i32 - 1 - x) as f32, (H as i32 - 1 - y) as f32) } else { (x as f32, y as f32) };
            let ev = match (was_down, down) {
                (false, true) => Some(Event::Down(fx, fy)),
                (true, true) => Some(Event::Move(fx, fy)),
                (true, false) => Some(Event::Up(fx, fy)),
                _ => None,
            };
            was_down = down;
            if let Some(e) = ev {
                let _ = tx.send(e);
            }
        }
        _ => {}
    });
}

/// A hold this long fires the long-press event *while the key is still down*, so
/// the power menu (or the stock-to-our-screen switch) opens without waiting for
/// the release. Keep in sync with `MENU_MS` in main.rs.
const HOLD_FIRE_MS: u64 = 1000;

/// Power key thread: reports short presses on release, and long presses as soon
/// as they reach `HOLD_FIRE_MS`. A press that reaches that point reports once and
/// is not reported again on release.
pub fn power(tx: Sender<Event>) {
    let mut pressed: Option<Instant> = None;
    let mut fired = false;
    records(POWER_DEV, |typ, code, val| {
        if typ != 1 || code != KEY_POWER {
            return;
        }
        match val {
            1 => {
                pressed = Some(Instant::now());
                fired = false;
            }
            0 => {
                let Some(t) = pressed.take() else { return };
                if !fired {
                    let _ = tx.send(Event::Power(t.elapsed().as_millis() as u64));
                }
                fired = false;
            }
            _ => {}
        }
    });
}

/// Same as `power`, but also emits the hold event by itself. `records` blocks on
/// the device, so the timer runs on its own thread.
pub fn power_with_hold(tx: Sender<Event>) {
    let down: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
    {
        let down = Arc::clone(&down);
        let tx = tx.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let mut slot = down.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(t) = *slot {
                if t.elapsed().as_millis() as u64 >= HOLD_FIRE_MS {
                    *slot = None;
                    drop(slot);
                    let _ = tx.send(Event::Power(HOLD_FIRE_MS));
                }
            }
        });
    }
    records(POWER_DEV, |typ, code, val| {
        if typ != 1 || code != KEY_POWER {
            return;
        }
        let mut slot = down.lock().unwrap_or_else(|e| e.into_inner());
        match val {
            1 => *slot = Some(Instant::now()),
            0 => {
                if let Some(t) = slot.take() {
                    // Not yet a hold: report the short press now that it ended.
                    let _ = tx.send(Event::Power(t.elapsed().as_millis() as u64));
                }
            }
            _ => {}
        }
    });
}
