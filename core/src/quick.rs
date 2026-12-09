// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The quick menu: up to 10 menu rows the player picks (Q on the keyboard, X on a controller, on any
//! row), opened straight from the game with one F-key or one controller combo, like the first person
//! hotkey. The rows work there exactly as in their own section.

use crate::hotkey::{PAD_ACT, PAD_CHOICES, PAD_FP};
use crate::lang::tr;
use crate::menu::{KEY_ACT, KEY_OPEN};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};

pub const MAX: usize = 10;

static ITEMS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// The F-key that opens the quick menu; 0 = none.
pub static KEY: AtomicU16 = AtomicU16::new(0);
/// The controller combo that opens the quick menu; 0 = none.
pub static PAD: AtomicU32 = AtomicU32::new(0);
static HELD: AtomicBool = AtomicBool::new(false);

/// Off, then F1 to F12.
pub const KEYS: [u16; 13] = [0, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x7b];

/// The rows on the quick menu, in the order they were added.
pub fn items() -> Vec<usize> {
    ITEMS.lock().unwrap().clone()
}

pub fn contains(row: usize) -> bool {
    ITEMS.lock().unwrap().contains(&row)
}

#[derive(Debug, PartialEq)]
pub enum Toggled {
    /// Added; how many rows the quick menu holds now.
    Added(usize),
    Removed,
    Full,
}

/// Adds `row` to the quick menu, or takes it off when it is there already.
pub fn toggle(row: usize) -> Toggled {
    let mut v = ITEMS.lock().unwrap();
    if let Some(p) = v.iter().position(|&i| i == row) {
        v.remove(p);
        Toggled::Removed
    } else if v.len() >= MAX {
        Toggled::Full
    } else {
        v.push(row);
        Toggled::Added(v.len())
    }
}

pub fn clear() {
    ITEMS.lock().unwrap().clear();
}

/// Whether the quick menu has an F-key or a controller combo to open it.
pub fn has_trigger() -> bool {
    KEY.load(Ordering::Relaxed) != 0 || PAD.load(Ordering::Relaxed) != 0
}

/// The quick menu's F-key is `vk` (so the menu keys skip it).
pub fn key_used(vk: u16) -> bool {
    vk != 0 && KEY.load(Ordering::Relaxed) == vk
}

/// The quick menu's combo is `mask` (so the other combos skip it).
pub fn pad_used(mask: u32) -> bool {
    mask != 0 && PAD.load(Ordering::Relaxed) == mask
}

fn key_free(vk: u16) -> bool {
    vk == 0 || ![KEY_OPEN.load(Ordering::Relaxed), KEY_ACT.load(Ordering::Relaxed), crate::hotkey::KEY_FP.load(Ordering::Relaxed)].contains(&vk)
}

/// Not the first person or prompt combo (the combo that opens the quick menu then does nothing).
pub fn pad_free(mask: u32) -> bool {
    mask == 0 || ![PAD_FP.load(Ordering::Relaxed), PAD_ACT.load(Ordering::Relaxed), crate::hotkey::PAD_OPEN.load(Ordering::Relaxed)].contains(&mask)
}

fn step<T: Copy>(list: &[T], at: usize, fwd: bool, free: impl Fn(T) -> bool) -> usize {
    let n = list.len();
    let mut k = at;
    for _ in 0..n {
        k = (k + if fwd { 1 } else { n - 1 }) % n;
        if free(list[k]) {
            break;
        }
    }
    k
}

pub fn key_at() -> usize {
    KEYS.iter().position(|&k| k == KEY.load(Ordering::Relaxed)).unwrap_or(0)
}

pub fn pad_at() -> usize {
    PAD_CHOICES.iter().position(|c| c.0 == PAD.load(Ordering::Relaxed)).unwrap_or(0)
}

pub fn key_label() -> String {
    match KEY.load(Ordering::Relaxed) {
        0 => tr("Off").into(),
        vk => format!("F{}", vk.saturating_sub(0x6f)),
    }
}

pub fn pad_label() -> String {
    crate::hotkey::pad_label(pad_at())
}

pub fn step_key(fwd: bool) -> String {
    let k = step(&KEYS, key_at(), fwd, key_free);
    KEY.store(KEYS[k], Ordering::Relaxed);
    key_label()
}

pub fn step_pad(fwd: bool) -> String {
    let masks: Vec<u32> = PAD_CHOICES.iter().map(|c| c.0).collect();
    let k = step(&masks, pad_at(), fwd, pad_free);
    PAD.store(masks[k], Ordering::Relaxed);
    pad_label()
}

/// The quick menu's F-key went down since the last call (game in front, not a menu key).
pub fn key_pressed() -> bool {
    let key = KEY.load(Ordering::Relaxed);
    let down = key != 0 && key_free(key) && crate::pressed(key);
    if down {
        !HELD.swap(true, Ordering::Relaxed)
    } else {
        HELD.store(false, Ordering::Relaxed);
        false
    }
}

pub fn to_settings() -> String {
    let v: Vec<String> = items().iter().map(usize::to_string).collect();
    format!("quick_menu={}\nquick_key={:x}\nquick_pad={:x}\n", v.join(","), KEY.load(Ordering::Relaxed), PAD.load(Ordering::Relaxed))
}

/// `valid` says which rows may be on the quick menu.
pub fn from_settings(text: &str, valid: impl Fn(usize) -> bool) {
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(str::trim);
    if let Some(v) = get("quick_menu") {
        let mut rows: Vec<usize> = Vec::new();
        for i in v.split(',').filter_map(|x| x.trim().parse().ok()) {
            if valid(i) && !rows.contains(&i) && rows.len() < MAX {
                rows.push(i);
            }
        }
        *ITEMS.lock().unwrap() = rows;
    }
    let key = get("quick_key").and_then(|x| u16::from_str_radix(x, 16).ok()).filter(|k| KEYS.contains(k) && key_free(*k)).unwrap_or(0);
    let pad = get("quick_pad").and_then(|x| u32::from_str_radix(x, 16).ok()).filter(|p| PAD_CHOICES.iter().any(|c| c.0 == *p) && pad_free(*p)).unwrap_or(0);
    KEY.store(key, Ordering::Relaxed);
    PAD.store(pad, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::{PAD_DPAD_DOWN, PAD_LB};

    #[test]
    fn toggle_steps_and_settings_round_trip() {
        clear();
        KEY.store(0, Ordering::Relaxed);
        PAD.store(0, Ordering::Relaxed);
        for k in 0..MAX {
            assert_eq!(toggle(500 + k), Toggled::Added(k + 1));
        }
        assert_eq!(toggle(9), Toggled::Full);
        assert_eq!(toggle(503), Toggled::Removed);
        assert_eq!(toggle(9), Toggled::Added(MAX));
        assert!(contains(9) && !contains(503));
        assert_eq!(items().last(), Some(&9));

        // F1 is free; the menu keys (F8, F6) and the first person key (F5) are skipped.
        assert_eq!(step_key(true), "F1");
        assert_eq!(KEYS[step(&KEYS, 4, true, key_free)], 0x76);
        assert_eq!(step_key(false), crate::lang::tr("Off"));
        assert!(!has_trigger());
        step_pad(true);
        assert_eq!(PAD.load(Ordering::Relaxed), PAD_LB | PAD_DPAD_DOWN);
        assert!(has_trigger() && pad_used(PAD_LB | PAD_DPAD_DOWN) && !key_used(0x70));
        KEY.store(0x72, Ordering::Relaxed);

        let saved = to_settings();
        clear();
        KEY.store(0, Ordering::Relaxed);
        PAD.store(0, Ordering::Relaxed);
        from_settings(&format!("other=1\n{saved}"), |_| true);
        assert_eq!(to_settings(), saved);
        from_settings("quick_menu=7,999,7,26\nquick_key=75\nquick_pad=2", |i| i != 999);
        assert_eq!(items(), [7, 26], "unknown and repeated rows are dropped");
        assert_eq!((KEY.load(Ordering::Relaxed), PAD.load(Ordering::Relaxed)), (0, 0), "F6 is the prompt key; D-pad down alone is no combo");
        clear();
    }
}
