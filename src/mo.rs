//! MosArt wireless mice of the C++Builder / JVCL drivers (M690 "2645", M688 "2613", M691; all
//! 062a:415e; decompiles ghidra/out/mosart-m690.c / -m688.c / -m691.c, tools/re/fleet/NOTES.md "MosArt"). Write-only: the driver keeps
//! everything in its own files and never reads the mouse back. Output report 5, then the mouse
//! answers with an input report (FUN_004080b0: `05 CMD P1..P5`, rest zero):
//!   b2 i R G B L   stage i (0..5): colour 0..9 per channel, level code (FUN_004082cc)
//!   31 RATE LIGHT SPEED 0 0   report rate 1 / 2 / 4 = 125 / 250 / 500 Hz, lighting (FUN_00408358)
//!   53 k ff a5 C 0  key k: function code C (mouse buttons, media)
//!   53 k 0 0 0 0    key k: its own function (DPI keys, fire key)
//!   51 o d0..d3     key record bytes at o (4 at a time, from byte 8 through table 0x62ab09)
//!   52 80 0 0 0 0   end of a key record (FUN_00408398)
//! Key record (the key's 0x58-byte entry +0x25, FUN_00408398 sends from its byte 3):
//!   k N N^5a M0..M4 E0..E(N-1)   N events (up to 40), bit i of M set = event i presses, clear =
//!   releases; Ei = IBM key number (A 31, LCtrl 58, LAlt 60, LWin 127, F1 112..) or b5..b9 for the
//!   mouse buttons, from the app's key index through table 0x62ab09. No delays: the combo and
//!   macro dialogs (FUN_00414880) store only the key and the press bit. The menu's shortcuts are
//!   such records (templates 0x62a18c, 0x33 bytes each: Ctrl+C = `7f 03 03 7f` mask 03).
//! Apply (FUN_00408744): the 6 stages, 31, the 13 keys, then b2 of the current stage again.
//! Lighting (31 bytes 2-3, FUN_00408358 called from FUN_00408744): LIGHT = level code
//! (DAT_0062b61e: 00 01 02 04) | 8 for "Motion Wakeup" (not lighting, left off = Key Wakeup),
//! SPEED = speed code (DAT_0062b622: 00 10 20 40). "Standard Mode" sends the Light slider's
//! level (0..3) and speed 0; "Breath Mode" with a Breath Speed (1..3) sends level 3 and its
//! speed (profile +0x8b8 mode, +0x8b9 speed, +0x8ba level). The M691's skin has none of these
//! controls.

use crate::device::{Device, DeviceConfig, DeviceProfile, MACRO_SLOT, MACRO_SLOTS};
use crate::model::Func;

const ID: u8 = 5;
const STAGES: usize = 6;
/// Default stage colours (0..9 per channel) and levels (the driver's default profile).
const COLOURS: [[u8; 3]; STAGES] = [[9, 0, 0], [9, 4, 0], [9, 9, 0], [0, 9, 0], [0, 0, 9], [0, 9, 9]];
/// Level index -> wire code (DAT_0062b618); the levels are 800 / 1200 / 1600 / 2400 / 3200 / 4800.
const LEVEL: [u8; STAGES] = [5, 4, 0, 1, 2, 3];
/// Lighting of the default profile: breathing, speed 2 (31 bytes 2-3).
const LIGHT: [u8; 2] = [0x04, 0x20];
const LEVEL_CODE: [u8; 4] = [0x00, 0x01, 0x02, 0x04];
const SPEED_CODE: [u8; 4] = [0x00, 0x10, 0x20, 0x40];

/// The skin's choices (skin_dpi_control.ini: Standard Mode + Light, Breath Mode + Breath Speed).
pub static LIGHTS: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        crate::compx::led_mode(1, "Standard", false, false, true),
        crate::compx::led_mode(2, "Breathing", false, true, false),
    ],
    light: &[0, 1, 2, 3],
    speed: &[1, 2, 3],
};

/// The entries whose driver shows the lighting controls.
pub const LIGHT_KEYS: &[&str] = &["m688", "m690"];

/// 31 bytes 2-3 for the profile's lighting, kept in the profile image (write-only: empty until
/// the lighting is set).
pub fn lights_from_profile(model: &crate::models::Model, p: &crate::model::Profile, img: &mut Vec<u8>) {
    if !LIGHT_KEYS.contains(&model.key) || !p.lights_known {
        return;
    }
    let (Some(m), Some(l)) = (LIGHTS.modes.get(p.light_mode), p.lights.get(p.light_mode)) else { return };
    let pick = |t: &[u8], i: u8| t.get(i as usize).or(t.last()).copied().unwrap_or(0);
    *img = if m.hw == 2 {
        vec![LEVEL_CODE[3], SPEED_CODE[pick(LIGHTS.speed, l.speed) as usize]]
    } else {
        vec![LEVEL_CODE[pick(LIGHTS.light, l.brightness) as usize], 0]
    };
}

/// Function codes after table 0x62ab09 (mouse buttons, then the app's media order).
const MOUSE: [(Func, u8); 5] = [(Func::Click, 0xb5), (Func::Menu, 0xb6), (Func::Middle, 0xb7), (Func::Back, 0xb8), (Func::Forward, 0xb9)];
/// Consumer usages of the app's media functions -> code (play, stop, prev, next, vol+, vol-, mute).
const MEDIA: [(u16, u8); 7] = [(0xcd, 0xa1), (0xb7, 0xa2), (0xb6, 0xa3), (0xb5, 0xa4), (0xe9, 0xa0), (0xea, 0x9f), (0xe2, 0x9e)];

/// Keyboard keys some keys have as their own function (M688 / M691: [0, 5..8, 0, 0]).
const NATIVE_KEYS: [u8; 4] = [0xe2, 0xe0, 0xe1, 0x4a];

/// HID usage -> IBM key number, the keys of table 0x62ab09 (its international and media entries
/// left out).
const IBM: [(u8, u8); 106] = [
    (0x04, 31), (0x05, 50), (0x06, 48), (0x07, 33), (0x08, 19), (0x09, 34), (0x0a, 35), (0x0b, 36), (0x0c, 24), (0x0d, 37),
    (0x0e, 38), (0x0f, 39), (0x10, 52), (0x11, 51), (0x12, 25), (0x13, 26), (0x14, 17), (0x15, 20), (0x16, 32), (0x17, 21),
    (0x18, 23), (0x19, 49), (0x1a, 18), (0x1b, 47), (0x1c, 22), (0x1d, 46), (0x1e, 2), (0x1f, 3), (0x20, 4), (0x21, 5),
    (0x22, 6), (0x23, 7), (0x24, 8), (0x25, 9), (0x26, 10), (0x27, 11), (0x28, 43), (0x29, 110), (0x2a, 15), (0x2b, 16),
    (0x2c, 61), (0x2d, 12), (0x2e, 13), (0x2f, 27), (0x30, 28), (0x31, 29), (0x32, 42), (0x33, 40), (0x34, 41), (0x35, 1),
    (0x36, 53), (0x37, 54), (0x38, 55), (0x39, 30), (0x3a, 112), (0x3b, 113), (0x3c, 114), (0x3d, 115), (0x3e, 116), (0x3f, 117),
    (0x40, 118), (0x41, 119), (0x42, 120), (0x43, 121), (0x44, 122), (0x45, 123), (0x46, 124), (0x47, 125), (0x48, 126), (0x49, 75),
    (0x4a, 80), (0x4b, 85), (0x4c, 76), (0x4d, 81), (0x4e, 86), (0x4f, 89), (0x50, 79), (0x51, 84), (0x52, 83), (0x53, 90),
    (0x54, 95), (0x55, 100), (0x56, 105), (0x57, 106), (0x58, 108), (0x59, 93), (0x5a, 98), (0x5b, 103), (0x5c, 92), (0x5d, 97),
    (0x5e, 102), (0x5f, 91), (0x60, 96), (0x61, 101), (0x62, 99), (0x63, 104), (0x64, 45), (0x65, 129), (0xe0, 58), (0xe1, 44),
    (0xe2, 60), (0xe3, 127), (0xe4, 64), (0xe5, 57), (0xe6, 62), (0xe7, 128),
];
/// Combo modifier bits (device::combo_mask) -> the left modifiers' IBM numbers.
const MODS: [(u8, u8); 4] = [(1, 58), (2, 44), (4, 60), (8, 127)];
/// Mouse buttons in a macro (the table's b5..b9).
const MAC_BUTTONS: [(&str, u8); 5] = [("Mouse Left", 0xb5), ("Mouse Right", 0xb6), ("Mouse Middle", 0xb7), ("Mouse Back", 0xb8), ("Mouse Forward", 0xb9)];
const EVENTS: usize = 40;
const KEY: u8 = 3;
const MACRO: u8 = 5;

fn ibm(usage: u8) -> Option<u8> {
    IBM.iter().find(|p| p.0 == usage).map(|p| p.1)
}

/// Key bytes kept in the profile: [1, code, 0, 0] function code, [0, n, 0, 0] the key's own
/// function (n: 1 DPI cycle, 2 DPI +, 3 DPI -, 4 fire key, 5 ALT, 6 CTRL, 7 SHIFT, 8 HOME; those
/// four keys do not encode, so a key driving one keeps it), [2, 0, 0, 0] disabled,
/// [3, usage, modifier bits, 0] a key or combo (a record), [5, n, 0, 0] the n-th macro of the
/// app's list (its record in `DeviceConfig::blocks` as 0x80 + n).
pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    if let Some(c) = MOUSE.iter().find(|m| &m.0 == f).map(|m| m.1) {
        return Some([1, c, 0, 0]);
    }
    Some(match f {
        Func::Media(i) => {
            let u = *crate::du::MEDIA.get((*i as usize).checked_sub(1)?)?;
            [1, MEDIA.iter().find(|m| m.0 == u)?.1, 0, 0]
        }
        Func::Key(k) => {
            let u = crate::device::key_usage(k)?;
            ibm(u)?;
            if NATIVE_KEYS.contains(&u) {
                return None;
            }
            [KEY, u, 0, 0]
        }
        Func::Combo(spec) => {
            let parts: Vec<&str> = spec.split('+').collect();
            let (key, mods) = parts.split_last()?;
            let mut mask = 0;
            for m in mods {
                mask |= crate::device::combo_mask(m)?;
            }
            let u = crate::device::key_usage(key)?;
            ibm(u)?;
            [KEY, u, mask, 0]
        }
        Func::Dpi(n @ 1..=3) => [0, *n, 0, 0],
        Func::FireKey(_) => [0, 4, 0, 0],
        Func::Disabled => [2, 0, 0, 0],
        Func::Raw(b) => *b,
        _ => return None,
    })
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    Some(match b {
        [1, c, ..] => {
            if let Some(m) = MOUSE.iter().find(|m| m.1 == c) {
                return Some(m.0.clone());
            }
            let u = MEDIA.iter().find(|m| m.1 == c)?.0;
            Func::Media(crate::du::MEDIA.iter().position(|&m| m == u)? as u8 + 1)
        }
        [0, n @ 1..=3, ..] => Func::Dpi(n),
        [0, 4, ..] => Func::FireKey(crate::model::FireKey::default()),
        [0, n @ 5..=8, ..] => Func::Key(crate::device::usage_key(NATIVE_KEYS[n as usize - 5])),
        [2, ..] => Func::Disabled,
        [KEY, u, 0, 0] => Func::Key(crate::device::usage_key(u)),
        [KEY, u, mask, 0] if mask & 0xf0 == 0 => {
            let mut spec = String::new();
            for (bit, name) in [(1, "CTRL"), (2, "SHIFT"), (4, "ALT"), (8, "WIN")] {
                if mask & bit != 0 {
                    spec.push_str(name);
                    spec.push('+');
                }
            }
            spec.push_str(&crate::device::usage_key(u));
            Func::Combo(spec)
        }
        _ => return None,
    })
}

/// A macro's (IBM number, press) events, flattened, for `DeviceConfig::blocks`; delays are
/// dropped (the record has none), at most 40 events.
pub fn macro_events(m: &crate::model::Macro) -> Option<Vec<u8>> {
    use crate::model::Action;
    let mut v = Vec::new();
    for s in &m.steps {
        let press = match s.action {
            Action::Delay => continue,
            Action::Down => 1,
            Action::Up => 0,
        };
        let code = match MAC_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(b) => b.1,
            None => ibm(crate::device::key_usage(&s.key)?)?,
        };
        v.extend([code, press]);
    }
    (!v.is_empty() && v.len() <= 2 * EVENTS).then_some(v)
}

/// The button bytes playing the `n`-th macro of the list.
pub fn macro_key(n: usize, m: &crate::model::Macro) -> Option<[u8; 4]> {
    macro_events(m)?;
    Some([MACRO, u8::try_from(n).ok().filter(|&n| n < 0x80)?, 0, 0])
}

/// The record commands for key `k` playing `events` ((code, press) pairs).
fn record(k: u8, events: &[(u8, bool)]) -> Vec<[u8; 6]> {
    let n = events.len() as u8;
    let mut rec = vec![k, n, n ^ 0x5a, 0, 0, 0, 0, 0];
    for (i, &(code, press)) in events.iter().enumerate() {
        if press {
            rec[3 + i / 8] |= 1 << (i % 8);
        }
        rec.push(code);
    }
    let mut out: Vec<[u8; 6]> = rec.chunks(4).enumerate().map(|(i, c)| {
        let mut p = [0x51, 4 * i as u8, 0, 0, 0, 0];
        p[2..2 + c.len()].copy_from_slice(c);
        p
    }).collect();
    out.push([0x52, 0x80, 0, 0, 0, 0]);
    out
}

/// The commands for key `k` set to `b` (`blocks`: the macros' events by 0x80 + n).
fn key_packets(k: u8, b: [u8; 4], blocks: &[(u16, Vec<u8>)]) -> Vec<[u8; 6]> {
    match b {
        [1, c, ..] => vec![[0x53, k, 0xff, 0xa5, c, 0]],
        // the "Disable" record (DAT_0062aa83 + 0x33): type 8, one event, a release of nothing
        [2, ..] => record(k, &[(0, false)]),
        // a combo as the menu's shortcuts have it: modifiers down, the key down and up,
        // the modifiers up in reverse
        [KEY, u, mask, _] => {
            let Some(code) = ibm(u) else { return Vec::new() };
            let mods: Vec<u8> = MODS.iter().filter(|m| mask & m.0 != 0).map(|m| m.1).collect();
            let mut ev: Vec<(u8, bool)> = mods.iter().map(|&m| (m, true)).collect();
            ev.extend([(code, true), (code, false)]);
            ev.extend(mods.iter().rev().map(|&m| (m, false)));
            record(k, &ev)
        }
        [MACRO, n, ..] => match blocks.iter().find(|b| b.0 == 0x80 + n as u16) {
            Some((_, e)) => record(k, &e.chunks(2).map(|p| (p[0], p[1] != 0)).collect::<Vec<_>>()),
            None => Vec::new(),
        },
        _ => vec![[0x53, k, 0, 0, 0, 0]],
    }
}

fn blank(model: &crate::models::Model) -> DeviceConfig {
    let buttons = model.defaults.iter().map(|&c| c.to_le_bytes()).collect();
    let p = DeviceProfile { stage: 0xff, stages: [[0; 5]; 5], polling_ms: 0, buttons, led: [0; 7], image: Vec::new() };
    DeviceConfig { active: 0, profiles: vec![p; 5], macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() }
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    Ok(blank(d.found.model))
}

/// The commands that turn `c` into `n` (the UI's current profile), in the driver's order.
pub fn packets(model: &crate::models::Model, n: &DeviceProfile, c: &DeviceProfile, blocks: &[(u16, Vec<u8>)]) -> Vec<[u8; 6]> {
    let mut out = Vec::new();
    let stages_changed = n.stages != c.stages || n.stage != c.stage;
    if stages_changed {
        // stages 0..4 from the UI, the sixth keeps its default level
        for i in 0..STAGES {
            let code = if i < 5 { n.stages[i][1] } else { LEVEL[5] };
            let [r, g, b] = COLOURS[i];
            out.push([0xb2, i as u8, r, g, b, code]);
        }
    }
    if n.polling_ms != c.polling_ms || n.image != c.image {
        let rate = match n.polling_ms { 8 => 1, 4 => 2, 2 => 4, _ => 8 };
        let light = if n.image.len() == 2 { [n.image[0], n.image[1]] } else { LIGHT };
        out.push([0x31, rate, light[0], light[1], 0, 0]);
    }
    for (i, (a, b)) in n.buttons.iter().zip(&c.buttons).enumerate() {
        // a macro's events may have changed under the same bytes: sent each time
        if a != b || a[0] == MACRO {
            out.extend(key_packets(model.slot(i).off as u8, *a, blocks));
        }
    }
    if stages_changed {
        let i = (n.stage as usize).min(4);
        let [r, g, b] = COLOURS[i];
        out.push([0xb2, i as u8, r, g, b, n.stages[i][1]]);
    }
    out
}

/// Size of output report 5 in the interface's report descriptor (8 when not found).
fn report_len(d: &Device) -> usize {
    let name = d.found.hidraw.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let rd = std::fs::read(format!("/sys/class/hidraw/{name}/device/report_descriptor")).unwrap_or_default();
    let (mut i, mut id, mut size, mut count, mut bits) = (0, 0u32, 0u32, 0u32, 0u32);
    while i < rd.len() {
        let p = rd[i];
        let n = [0, 1, 2, 4][(p & 3) as usize];
        let v = rd.get(i + 1..i + 1 + n).map(|b| b.iter().rev().fold(0u32, |a, &x| a << 8 | x as u32)).unwrap_or(0);
        match p & 0xfc {
            0x84 => id = v,
            0x74 => size = v,
            0x94 => count = v,
            0x90 if id == ID as u32 => bits += size * count,
            _ => {}
        }
        i += 1 + n;
    }
    if bits == 0 { 8 } else { 1 + (bits as usize).div_ceil(8) }
}

pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let len = report_len(d).max(7);
    let (n, c) = (&new.profiles[new.active as usize % 5], &current.profiles[new.active as usize % 5]);
    for p in packets(d.found.model, n, c, &new.blocks) {
        let mut r = vec![0u8; len];
        r[0] = ID;
        r[1..7].copy_from_slice(&p);
        d.write_report(&r)?;
        // the driver waits for the mouse's answer (up to 3 s) before the next command
        let _ = d.read_report(300)?;
    }
    let mut back = new.clone();
    for p in back.profiles.iter_mut() {
        *p = n.clone();
    }
    Ok(back)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceProfile;

    fn prof(buttons: Vec<[u8; 4]>) -> DeviceProfile {
        DeviceProfile { stage: 0, stages: [[0; 5]; 5], polling_ms: 1, buttons, led: [0; 7], image: Vec::new() }
    }

    /// Every function this protocol can name survives being written and read back.
    ///
    /// A button whose bytes decode to something other than what was asked for is the worst
    /// kind of fault here: the mouse does as it was told, and what it was told is wrong.
    #[test]
    fn every_function_reads_back_as_the_one_that_was_written() {
        let mut n = 0;
        for (f, _) in MOUSE.iter() {
            let b = encode_func(f).unwrap_or_else(|| panic!("{f:?} does not encode"));
            assert_eq!(decode_func(b).as_ref(), Some(f), "{f:?} wrote {b:?}");
            n += 1;
        }
        for d in 1..=3u8 {
            let b = encode_func(&Func::Dpi(d)).unwrap();
            assert_eq!(decode_func(b), Some(Func::Dpi(d)));
            n += 1;
        }
        let b = encode_func(&Func::Disabled).unwrap();
        assert_eq!(decode_func(b), Some(Func::Disabled));
        n += 1;
        // the media keys this protocol names, which go through two tables to reach a code
        for i in 1..=crate::du::MEDIA.len() as u8 {
            if let Some(b) = encode_func(&Func::Media(i)) {
                assert_eq!(decode_func(b), Some(Func::Media(i)), "media {i} wrote {b:?}");
                n += 1;
            }
        }
        assert!(n >= 12, "only {n} functions round-tripped, the table must have shrunk");
    }

    /// The four keys that carry a keyboard function of their own decode, and deliberately do
    /// not encode: the comment on `encode_func` says the key keeps its bytes instead.
    ///
    /// Worth pinning, because making `encode_func` answer here would look like a fix and
    /// would write a function code over a key the firmware drives itself. `packets` is what
    /// keeps the promise: it compares raw bytes, so a key nobody touched sends nothing.
    #[test]
    fn a_key_the_firmware_drives_itself_is_left_alone() {
        for n in 5..=8u8 {
            let f = decode_func([0, n, 0, 0]).unwrap_or_else(|| panic!("[0,{n}] does not decode"));
            assert!(matches!(f, Func::Key(_)), "[0,{n}] decoded as {f:?}");
            assert_eq!(encode_func(&f), None, "{f:?} must not be encodable");
        }
        let m = crate::models::by_key("m688").or_else(|| crate::models::MODELS.iter().find(|m| matches!(m.proto, crate::models::Proto::Mosart))).unwrap();
        let p = prof(vec![[0, 5, 0, 0]; m.buttons.len()]);
        assert!(packets(m, &p, &p, &[]).is_empty(), "an untouched profile wrote something");
    }

    /// A combo is the record the driver's own "Copy" shortcut holds (template 17 of 0x62a18c:
    /// keys 7f 03 03 7f, mask 03, through table 0x62ab09 = LCtrl 58, C 48), and a macro sends
    /// its presses and releases in order, delays dropped.
    #[test]
    fn keys_combos_and_macros_are_records() {
        let b = encode_func(&Func::Combo("CTRL+C".into())).unwrap();
        assert_eq!(decode_func(b), Some(Func::Combo("CTRL+C".into())));
        assert_eq!(key_packets(7, b, &[]), vec![[0x51, 0, 7, 4, 4 ^ 0x5a, 0x03], [0x51, 4, 0, 0, 0, 0], [0x51, 8, 58, 48, 48, 58], [0x52, 0x80, 0, 0, 0, 0]]);
        let b = encode_func(&Func::Key("F5".into())).unwrap();
        assert_eq!(decode_func(b), Some(Func::Key("F5".into())));
        assert_eq!(key_packets(2, b, &[])[2], [0x51, 8, 116, 116, 0, 0]);
        // ALT drives a key of its own: left as the key has it
        assert_eq!(encode_func(&decode_func([0, 5, 0, 0]).unwrap()), None);
        use crate::model::{Action, MacroStep};
        let mut m = crate::model::Macro::new("x");
        for (a, k) in [(Action::Down, "A"), (Action::Delay, ""), (Action::Up, "A"), (Action::Down, "Mouse Left"), (Action::Up, "Mouse Left")] {
            m.steps.push(MacroStep { action: a, key: k.into(), ms: 20 });
        }
        let e = macro_events(&m).unwrap();
        assert_eq!(e, vec![31, 1, 31, 0, 0xb5, 1, 0xb5, 0]);
        let b = macro_key(3, &m).unwrap();
        let out = key_packets(9, b, &[(0x83, e)]);
        assert_eq!(out, vec![[0x51, 0, 9, 4, 4 ^ 0x5a, 0x05], [0x51, 4, 0, 0, 0, 0], [0x51, 8, 31, 31, 0xb5, 0xb5], [0x52, 0x80, 0, 0, 0, 0]]);
        // forty-one events do not fit
        m.steps = (0..41).map(|i| MacroStep { action: if i % 2 == 0 { Action::Down } else { Action::Up }, key: "B".into(), ms: 0 }).collect();
        assert_eq!(macro_key(0, &m), None);
    }

    /// Nothing changed, nothing sent. An apply that rewrites every button each time puts
    /// needless writes on a mouse whose flash has a finite life.
    #[test]
    fn an_unchanged_profile_sends_no_packet() {
        let m = crate::models::MODELS.iter().find(|m| matches!(m.proto, crate::models::Proto::Mosart)).unwrap();
        let p = prof(m.defaults.iter().map(|&c| c.to_le_bytes()).collect());
        assert!(packets(m, &p, &p, &[]).is_empty());
        // and one changed button sends only that button's commands
        let mut q = p.clone();
        q.buttons[0] = encode_func(&Func::Disabled).unwrap();
        let out = packets(m, &q, &p, &[]);
        assert!(!out.is_empty(), "a changed button sent nothing");
        assert_eq!(out, key_packets(m.slot(0).off as u8, [2, 0, 0, 0], &[]));
    }

    /// Standard sends the level code and speed 0, Breathing level 3 and the speed code.
    #[test]
    fn lighting_rides_on_the_rate_command() {
        let m = crate::models::by_key("m690").unwrap();
        let p = prof(m.defaults.iter().map(|&c| c.to_le_bytes()).collect());
        let mut pr = crate::model::Profile::default();
        pr.lights_known = true;
        pr.light_mode = 1;
        pr.lights[1] = crate::model::LightMode { color: 0, brightness: 0, speed: 0 };
        let mut q = p.clone();
        lights_from_profile(m, &pr, &mut q.image);
        assert_eq!(q.image, [0x04, 0x10]);
        assert_eq!(packets(m, &q, &p, &[]), vec![[0x31, 8, 0x04, 0x10, 0, 0]], "1 ms = 1000 Hz");
        pr.light_mode = 0;
        pr.lights[0].brightness = 2;
        lights_from_profile(m, &pr, &mut q.image);
        assert_eq!(q.image, [0x02, 0]);
        assert!(packets(m, &q, &q, &[]).is_empty());
        let mut none = Vec::new();
        lights_from_profile(crate::models::by_key("m691").unwrap(), &pr, &mut none);
        assert!(none.is_empty(), "no lighting controls on the M691");
    }

    #[test]
    fn packets_follow_the_driver() {
        assert_eq!(encode_func(&Func::Back), Some([1, 0xb8, 0, 0]));
        assert_eq!(decode_func([1, 0x9e, 0, 0]), Some(Func::Media(7)));
        assert_eq!(key_packets(10, [1, 0xb9, 0, 0], &[]), vec![[0x53, 10, 0xff, 0xa5, 0xb9, 0]]);
        assert_eq!(key_packets(3, [0, 3, 0, 0], &[]), vec![[0x53, 3, 0, 0, 0, 0]]);
        assert_eq!(decode_func([0, 8, 0, 0]), Some(Func::Key(crate::device::usage_key(0x4a))));
        let d = key_packets(9, [2, 0, 0, 0], &[]);
        assert_eq!(d.len(), 4);
        assert_eq!(d[0], [0x51, 0, 9, 1, 0x5b, 0]);
        assert_eq!(d[3], [0x52, 0x80, 0, 0, 0, 0]);
    }
}
