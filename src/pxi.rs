//! PixArt mice of the Qt drivers with PXICtrl3169.dll (M709-1, 093a:2534; decompile
//! ghidra/out/pxi3169.c, tools/re/fleet/NOTES.md "PixArt"). The mouse runs from a 0x2000-byte
//! EEPROM that holds register writes as (register, value) byte pairs: the driver reads all of
//! it, rebuilds it from its JSON (FUN_1001ae70) and writes it back. This app reads the header
//! and the three profile blocks and rewrites only the 8-byte rows whose values changed.
//! Access: 12-byte feature report 5 `05 OP BANK_lo BANK_hi REG(4, LE) VALUE(4, LE)`, OP 1 write,
//! 0 read (then GET feature 5, value from byte 8; then `05 01 00..` releases the bus).
//! EEPROM (FUN_10015940 / FUN_10015a50 around the transfer, bank 2 registers):
//!   open: 2e = 0, 28 &= 0x83, 34 &= ~1, 16 = 0x1a      close: 16 = 0x1e, 34 |= 1
//!   read 8 at A (FUN_100155f0): 36 = A lo, 37 = A hi, 33 = 0x10, 33 = 0x18, then
//!     `05 00 06 00 40 ..` and GET: the 8 bytes from byte 4
//!   write 8 at A (FUN_100157b0): 36, 37 as above, `05 01 06 D7 D0 D1 D2 D3 D4 D5 D6 00`,
//!     33 = 0x10, 33 = 0x14
//! [4..8] = XOR of the u32 words 0x100..0x2000. Header: [0xb] & 3 = active profile. Profile p
//! at 0x300 + 0x100 p, values at odd addresses (FUN_1001bce0 / FUN_1001ae70):
//!   DPI i = (hi << 4 | lo) * 100 + 100, lo = the low nibble of 0x73 + 2 i, hi 3 bits (see `HI`),
//!   its colour index in the high nibble; [0x7f] >> 6 = DPI count - 3; [0xa3] & 7 default
//!   DPI (also at 0xc3); [0xad] bits 3-4 = report rate ^ 3 (also at 0xcd); [0xab] & 7 the DPI
//!   LED mode (also at 0xcb; JSON BreathingMode, FUN_1001bce0 / FUN_1001ae70).
//!   Buttons 3..10: 13-bit codes, LSB first, in the values of 0x33, 0x35 .. 0x45, 0x4b, 0x4d,
//!   0x4f; button 11 in 0x47 and 0x49 (buttons 0-2 are fixed). Code (the driver's maps
//!   DAT_100cc0d0..e8): mods << 8 | HID usage, 0x1000 | consumer usage, 0x18xx mouse functions;
//!   0 = a macro when a macro's button mask (0x51..0x6d) is 1 << button, else disabled.
//! Device bytes per button here: [code lo, code hi, macro + 1 or 0, 0]; buttons 0-2 [0xff, n, 0, 0].

use crate::device::{Device, DeviceConfig, DeviceProfile, MACRO_SLOT, MACRO_SLOTS};
use crate::model::Func;

const ID: u8 = 5;
const LEN: usize = 12;
/// EEPROM bytes this app reads: the header and the three profile blocks.
pub const SIZE: usize = 0x600;
const PROFILES: usize = 3;
const STAGES: usize = 5;
const LEVELS: usize = 6;

/// Value bytes of buttons 3..10 (13 bits each, LSB first).
const STREAM: [usize; 13] = [0x33, 0x35, 0x37, 0x39, 0x3b, 0x3d, 0x3f, 0x41, 0x43, 0x45, 0x4b, 0x4d, 0x4f];
/// DPI level i: high 3 bits as (byte, shift) pairs, low bit first.
const HI: [[(usize, u8); 3]; LEVELS] = [
    [(0x7f, 3), (0x7f, 4), (0x7f, 5)],
    [(0x7f, 0), (0x7f, 1), (0x7f, 2)],
    [(0x89, 1), (0x89, 2), (0x89, 3)],
    [(0x8b, 2), (0x8b, 3), (0x8b, 4)],
    [(0x8b, 0), (0x8b, 1), (0x8d, 7)],
    [(0x8f, 2), (0x8f, 3), (0x8f, 4)],
];
/// Register bytes FUN_1001ae70 writes in every profile block: checked before a write.
const REGS: [(usize, u8); 20] = [
    (0x32, 0x1c), (0x34, 0x1d), (0x36, 0x1e), (0x38, 0x1f), (0x3a, 0x21), (0x3c, 0x22), (0x3e, 0x31),
    (0x40, 0x4a), (0x42, 0x51), (0x44, 0x56), (0x46, 0x7a), (0x48, 0x7b), (0x4a, 0x7c), (0x4c, 0x7d),
    (0x4e, 0x7e), (0x72, 0x11), (0x7e, 0x17), (0xa2, 0x3c), (0xac, 0x5e), (0xcc, 0x5e),
];
/// The driver's mouse functions (group 1 and 4 maps).
const MOUSE: [(Func, u16); 9] = [
    (Func::Back, 0x1800),
    (Func::Forward, 0x1801),
    (Func::Dpi(1), 0x1808),
    (Func::Dpi(2), 0x1809),
    (Func::Dpi(3), 0x180a),
    (Func::ProfileSwitch, 0x181d),
    (Func::Rate(1), 0x1814),
    (Func::LightSwitch, 0x1807),
    (Func::Disabled, 0),
];

fn block(p: usize) -> usize {
    0x300 + 0x100 * p
}

fn bits(e: &[u8], at: &[usize], from: usize, n: usize) -> u32 {
    (0..n).fold(0, |v, i| v | ((e[at[(from + i) / 8]] >> ((from + i) % 8)) as u32 & 1) << i)
}

fn set_bits(e: &mut [u8], at: &[usize], from: usize, n: usize, v: u32) {
    for i in 0..n {
        let (o, b) = (at[(from + i) / 8], (from + i) % 8);
        e[o] = e[o] & !(1 << b) | (((v >> i) & 1) as u8) << b;
    }
}

/// Code of button `n` (3..11) of the profile block at `b`.
pub fn code(e: &[u8], b: usize, n: usize) -> u16 {
    let at: Vec<usize> = if n == 11 { vec![b + 0x47, b + 0x49] } else { STREAM.iter().map(|o| b + o).collect() };
    let from = if n == 11 { 0 } else { (n - 3) * 13 };
    bits(e, &at, from, 13) as u16
}

pub fn set_code(e: &mut [u8], b: usize, n: usize, v: u16) {
    let at: Vec<usize> = if n == 11 { vec![b + 0x47, b + 0x49] } else { STREAM.iter().map(|o| b + o).collect() };
    let from = if n == 11 { 0 } else { (n - 3) * 13 };
    set_bits(e, &at, from, 13, v as u32);
}

/// Button mask of macro `j` (FUN_1001e020).
fn macro_mask(e: &[u8], b: usize, j: usize) -> u16 {
    let (lo, hi) = (b + 0x51 + 6 * (j / 2) + 2 * (j % 2), b + 0x55 + 6 * (j / 2));
    let h = if j % 2 == 0 { e[hi] >> 4 } else { e[hi] & 0xf };
    (h as u16) << 8 | e[lo] as u16
}

fn clear_macro(e: &mut [u8], b: usize, j: usize) {
    let (lo, hi) = (b + 0x51 + 6 * (j / 2) + 2 * (j % 2), b + 0x55 + 6 * (j / 2));
    e[lo] = 0;
    e[hi] &= if j % 2 == 0 { 0x0f } else { 0xf0 };
}

/// DPI register (cpi / 100 - 1) of level `i`.
pub fn level(e: &[u8], b: usize, i: usize) -> u8 {
    let hi = HI[i].iter().enumerate().fold(0, |v, (k, &(o, s))| v | (e[b + o] >> s & 1) << k);
    hi << 4 | e[b + 0x73 + 2 * i] & 0xf
}

pub fn set_level(e: &mut [u8], b: usize, i: usize, v: u8) {
    let o = b + 0x73 + 2 * i;
    e[o] = e[o] & 0xf0 | v & 0xf;
    for (k, &(o, s)) in HI[i].iter().enumerate() {
        e[b + o] = e[b + o] & !(1 << s) | (v >> (4 + k) & 1) << s;
    }
}

#[cfg(test)]
pub fn checksum(e: &[u8]) -> u32 {
    e[0x100..].chunks(4).fold(0, |s, w| s ^ u32::from_le_bytes(w.try_into().unwrap()))
}

pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    let c = match f {
        Func::Key(k) => crate::device::key_usage(k)? as u16,
        Func::Combo(spec) => {
            let parts: Vec<&str> = spec.split('+').collect();
            let (key, mods) = parts.split_last()?;
            let mut mask = 0u16;
            for m in mods {
                mask |= crate::device::combo_mask(m)? as u16;
            }
            mask << 8 | crate::device::key_usage(key)? as u16
        }
        Func::Media(i) => 0x1000 | *crate::du::MEDIA.get((*i as usize).checked_sub(1)?)?,
        Func::Raw(b) => return Some(*b),
        f => MOUSE.iter().find(|(m, _)| m == f)?.1,
    };
    Some([c as u8, (c >> 8) as u8, 0, 0])
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    if b[0] == 0xff {
        return [Func::Click, Func::Menu, Func::Middle].get(b[1] as usize).cloned();
    }
    if b[2] != 0 {
        return None; // a macro of the mouse's own
    }
    let c = b[0] as u16 | (b[1] as u16) << 8;
    if let Some((f, _)) = MOUSE.iter().find(|(_, m)| *m == c) {
        return Some(f.clone());
    }
    Some(match c >> 8 {
        0 => Func::Key(crate::device::usage_key(c as u8)),
        0x10..=0x1f if c < 0x1800 => Func::Media(crate::du::MEDIA.iter().position(|&m| m == c & 0xfff)? as u8 + 1),
        m @ 1..=0xf => {
            let mut spec = String::new();
            for (bit, name) in [(1, "CTRL"), (2, "SHIFT"), (4, "ALT"), (8, "WIN")] {
                if m & bit != 0 {
                    spec.push_str(name);
                    spec.push('+');
                }
            }
            spec.push_str(&crate::device::usage_key(c as u8));
            Func::Combo(spec)
        }
        _ => return None,
    })
}

fn rate_ms(r: u8) -> u8 {
    [8, 4, 2, 1][r as usize & 3]
}

/// The DPI LED modes: BreathingMode = the index in the exe's QML combo (DPILedSet:
/// iListLED_effect[profile], written as is by the setter at 0x4397d0; default 1).
pub static LIGHT: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        crate::compx::led_mode(0, "DPI Breathing+Segment Colors Cycler", false, false, false),
        crate::compx::led_mode(1, "Current DPI LED Breathing", false, false, false),
        crate::compx::led_mode(2, "Rainbow", false, false, false),
        crate::compx::led_mode(3, "DPI LED Always ON", false, false, false),
        crate::compx::led_mode(4, "LED OFF", false, false, false),
    ],
    light: &[],
    speed: &[],
};

/// Device bytes [mode, 1] (`decode`) -> the window's lighting.
pub fn lights_to_profile(led: &[u8; 7], p: &mut crate::model::Profile) {
    if led[1] == 0 {
        return;
    }
    if let Some(i) = LIGHT.modes.iter().position(|m| m.hw == led[0]) {
        p.lights_known = true;
        p.light_mode = i;
    }
}

pub fn lights_from_profile(p: &crate::model::Profile, led: &mut [u8; 7]) {
    if let (true, Some(m)) = (p.lights_known, LIGHT.modes.get(p.light_mode)) {
        led[0] = m.hw;
        led[1] = 1;
    }
}

/// The UI profile of profile `p` of the EEPROM image `e`.
pub fn decode(model: &crate::models::Model, e: &[u8], p: usize) -> DeviceProfile {
    let b = block(p);
    let n = ((e[b + 0x7f] >> 6) as usize + 3).min(STAGES);
    let mut stages = [[0u8; 5]; 5];
    for (i, s) in stages.iter_mut().enumerate() {
        let v = level(e, b, i);
        *s = [(i < n) as u8, v, 0, v, 0];
    }
    let buttons = (0..model.slot_count())
        .map(|i| {
            let k = model.slot(i).off as usize;
            if k < 3 {
                return [0xff, k as u8, 0, 0];
            }
            let c = code(e, b, k);
            let m = if c == 0 { (0..10).find(|&j| macro_mask(e, b, j) == 1 << k).map_or(0, |j| j as u8 + 1) } else { 0 };
            [c as u8, (c >> 8) as u8, m, 0]
        })
        .collect();
    DeviceProfile {
        stage: (e[b + 0xa3] & 7).min(n as u8 - 1),
        stages,
        polling_ms: rate_ms(!(e[b + 0xad] >> 3) & 3),
        buttons,
        led: [e[b + 0xab] & 7, 1, 0, 0, 0, 0, 0],
        image: Vec::new(),
    }
}

/// `e` with profile `p` set to `q` (fields the UI did not change keep their bytes).
pub fn encode(model: &crate::models::Model, e: &[u8], p: usize, q: &DeviceProfile) -> Vec<u8> {
    let mut e = e.to_vec();
    let b = block(p);
    let cur = decode(model, &e, p);
    if q.polling_ms != cur.polling_ms {
        let r = [8, 4, 2, 1].iter().position(|&m| m == q.polling_ms).unwrap_or(3) as u8;
        for o in [0xad, 0xcd] {
            e[b + o] = e[b + o] & 0xe7 | (r ^ 3) << 3;
        }
    }
    if q.led[1] != 0 && q.led[0] != cur.led[0] {
        for o in [0xab, 0xcb] {
            e[b + o] = e[b + o] & 0xf8 | q.led[0] & 7;
        }
    }
    if q.stages != cur.stages || q.stage != cur.stage {
        // the mouse cycles through the first N levels (3..6): enabled ones go first
        let on: Vec<usize> = (0..STAGES).filter(|&i| q.stages[i][0] != 0).collect();
        let on = if on.is_empty() { vec![q.stage as usize] } else { on };
        let cur_i = on.iter().position(|&i| i == q.stage as usize).unwrap_or(0);
        let mut vals: Vec<u8> = on.iter().map(|&i| q.stages[i][1].min(0x7f)).collect();
        for i in 0..STAGES {
            if !on.contains(&i) {
                vals.push(q.stages[i][1].min(0x7f));
            }
        }
        for (i, &v) in vals.iter().enumerate() {
            set_level(&mut e, b, i, v);
        }
        let n = on.len().clamp(3, LEVELS) as u8;
        e[b + 0x7f] = e[b + 0x7f] & 0x3f | (n - 3) << 6;
        for o in [0xa3, 0xc3] {
            e[b + o] = e[b + o] & 0xf8 | cur_i as u8;
        }
    }
    for (i, (nb, ob)) in q.buttons.iter().zip(&cur.buttons).enumerate() {
        let k = model.slot(i).off as usize;
        if k < 3 || nb == ob || nb[0] == 0xff || nb[2] & 0x80 != 0 {
            continue;
        }
        if nb[2] != 0 {
            // a slot `number_macros` gave the app's macro
            set_code(&mut e, b, k, 0);
            for j in 0..MACROS {
                if macro_mask(&e, b, j) == 1 << k {
                    clear_macro(&mut e, b, j);
                }
            }
            set_macro(&mut e, b, nb[2] as usize - 1, k);
            continue;
        }
        let c = nb[0] as u16 | (nb[1] as u16) << 8;
        set_code(&mut e, b, k, c & 0x1fff);
        for j in 0..10 {
            if macro_mask(&e, b, j) == 1 << k {
                clear_macro(&mut e, b, j);
            }
        }
    }
    e
}

// ------------------------------------------------------------------ macros
//
// FUN_10016370 lays each macro of the driver's list out in its settings struct as 2-byte pairs:
// a play count (big-endian, 0 = 1), then one pair an event: release << 7 | delay / 10, code
// (HID usage, 0xe0 + bit for a modifier, 0xf0 + bit for a mouse button), a delay from 1270 ms on
// as 0x7f and the next pair (delay / 10, big-endian). FUN_1001ae70 then compiles every one of the
// ten into a program of register writes in the EEPROM (`macro_area`, held byte for byte to the
// driver under emulation): macro j at 0x900 + 0x100 j (j < 6, 14 events), 0xf00 + 0x200 (j - 6)
// (30), 0x1300 + 0x400 (j - 8) (62): a header (start, end, count), 16 bytes an event (timer =
// delay + 10 ms, then the event's registers between two writes of register 0x50, whose low bit
// flips and whose other bits carry over from one macro to the next) and a trailer with the
// name. A button plays macro j when its code is 0 and the profile's mask of j is its bit. There
// is one play mode: N times.

pub const MACRO_AREA: std::ops::Range<usize> = 0x900..0x1b00;
pub const MACROS: usize = 10;

/// Macro j's (header address, events, pairs, trailer address).
fn macro_slot(j: usize) -> (usize, usize, usize, usize) {
    match j {
        0..=5 => (0x900 + 0x100 * j, 0xe, 0x78, 0x9f0 + 0x100 * j),
        6 | 7 => (0xf00 + 0x200 * (j - 6), 0x1e, 0x78, 0x10f0 + 0x200 * (j - 6)),
        _ => (0x1300 + 0x400 * (j - 8), 0x3e, 0xf8, 0x16f0 + 0x400 * (j - 8)),
    }
}

/// The ten macros (their struct pairs and 8-byte names) as FUN_1001ae70 compiles them into
/// `MACRO_AREA`, starting from register 0x50 state `t`; with the state it leaves.
pub fn macro_area(src: &[(Vec<u8>, [u8; 8])], mut t: u8) -> (Vec<u8>, u8) {
    let mut e = vec![0xffu8; MACRO_AREA.len()];
    let at0 = MACRO_AREA.start;
    for j in 0..MACROS {
        let (h, cap, npairs, tr) = macro_slot(j);
        let (h, tr) = (h - at0, tr - at0);
        let empty = (Vec::new(), [0u8; 8]);
        let (s, name) = src.get(j).unwrap_or(&empty);
        let pr = |k: usize| (s.get(2 * k).copied().unwrap_or(0), s.get(2 * k + 1).copied().unwrap_or(0));
        e[tr + 8..tr + 16].copy_from_slice(name);
        // the driver points the program at its slot from 0x9f0 + 0x100 j, whatever the slot
        let p31 = 0x9f0 + 0x100 * j;
        let (start, end) = ((p31 - 0xe0) / 8, (p31 - 8) / 8);
        let c = (pr(0).0 as usize) << 8 | pr(0).1 as usize;
        let n = c.saturating_sub(1);
        e[h..h + 16].copy_from_slice(&[0x7f, 2, 0x70, 0, 0x73, 0x60, 0x71, start as u8, 0x72, end as u8, 0x29,
            ((start >> 8) << 4 | (end >> 8) & 0xf) as u8, 0x70, n as u8 | 0x80, 0x73, (n >> 7) as u8 & 0x1f | 0x60]);
        let (mut held, mut mods, mut btn, mut ev, mut at, mut k) = ([0u8; 6], 0u8, 0u8, 0, h + 0x10, 1);
        while k < npairs && ev < cap {
            let (b0, code) = pr(k);
            let delay = |k: &mut usize| -> u16 {
                let d = (b0 & 0x7f) as u16 * 10;
                if d != 0x4f6 {
                    return d;
                }
                *k += 1;
                let (hi, lo) = pr(*k);
                (u16::from_be_bytes([hi, lo]).wrapping_mul(10)).min(60000)
            };
            let up = b0 & 0x80 != 0;
            let mid: Option<(u16, [u8; 4])> = match code {
                0..=3 => None,
                4..=0xdf if up => held.iter().position(|&x| x == code).map(|i| {
                    held[i] = 0;
                    (delay(&mut k), [0x0d - i as u8, 0, 0xff, 0xff])
                }),
                4..=0xdf => (!held.contains(&code)).then(|| {
                    let i = held.iter().position(|&x| x == 0).unwrap_or(0);
                    held[i] = code;
                    (delay(&mut k), [0x0d - i as u8, code, 0xff, 0xff])
                }),
                0xe0..=0xe7 => {
                    mods = if up { mods & !(1 << (code & 0xf)) } else { mods | 1 << (code & 0xf) };
                    Some((delay(&mut k), [0x52, mods, 0xff, 0xff]))
                }
                0xf0..=0xf4 => {
                    btn = if up { btn & !(1 << (code & 0xf)) } else { btn | 1 << (code & 0xf) };
                    let d = delay(&mut k).wrapping_add(10);
                    let r = btn.reverse_bits();
                    let low = ((r << 4) ^ (t & 0xfe)) & 0x7f;
                    let nt = low ^ (r << 4);
                    e[at..at + 16].copy_from_slice(&[0x6d, d as u8, 0x6e, (d >> 8) as u8, 0x6a, 0x48, 0x6a, 0x40,
                        0x50, t & 0xfe, 0x4f, r >> 4, 0x50, nt, 0x50, nt | 1]);
                    (t, at, ev) = (nt | 1, at + 16, ev + 1);
                    None
                }
                _ => None,
            };
            if let Some((d, m)) = mid {
                let d = d.wrapping_add(10);
                e[at..at + 16].copy_from_slice(&[0x6d, d as u8, 0x6e, (d >> 8) as u8, 0x6a, 0x48, 0x6a, 0x40,
                    0x50, t & 0xfe, m[0], m[1], m[2], m[3], 0x50, t & 0xfe | 1]);
                (t, at, ev) = (t & 0xfe | 1, at + 16, ev + 1);
            }
            k += 1;
        }
        t &= 0xfe;
        e[tr..tr + 8].copy_from_slice(&[0x50, t, 0x6a, 0x40, 0xff, 0xff, 0xff, 0]);
    }
    (e, t)
}

const MAC_BUTTONS: [(&str, u8); 5] =
    [("Mouse Left", 0), ("Mouse Right", 1), ("Mouse Middle", 2), ("Mouse Back", 3), ("Mouse Forward", 4)];

/// The window's macro as FUN_10016370's pairs (play count first), or nothing when it has a step
/// the driver cannot record or a play mode other than N times.
pub fn macro_pairs(m: &crate::model::Macro) -> Option<Vec<u8>> {
    use crate::model::{Action, PlayMode};
    if m.mode != PlayMode::Loop {
        return None;
    }
    let mut v = (m.loops.clamp(1, 0xffff) as u16).to_be_bytes().to_vec();
    let (mut wait, mut events) = (0u32, 0);
    for s in &m.steps {
        let up = match s.action {
            Action::Delay => {
                wait = (wait + s.ms).min(60000);
                continue;
            }
            Action::Down => 0,
            Action::Up => 0x80,
        };
        let code = match MAC_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, bit)) => 0xf0 + bit,
            None => crate::device::key_usage(&s.key).filter(|&u| (4..=0xe7).contains(&u))?,
        };
        let d = (wait / 10) as u16;
        if d < 0x7f {
            v.extend_from_slice(&[up | d as u8, code]);
        } else {
            v.extend_from_slice(&[up | 0x7f, code]);
            v.extend_from_slice(&d.to_be_bytes());
        }
        (wait, events) = (0, events + 1);
    }
    (events > 0).then_some(v)
}

/// Whether macro slot `j` holds `pairs`: its events and pairs within the slot's room.
fn fits(j: usize, pairs: &[u8]) -> bool {
    let (_, cap, npairs, _) = macro_slot(j);
    let (mut k, mut events) = (1, 0);
    while 2 * k < pairs.len() {
        k += if pairs[2 * k] & 0x7f == 0x7f { 2 } else { 1 };
        events += 1;
    }
    pairs.len() / 2 <= npairs && events <= cap
}

/// A button's bytes for the app's macro `n` before `number_macros` gives it a slot.
pub fn macro_key(n: usize, m: &crate::model::Macro) -> Option<[u8; 4]> {
    macro_pairs(m)?;
    Some([0, 0, 0x80 | u8::try_from(n).ok().filter(|&n| n < 0x80)?, 0])
}

/// One macro's pairs and name as `DeviceConfig::blocks` carries them.
pub fn macro_block(n: usize, m: &crate::model::Macro) -> Option<(u16, Vec<u8>)> {
    let mut v = m.name.bytes().chain(std::iter::repeat(0xff)).take(8).collect::<Vec<u8>>();
    v.extend(macro_pairs(m)?);
    Some((0x80 + u16::try_from(n).ok().filter(|&n| n < 0x80)?, v))
}

/// Slots for the app's macros by first appearance over the three profiles, the buttons pointed
/// at them, and the ten slots' sources for `macro_area` (the driver's list in that order).
fn number_macros(new: &DeviceConfig) -> std::io::Result<(DeviceConfig, Vec<(Vec<u8>, [u8; 8])>)> {
    let mut out = new.clone();
    let mut order: Vec<u8> = Vec::new();
    for p in out.profiles.iter_mut().take(PROFILES) {
        for b in p.buttons.iter_mut().filter(|b| b[0] == 0 && b[1] == 0 && b[2] & 0x80 != 0) {
            let j = order.iter().position(|&n| n == b[2]).unwrap_or_else(|| {
                order.push(b[2]);
                order.len() - 1
            });
            b[2] = j as u8 + 1;
        }
    }
    if order.len() > MACROS {
        return Err(std::io::Error::other(format!("{} macros bound, the mouse holds {MACROS}", order.len())));
    }
    let mut src = Vec::new();
    for (j, n) in order.iter().enumerate() {
        let rec = new.blocks.iter().find(|b| b.0 == *n as u16).map(|b| b.1.clone())
            .ok_or_else(|| std::io::Error::other("a button plays a macro the app has no record of"))?;
        let (name, pairs) = rec.split_at(8);
        if !fits(j, pairs) {
            return Err(std::io::Error::other(format!("macro {} has more events than its slot holds", j + 1)));
        }
        src.push((pairs.to_vec(), name.try_into().unwrap()));
    }
    Ok((out, src))
}

/// Makes macro `j` the one button `k` of the profile at `b` plays.
fn set_macro(e: &mut [u8], b: usize, j: usize, k: usize) {
    let m = 1u16 << k;
    let (lo, hi) = (b + 0x51 + 6 * (j / 2) + 2 * (j % 2), b + 0x55 + 6 * (j / 2));
    e[lo] = m as u8;
    e[hi] = if j % 2 == 0 { e[hi] & 0x0f | ((m >> 8) as u8) << 4 } else { e[hi] & 0xf0 | (m >> 8) as u8 & 0xf };
}

/// Register write (FUN_100155b0).
fn put(d: &Device, reg: u32, v: u32) -> std::io::Result<()> {
    let mut p = [0u8; LEN];
    p[0] = ID;
    p[1] = 1;
    p[2] = 2;
    p[4..8].copy_from_slice(&reg.to_le_bytes());
    p[8..12].copy_from_slice(&v.to_le_bytes());
    d.set_feature(&p, LEN)
}

fn release(d: &Device) -> std::io::Result<()> {
    let mut p = [0u8; LEN];
    p[0] = ID;
    p[1] = 1;
    d.set_feature(&p, LEN)
}

/// Register read (FUN_10015520).
fn get(d: &Device, reg: u32) -> std::io::Result<u32> {
    let mut p = [0u8; LEN];
    p[0] = ID;
    p[2] = 2;
    p[4..8].copy_from_slice(&reg.to_le_bytes());
    d.set_feature(&p, LEN)?;
    let r = d.get_feature(ID, LEN)?;
    release(d)?;
    Ok(u32::from_le_bytes(r[8..12].try_into().unwrap()))
}

fn open(d: &Device) -> std::io::Result<()> {
    put(d, 0x2e, 0)?;
    let v = get(d, 0x28)?;
    put(d, 0x28, v & 0x83)?;
    let v = get(d, 0x34)?;
    put(d, 0x34, v & !1)?;
    put(d, 0x16, 0x1a)
}

fn close(d: &Device) -> std::io::Result<()> {
    put(d, 0x16, 0x1e)?;
    let v = get(d, 0x34)?;
    put(d, 0x34, v | 1)
}

fn read_row(d: &Device, a: usize) -> std::io::Result<[u8; 8]> {
    put(d, 0x36, a as u32 & 0xff)?;
    put(d, 0x37, (a >> 8) as u32 & 0xff)?;
    put(d, 0x33, 0x10)?;
    put(d, 0x33, 0x18)?;
    let mut p = [0u8; LEN];
    p[0] = ID;
    p[2] = 6;
    p[4] = 0x40;
    d.set_feature(&p, LEN)?;
    let r = d.get_feature(ID, LEN)?;
    release(d)?;
    Ok(r[4..12].try_into().unwrap())
}

fn write_row(d: &Device, a: usize, v: &[u8]) -> std::io::Result<()> {
    put(d, 0x36, a as u32 & 0xff)?;
    put(d, 0x37, (a >> 8) as u32 & 0xff)?;
    let mut p = [0u8; LEN];
    p[0] = ID;
    p[1] = 1;
    p[2] = 6;
    p[3] = v[7];
    p[4..11].copy_from_slice(&v[..7]);
    d.set_feature(&p, LEN)?;
    put(d, 0x33, 0x10)?;
    put(d, 0x33, 0x14)
}

fn read_image(d: &Device) -> std::io::Result<Vec<u8>> {
    open(d)?;
    let mut e = Vec::with_capacity(SIZE);
    let r = (0..SIZE).step_by(8).try_for_each(|a| read_row(d, a).map(|v| e.extend(v)));
    close(d)?;
    r.map(|_| e)
}

/// Is the EEPROM laid out as FUN_1001ae70 writes it?
pub fn known_layout(e: &[u8]) -> bool {
    (0..PROFILES).all(|p| REGS.iter().all(|&(o, v)| e[block(p) + o] == v))
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    let e = read_image(d)?;
    let model = d.found.model;
    let mut profiles: Vec<DeviceProfile> = (0..PROFILES).map(|p| decode(model, &e, p)).collect();
    profiles.resize(5, profiles[0].clone());
    profiles[0].image = e.clone();
    Ok(DeviceConfig { active: (e[0xb] & 3).min(PROFILES as u8 - 1), profiles, macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() })
}

/// The rows of `e` that differ from `old`, with the checksum row updated.
pub fn rows(old: &[u8], e: &mut [u8]) -> Vec<usize> {
    let mut sum = u32::from_le_bytes(old[4..8].try_into().unwrap());
    for w in (0x100..old.len()).step_by(4) {
        sum ^= u32::from_le_bytes(old[w..w + 4].try_into().unwrap()) ^ u32::from_le_bytes(e[w..w + 4].try_into().unwrap());
    }
    e[4..8].copy_from_slice(&sum.to_le_bytes());
    (0..old.len()).step_by(8).filter(|&a| old[a..a + 8] != e[a..a + 8]).collect()
}

pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let (new, src) = number_macros(new)?;
    let new = &new;
    let mut old = read_image(d)?;
    if !known_layout(&old) {
        return Err(std::io::Error::other("unknown EEPROM layout: nothing written"));
    }
    // the macro area only when the app's macros changed: it takes 576 rows to read
    let macros = !src.is_empty() && new.blocks != current.blocks;
    if macros {
        old.resize(MACRO_AREA.start, 0);
        open(d)?;
        let r = MACRO_AREA.step_by(8).try_for_each(|a| read_row(d, a).map(|v| old.extend(v)));
        close(d)?;
        r?;
    }
    let mut e = old.clone();
    if macros {
        e[MACRO_AREA].copy_from_slice(&macro_area(&src, 0).0);
    }
    for p in 0..PROFILES {
        e = encode(model, &e, p, &new.profiles[p]);
    }
    if new.active as usize != (old[0xb] & 3) as usize && (new.active as usize) < PROFILES {
        e[0xb] = e[0xb] & !3 | new.active;
    }
    let todo = rows(&old, &mut e);
    if !todo.is_empty() {
        open(d)?;
        let r = todo.iter().try_for_each(|&a| write_row(d, a, &e[a..a + 8]));
        close(d)?;
        r?;
    }
    let mut back = read_config(d)?;
    if back.profiles[0].image != e[..SIZE] {
        return Err(std::io::Error::other("read-back differs from what was written"));
    }
    back.blocks = new.blocks.clone();
    Ok(back)
}

#[cfg(test)]
mod tests {

    /// Every function this protocol can name, back as itself.
    ///
    /// A button whose bytes decode to something other than what was asked for is the worst
    /// kind of fault here: the device obeys, and what it was told is wrong. The keys are
    /// swept rather than sampled, and only usages `usage_key` names are tried, since a key
    /// is named in order to be assigned.
    #[test]
    fn every_function_reads_back_as_the_one_that_was_written() {
        let mut n = 0;
        let trip = |f: Func, n: &mut i32| {
            let Some(b) = encode_func(&f) else { return };
            assert_eq!(decode_func(b), Some(f.clone()), "{f:?} wrote {b:?}");
            *n += 1;
        };
        for u in 1..=0xffu8 {
            let name = crate::device::usage_key(u);
            if crate::device::key_usage(&name) != Some(u) {
                continue;
            }
            trip(Func::Key(name), &mut n);
        }
        for d in 1..=3u8 {
            trip(Func::Dpi(d), &mut n);
        }
        for i in 1..=crate::du::MEDIA.len() as u8 {
            trip(Func::Media(i), &mut n);
        }
        for f in [Func::Click, Func::Menu, Func::Middle, Func::Back, Func::Forward,
                  Func::Disabled, Func::ScrollUp, Func::ScrollDown, Func::ProfileSwitch] {
            trip(f, &mut n);
        }
        assert!(n >= 90, "only {n} functions round-tripped, a table must have shrunk");
    }
    use super::*;

    /// A profile block the way FUN_1001ae70 leaves it.
    fn image() -> Vec<u8> {
        let mut e = vec![0xffu8; SIZE];
        for p in 0..PROFILES {
            for &(o, v) in &REGS {
                e[block(p) + o] = v;
            }
        }
        e
    }

    #[test]
    fn fields_follow_the_driver() {
        let mut e = image();
        let b = block(0);
        // FUN_1001d6a0 for level 4 = 6400 cpi (register 63): low nibble 0xf, hi bits 0b011
        set_level(&mut e, b, 4, 63);
        assert_eq!((e[b + 0x7b] & 0xf, e[b + 0x8b] & 3, e[b + 0x8d] >> 7), (0xf, 3, 0));
        assert_eq!(level(&e, b, 4), 63);
        for i in 0..LEVELS {
            set_level(&mut e, b, i, 7 * i as u8 + 0x41);
        }
        assert!((0..LEVELS).all(|i| level(&e, b, i) == 7 * i as u8 + 0x41));
        // FUN_1001d230 for button 4: [0x35] top 3 bits = code, [0x37] = code >> 3, [0x39] & 3 = code >> 11
        set_code(&mut e, b, 4, 0x1808);
        assert_eq!((e[b + 0x35] >> 5, e[b + 0x37], e[b + 0x39] & 3), (0, 0x01, 3));
        for n in 3..12 {
            set_code(&mut e, b, n, 0x1000 + n as u16);
        }
        assert!((3..12).all(|n| code(&e, b, n) == 0x1000 + n as u16));
        assert_eq!(e[b + 0x46], 0x7a);
    }

    /// The DPI LED mode is BreathingMode in [0xab] and [0xcb], the rest of both bytes kept.
    #[test]
    fn dpi_led_mode_is_breathing_mode() {
        let m = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Pixart).unwrap();
        let mut e = image();
        let b = block(1);
        e[b + 0xab] = 0xa9;
        e[b + 0xcb] = 0x51;
        let mut q = decode(m, &e, 1);
        assert_eq!(q.led[..2], [1, 1]);
        let mut pr = crate::model::Profile::default();
        crate::pxi::lights_to_profile(&q.led, &mut pr);
        assert_eq!((pr.lights_known, pr.light_mode), (true, 1));
        pr.light_mode = 4;
        lights_from_profile(&pr, &mut q.led);
        let e2 = encode(m, &e, 1, &q);
        assert_eq!((e2[b + 0xab], e2[b + 0xcb]), (0xac, 0x54));
        assert_eq!(e2.iter().zip(&e).filter(|(a, b)| a != b).count(), 2);
    }

    #[test]
    fn functions_round_trip() {
        assert_eq!(encode_func(&Func::Dpi(1)), Some([0x08, 0x18, 0, 0]));
        assert_eq!(encode_func(&Func::Combo("WIN+D".into())), Some([0x07, 0x08, 0, 0]));
        assert_eq!(encode_func(&Func::Media(1)), Some([0xcd, 0x10, 0, 0]));
        for f in [Func::Back, Func::Forward, Func::Disabled, Func::Media(7), Func::Combo("CTRL+C".into()), Func::Key("A".into())] {
            assert_eq!(decode_func(encode_func(&f).unwrap()), Some(f));
        }
        assert_eq!(decode_func([0xff, 2, 0, 0]), Some(Func::Middle));
    }

    #[test]
    fn profile_round_trips() {
        let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Pixart).unwrap();
        let mut e = image();
        let b = block(1);
        for (i, v) in [3u8, 7, 15, 23, 31, 31].iter().enumerate() {
            set_level(&mut e, b, i, *v);
        }
        e[b + 0x7f] = e[b + 0x7f] & 0x3f | 2 << 6; // 5 levels
        e[b + 0xa3] = 1;
        e[b + 0xad] = 0; // rate 3 (1000 Hz)
        e[b + 0xcd] = 0;
        set_code(&mut e, b, 3, 0x1801);
        set_code(&mut e, b, 4, 0x1800);
        set_code(&mut e, b, 5, 0x1808);
        let p = decode(model, &e, 1);
        assert_eq!((p.stage, p.polling_ms, p.stages[4], p.stages[0][1]), (1, 1, [1, 31, 0, 31, 0], 3));
        assert_eq!(encode(model, &e, 1, &p), e);
        let mut q = p.clone();
        q.stages[1][0] = 0;
        q.polling_ms = 8;
        let i = (0..model.slot_count()).find(|&i| model.slot(i).off == 5).unwrap();
        q.buttons[i] = encode_func(&Func::Dpi(2)).unwrap();
        let mut n = encode(model, &e, 1, &q);
        let r = decode(model, &n, 1);
        assert_eq!((r.polling_ms, r.stages[1][1], r.stages[3][0], r.stages[4][0]), (8, 15, 1, 0));
        assert_eq!(code(&n, b, 5), 0x1809);
        let todo = rows(&e, &mut n);
        let sum = |x: &[u8]| u32::from_le_bytes(x[4..8].try_into().unwrap());
        assert_eq!(sum(&n) ^ checksum(&n), sum(&e) ^ checksum(&e));
        assert!(todo.iter().all(|&a| (0x400..0x500).contains(&a) || a == 0));
    }

    include!("pxi_driver_macros.in");

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    /// The macro area is FUN_1001ae70's own: 120 random sets of ten macros compiled by the
    /// driver under emulation, area and end state compared by hash.
    #[test]
    fn the_macro_area_is_the_drivers_own() {
        for (n, (t0, srcs, names, want)) in DRIVER_MACROS.iter().enumerate() {
            let src: Vec<(Vec<u8>, [u8; 8])> = srcs.iter().zip(names).map(|(s, m)| (unhex(s), unhex(m).try_into().unwrap())).collect();
            let (area, t) = macro_area(&src, *t0);
            let h = area.iter().chain([t].iter()).fold(0xcbf29ce484222325u64, |h, &x| (h ^ x as u64).wrapping_mul(0x100000001b3));
            assert_eq!(h, *want, "case {n}");
        }
    }

    /// FUN_10016370's pairs for the window's steps, and the button and mask that play them.
    #[test]
    fn a_macro_is_laid_out_as_the_driver_lays_it() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("abcdefghij");
        m.loops = 3;
        m.steps = vec![st(Action::Down, "LShift", 0), st(Action::Delay, "", 45), st(Action::Down, "A", 0),
                       st(Action::Delay, "", 2000), st(Action::Up, "A", 0), st(Action::Up, "LShift", 0),
                       st(Action::Down, "Mouse Left", 0), st(Action::Up, "Mouse Left", 0)];
        assert_eq!(macro_pairs(&m).unwrap(), vec![0, 3, 0, 0xe1, 4, 4, 0xff, 4, 0, 200, 0x80, 0xe1, 0, 0xf0, 0x80, 0xf0]);
        let (n, blk) = macro_block(4, &m).unwrap();
        assert_eq!((n, &blk[..8]), (0x84, &b"abcdefgh"[..]));
        assert_eq!(macro_key(4, &m), Some([0, 0, 0x84, 0]));
        m.mode = PlayMode::WhileHeld;
        assert_eq!(macro_key(4, &m), None, "the mouse plays a macro N times only");
        // too many events for a small slot, enough room in a large one
        let long: Vec<u8> = [0u8, 1].into_iter().chain((0..20).flat_map(|i| [0, 4 + i as u8])).collect();
        assert!(!fits(0, &long) && fits(6, &long));
        // the button, its mask and the area
        let model = crate::models::MODELS.iter().find(|m| m.is_px()).unwrap();
        let mut e = vec![0xffu8; SIZE];
        for p in 0..PROFILES {
            for &(o, v) in REGS.iter() {
                e[block(p) + o] = v;
            }
        }
        let mut q = decode(model, &e, 1);
        let i = (0..model.slot_count()).find(|&i| model.slot(i).off >= 3).unwrap();
        let k = model.slot(i).off as usize;
        q.buttons[i] = [0, 0, 0x84, 0];
        let cfg = DeviceConfig { active: 1, profiles: vec![decode(model, &e, 0), q, decode(model, &e, 2)], macros: Vec::new(), blocks: vec![(0x84, blk.clone())] };
        let (out, src) = number_macros(&cfg).unwrap();
        assert_eq!(out.profiles[1].buttons[i], [0, 0, 1, 0]);
        assert_eq!(src, vec![(blk[8..].to_vec(), *b"abcdefgh")]);
        let e2 = encode(model, &e, 1, &out.profiles[1]);
        assert_eq!(code(&e2, block(1), k), 0);
        assert_eq!(macro_mask(&e2, block(1), 0), 1 << k);
        assert_eq!(decode(model, &e2, 1).buttons[i], [0, 0, 1, 0]);
    }

}
