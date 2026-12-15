//! libdc mice (Qt + CEF app qcef.exe with an HTML UI, device access libdc.dll; M805 "FRC-ZYB",
//! M906 "FRC-ZMA", both 04d9:b0d2; decompile ghidra/out/libdc.c, tools/re/fleet/NOTES.md
//! "libdc"). Write-only: the UI keeps its profiles in view/xml/configuration.xml and only sends.
//! dcWriteProp (FUN_00500df8 -> FUN_00501584): feature report, id by size (2 = 16 bytes,
//! 3 = 64, 4 = 256, 5 = 1024, 6 = 2048, FUN_00501474 / FUN_005014c0):
//!   RID 06 bb aa ID_lo ID_hi LEN_lo LEN_hi DATA[LEN]
//! Property ids (view/xml/driver.xml): 4 current mode, 40 report rate (8 / 4 / 2 / 1 = 125 / 250
//! / 500 / 1000 Hz), 49 DPI count, 50 current DPI, 52 + i stage i (8 bytes: enabled, x lo, x hi,
//! y lo, y hi; value = ceil(cpi / 50)), 62 + n button n (8 bytes: 4 function bytes, play type,
//! count, delay lo, delay hi). The "p" properties act on the current mode.
//! Macros (view/js/xml_manager.js getWriteObj, firmware_manager.js writeDevicesMacro): the
//! events go to one of 30 slots of 200 bytes at 0xC00 + 200 * slot with dcWrite (FUN_00500c0c:
//! the same report as a property with 04 for 06 and the address for the id), then the button
//! gets `04 00 slot length play-type count delay`.
//! Lighting (context.js setLight, driver.xml pLights1 = property 42, of the current mode):
//!   R G B MODE 0 INTENSITY SPEED 0 0 0
//! MODE 1 constant, 2 breathing, 3 colour shift, 0 off; INTENSITY 1 / 2 / 3 dim / medium /
//! bright; SPEED 5 / 3 / 1 slow / medium / fast (index.html #mode / #intensity / #speed).

use crate::device::{Device, DeviceConfig, DeviceProfile, MACRO_SLOT, MACRO_SLOTS};
use crate::model::Func;

const STAGES: usize = 5;
const MODE: u16 = 4;
const RATE: u16 = 40;
const DPI_COUNT: u16 = 49;
const DPI_CURRENT: u16 = 50;
const DPI: u16 = 52;
const BUTTON: u16 = 62;
const LIGHTS: u16 = 42;

/// The UI's lighting choices (index.html, the same in the M805 and M906 packages).
pub static LIGHT: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        crate::compx::led_mode(1, "Constant", true, false, true),
        crate::compx::led_mode(2, "Breathing", true, true, true),
        crate::compx::led_mode(3, "Color shift", false, true, true),
        crate::compx::led_mode(0, "Off", false, false, false),
    ],
    light: &[1, 2, 3],
    speed: &[5, 3, 1],
};

/// The pLights1 bytes for the profile's lighting, kept in the profile image (write-only: empty
/// until the lighting is set).
pub fn lights_from_profile(p: &crate::model::Profile, img: &mut Vec<u8>) {
    let (Some(m), Some(l)) = (LIGHT.modes.get(p.light_mode), p.lights.get(p.light_mode)) else { return };
    if !p.lights_known {
        return;
    }
    let level = |t: &[u8], i: u8| t.get(i as usize).or(t.last()).copied().unwrap_or(0);
    let c = l.color;
    *img = vec![(c >> 16) as u8, (c >> 8) as u8, c as u8, m.hw, 0, level(LIGHT.light, l.brightness), level(LIGHT.speed, l.speed), 0, 0, 0];
}

/// driver.xml function codes.
const MOUSE: [(Func, [u8; 2]); 9] = [
    (Func::Click, [1, 0x01]),
    (Func::Menu, [1, 0x02]),
    (Func::Middle, [1, 0x04]),
    (Func::Back, [1, 0x08]),
    (Func::Forward, [1, 0x10]),
    (Func::ScrollUp, [1, 0x11]),
    (Func::ScrollDown, [1, 0x12]),
    (Func::ProfileSwitch, [1, 0x26]),
    (Func::LightSwitch, [1, 0xa0]),
];

/// Function bytes: [1, f, 0, 0] mouse function (0x20 DPI cycle, 0x21 DPI +, 0x22 DPI -),
/// [2, mods, usage, 0] key, [3, 0, usage lo, usage hi] consumer, [4, ..] macro, 0 disabled.
pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    if let Some(c) = MOUSE.iter().find(|m| &m.0 == f).map(|m| m.1) {
        return Some([c[0], c[1], 0, 0]);
    }
    Some(match f {
        Func::Dpi(n @ 1..=3) => [1, 0x1f + n, 0, 0],
        Func::Media(i) => {
            let u = *crate::du::MEDIA.get((*i as usize).checked_sub(1)?)?;
            [3, 0, u as u8, (u >> 8) as u8]
        }
        Func::Key(k) => match crate::device::key_usage(k)? {
            // a lone modifier = the hot key's modifier bits (CTRL 1, SHIFT 2, ALT 4, WIN 8)
            u @ 0xe0..=0xe3 => [2, 1 << (u - 0xe0), 0, 0],
            u => [2, 0, u, 0],
        },
        Func::Disabled => [0, 0, 0, 0],
        Func::Raw(b) => *b,
        _ => return None,
    })
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    if let Some(m) = MOUSE.iter().find(|m| m.1 == [b[0], b[1]]) {
        return Some(m.0.clone());
    }
    Some(match b {
        [1, n @ 0x20..=0x22, ..] => Func::Dpi(n - 0x1f),
        [3, 0, lo, hi] => {
            let u = lo as u16 | (hi as u16) << 8;
            Func::Media(crate::du::MEDIA.iter().position(|&m| m == u)? as u8 + 1)
        }
        [2, 0, k, 0] if k != 0 => Func::Key(crate::device::usage_key(k)),
        [2, m @ (1 | 2 | 4 | 8), 0, 0] => Func::Key(crate::device::usage_key(0xe0 + m.trailing_zeros() as u8)),
        [0, 0, 0, 0] => Func::Disabled,
        _ => return None,
    })
}

/// The feature report that sets property `id` to `data`.
fn prop(id: u16, data: &[u8]) -> Vec<u8> {
    report(6, id, data)
}

/// dcWrite: `data` at `addr` of the mouse's memory.
fn mem(addr: u16, data: &[u8]) -> Vec<u8> {
    report(4, addr, data)
}

fn report(op: u8, id: u16, data: &[u8]) -> Vec<u8> {
    let n = 8 + data.len();
    let (rid, size) = [(2, 0x10), (3, 0x40), (4, 0x100), (5, 0x400), (6, 0x800)].into_iter().find(|&(_, s)| n <= s).unwrap_or((6, 0x800));
    let mut r = vec![rid, op, 0xbb, 0xaa, id as u8, (id >> 8) as u8, data.len() as u8, (data.len() >> 8) as u8];
    r.extend_from_slice(data);
    r.resize(size, 0);
    r
}

fn blank(model: &crate::models::Model) -> DeviceConfig {
    let buttons = model.defaults.iter().map(|&c| c.to_le_bytes()).collect();
    let p = DeviceProfile { stage: 0xff, stages: [[0; 5]; 5], polling_ms: 0, buttons, led: [0; 7], image: Vec::new() };
    DeviceConfig { active: 0, profiles: vec![p; 5], macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() }
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    Ok(blank(d.found.model))
}

/// The reports that turn `c` into `n` (profile `mode` of the UI = the mouse's mode). A macro
/// button (`04 00 0x80+n ..`, `macro_key`) takes its record from `blocks` and the slot
/// 6 * mode + its place among the mode's macros, sent before the button.
pub fn packets(model: &crate::models::Model, mode: u8, n: &DeviceProfile, c: &DeviceProfile, blocks: &[(u16, Vec<u8>)], sent: &[(u16, Vec<u8>)]) -> Vec<Vec<u8>> {
    let mut out = vec![prop(MODE, &[mode])];
    if n.polling_ms != c.polling_ms {
        let rate = match n.polling_ms { 8 => 8, 4 => 4, 2 => 2, _ => 1 };
        out.push(prop(RATE, &[rate]));
    }
    if n.stages != c.stages {
        out.push(prop(DPI_COUNT, &[STAGES as u8]));
        for (i, s) in n.stages.iter().enumerate() {
            out.push(prop(DPI + i as u16, &[(s[0] != 0) as u8, s[1], s[2], s[1], s[2], 0, 0, 0]));
        }
    }
    if n.stages != c.stages || n.stage != c.stage {
        out.push(prop(DPI_CURRENT, &[(n.stage as usize).min(STAGES - 1) as u8]));
    }
    if !n.image.is_empty() && n.image != c.image {
        out.push(prop(LIGHTS, &n.image));
    }
    let mut order: Vec<u8> = Vec::new();
    for (i, (a, b)) in n.buttons.iter().zip(&c.buttons).enumerate() {
        if a[0] == MACRO && a[2] & 0x80 != 0 {
            let k = order.iter().position(|&m| m == a[2]).unwrap_or_else(|| {
                order.push(a[2]);
                order.len() - 1
            });
            let Some(rec) = blocks.iter().find(|r| r.0 == a[2] as u16) else { continue };
            if a == b && sent.contains(rec) || k >= SLOTS_A_MODE {
                continue;
            }
            let (play, data) = rec.1.split_at(4);
            let slot = SLOTS_A_MODE as u8 * mode + k as u8;
            let mut padded = data.to_vec();
            padded.resize(MACRO_LEN, 0);
            out.push(mem(MACRO_AT + MACRO_LEN as u16 * slot as u16, &padded));
            out.push(prop(BUTTON + model.slot(i).off, &[MACRO, 0, slot, data.len() as u8, play[0], play[1], play[2], play[3]]));
            continue;
        }
        if a != b {
            // play type 0 (once), count 1, no delay
            out.push(prop(BUTTON + model.slot(i).off, &[a[0], a[1], a[2], a[3], 0, 1, 0, 0]));
        }
    }
    out
}

// ------------------------------------------------------------------ macros
//
// Record (getWriteObj, "multiKey"): the events in order, each after the first preceded by
// `06 lo hi`, the time since the event before (getDelayValue splits the hex digits after the
// first three, so delays from 0x1000 on are garbled: kept under it here); events: 81 b 00 /
// 01 b 00 mouse button b (1 left, 2 right, 4 middle) down / up, 84 u 00 / 04 u 00 key down / up
// (HID usage). Padded with 0 to 200 bytes. Play type (#executionModes): 0 once, 1 N times,
// 2 repeat while pressed, 3 toggle auto-repeat, 4 toggle hold; + 0x80 to play on release;
// delay = between repeats (0 for once, the driver's default 50 otherwise).

const MACRO: u8 = 4;
const MACRO_AT: u16 = 0xc00;
const MACRO_LEN: usize = 200;
/// The 30 slots shared out among the five modes, so that one mode's macros never land on
/// another's.
const SLOTS_A_MODE: usize = 6;

const MAC_BUTTONS: [(&str, u8); 3] = [("Mouse Left", 1), ("Mouse Right", 2), ("Mouse Middle", 4)];

/// The window's macro as the record the driver writes, or nothing when it cannot hold it.
pub fn macro_record(m: &crate::model::Macro) -> Option<Vec<u8>> {
    use crate::model::Action;
    let (mut v, mut wait, mut first) = (Vec::new(), 0u32, true);
    for s in &m.steps {
        let down = match s.action {
            Action::Delay => {
                wait = (wait + s.ms).min(0xfff);
                continue;
            }
            Action::Down => 0x80,
            Action::Up => 0,
        };
        let (kind, value) = match MAC_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, bit)) => (1, bit),
            None => (4, crate::device::key_usage(&s.key).filter(|&u| u != 0)?),
        };
        if !first {
            v.extend_from_slice(&[6, wait as u8, (wait >> 8) as u8]);
        }
        v.extend_from_slice(&[down | kind, value, 0]);
        (wait, first) = (0, false);
    }
    (!v.is_empty() && v.len() <= MACRO_LEN).then_some(v)
}

/// The button bytes of a macro before `packets` gives it a slot (0x80 + its place in the app's
/// list), and its play bytes and record for `DeviceConfig::blocks`.
pub fn macro_key(n: usize, m: &crate::model::Macro) -> Option<([u8; 4], (u16, Vec<u8>))> {
    use crate::model::PlayMode;
    let rec = macro_record(m)?;
    let n = u8::try_from(n).ok().filter(|&n| n < 0x80)? | 0x80;
    let play: [u8; 4] = match m.mode {
        PlayMode::Loop if m.loops > 1 => [1, m.loops.min(255) as u8, 50, 0],
        PlayMode::Loop => [0, 1, 0, 0],
        PlayMode::WhileHeld => [2, 1, 50, 0],
        PlayMode::Toggle => [3, 1, 50, 0],
    };
    let mut b = play.to_vec();
    b.extend(rec);
    Some(([MACRO, 0, n, 0], (n as u16, b)))
}

pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let a = new.active as usize % 5;
    let (n, c) = (&new.profiles[a], &current.profiles[a]);
    for r in packets(d.found.model, a as u8, n, c, &new.blocks, &current.blocks) {
        d.set_feature(&r, r.len())?;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let mut back = new.clone();
    back.profiles[a] = n.clone();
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
    /// This protocol has more ways to be wrong than most, because a key reaches the wire
    /// through two shapes, `[2, mods, 0, 0]` for a lone modifier and `[2, 0, usage, 0]` for
    /// everything else, and a consumer key through a third.
    #[test]
    fn every_function_reads_back_as_the_one_that_was_written() {
        let mut n = 0;
        for (f, _) in MOUSE.iter() {
            let b = encode_func(f).unwrap_or_else(|| panic!("{f:?} does not encode"));
            assert_eq!(decode_func(b).as_ref(), Some(f), "{f:?} wrote {b:?}");
            n += 1;
        }
        for d in 1..=3u8 {
            assert_eq!(decode_func(encode_func(&Func::Dpi(d)).unwrap()), Some(Func::Dpi(d)));
            n += 1;
        }
        for i in 1..=crate::du::MEDIA.len() as u8 {
            if let Some(b) = encode_func(&Func::Media(i)) {
                assert_eq!(decode_func(b), Some(Func::Media(i)), "media {i} wrote {b:?}");
                n += 1;
            }
        }
        // the four lone modifiers, which take the other of the two key shapes
        for u in 0xe0..=0xe3u8 {
            let f = Func::Key(crate::device::usage_key(u));
            let b = encode_func(&f).unwrap_or_else(|| panic!("{f:?} does not encode"));
            assert_eq!(b[0], 2, "{f:?} did not take the key shape");
            assert_eq!(decode_func(b), Some(f.clone()), "{f:?} wrote {b:?}");
            n += 1;
        }
        // and an ordinary key, which must not collide with the modifier shape
        let a = Func::Key(crate::device::usage_key(0x04));
        assert_eq!(decode_func(encode_func(&a).unwrap()), Some(a));
        assert_eq!(encode_func(&Func::Disabled), Some([0, 0, 0, 0]));
        assert!(n >= 20, "only {n} functions round-tripped, a table must have shrunk");
    }

    /// Nothing changed, nothing sent but the mode. This protocol always states the mode, so
    /// the floor is one packet rather than none; anything above that is a button being
    /// rewritten for no reason, on a mouse whose flash has a finite life.
    #[test]
    fn an_unchanged_profile_sends_only_the_mode() {
        let m = crate::models::MODELS.iter().find(|m| matches!(m.proto, crate::models::Proto::Libdc)).unwrap();
        let p = prof(m.defaults.iter().map(|&c| c.to_le_bytes()).collect());
        assert_eq!(packets(m, 0, &p, &p, &[], &[]), vec![prop(MODE, &[0])]);
        let mut q = p.clone();
        q.buttons[0] = encode_func(&Func::Disabled).unwrap();
        let out = packets(m, 0, &q, &p, &[], &[]);
        assert_eq!(out.len(), 2, "a changed button sent {} packets", out.len());
        assert_eq!(out[1], prop(BUTTON + m.slot(0).off, &[0, 0, 0, 0, 0, 1, 0, 0]));
    }

    /// A macro becomes the record getWriteObj builds and the button firmware_manager.js
    /// writes, in a slot of its mode's own.
    #[test]
    fn a_macro_is_written_as_the_driver_writes_it() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let m = crate::models::MODELS.iter().find(|m| matches!(m.proto, crate::models::Proto::Libdc)).unwrap();
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut mac = Macro::new("x");
        mac.steps = vec![st(Action::Delay, "", 99), st(Action::Down, "Mouse Left", 0), st(Action::Delay, "", 0x1f4),
                         st(Action::Up, "Mouse Left", 0), st(Action::Down, "A", 0), st(Action::Delay, "", 9000), st(Action::Up, "A", 0)];
        assert_eq!(macro_record(&mac).unwrap(), vec![0x81, 1, 0, 6, 0xf4, 1, 1, 1, 0, 6, 0, 0, 0x84, 4, 0, 6, 0xff, 0x0f, 4, 4, 0]);
        mac.mode = PlayMode::WhileHeld;
        let (code, block) = macro_key(3, &mac).unwrap();
        assert_eq!(code, [MACRO, 0, 0x83, 0]);
        assert_eq!(&block.1[..4], &[2, 1, 50, 0]);
        let p = prof(m.defaults.iter().map(|&c| c.to_le_bytes()).collect());
        let mut q = p.clone();
        q.buttons[1] = code;
        let out = packets(m, 2, &q, &p, &[block.clone()], &[]);
        assert_eq!(out.len(), 3);
        let rec = macro_record(&mac).unwrap();
        let mut padded = rec.clone();
        padded.resize(MACRO_LEN, 0);
        assert_eq!(out[1], mem(0xc00 + 200 * 12, &padded), "mode 3 starts at slot 12");
        assert_eq!(out[2], prop(BUTTON + m.slot(1).off, &[4, 0, 12, rec.len() as u8, 2, 1, 50, 0]));
        assert_eq!(out[1][..8], [4, 4, 0xbb, 0xaa, 0x60, 0x15, 200, 0], "report 4 (up to 0x100 bytes), dcWrite, 0x1560");
        assert_eq!(packets(m, 2, &q, &q, &[block.clone()], &[block]).len(), 1, "sent already: only the mode");
    }

    /// The lighting goes out as setLight's pLights1, only once it is set and when it changes.
    #[test]
    fn lighting_is_set_lights() {
        let m = crate::models::MODELS.iter().find(|m| matches!(m.proto, crate::models::Proto::Libdc)).unwrap();
        let p = prof(m.defaults.iter().map(|&c| c.to_le_bytes()).collect());
        let mut prof_ = crate::model::Profile::default();
        prof_.lights_known = true;
        prof_.light_mode = 1;
        prof_.lights[1] = crate::model::LightMode { color: 0xffff00, brightness: 1, speed: 2 };
        let mut q = p.clone();
        lights_from_profile(&prof_, &mut q.image);
        assert_eq!(q.image, [0xff, 0xff, 0, 2, 0, 2, 1, 0, 0, 0]);
        let out = packets(m, 0, &q, &p, &[], &[]);
        assert_eq!(out[1], prop(LIGHTS, &q.image));
        assert_eq!(&out[1][..7], &[3, 6, 0xbb, 0xaa, 42, 0, 10]);
        assert_eq!(packets(m, 0, &q, &q, &[], &[]).len(), 1);
    }

    #[test]
    fn packets_follow_the_driver() {
        assert_eq!(encode_func(&Func::Forward), Some([1, 0x10, 0, 0]));
        assert_eq!(encode_func(&Func::Dpi(2)), Some([1, 0x21, 0, 0]));
        assert_eq!(decode_func([2, 4, 0, 0]).and_then(|f| encode_func(&f)), Some([2, 4, 0, 0]));
        assert_eq!(decode_func([3, 0, 0xe9, 0]).and_then(|f| encode_func(&f)), Some([3, 0, 0xe9, 0]));
        let r = prop(BUTTON + 3, &[1, 0x21, 0, 0, 0, 1, 0, 0]);
        assert_eq!(r.len(), 16);
        assert_eq!(&r[..10], &[2, 6, 0xbb, 0xaa, 65, 0, 8, 0, 1, 0x21]);
        // 300 cpi -> ceil(300 / 50) = 6
        assert_eq!(&prop(DPI, &[1, 6, 0, 6, 0, 0, 0, 0])[4..13], &[52, 0, 8, 0, 1, 6, 0, 6, 0]);
    }
}
