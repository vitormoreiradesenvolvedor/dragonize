//! xyui mice (DeviceDriver.exe + XYUI.dll, USB 1a2c:xxxx wired / 1a2c:8fff dongle; M821-AIR
//! build decompiled, tools/re/fleet/NOTES.md "xyui family"). The driver keeps the settings in
//! its own database and only sends them: nothing is read back. Interface usage page 0xff00,
//! usage 1; 64-byte output reports without a report id (FUN_0044d380):
//!   wired (config.xml type 601..700)  08 CMD ..
//!   2.4 GHz (type 701..)              bb aa 99 88 09 CMD ..
//! Commands: f9 DPI group `index, colour, cpi / 100 - 1` (FUN_004251a0, table DAT_005671c0 =
//! 100..12800; the colour is dpi_color<i>_value, the place of the button picked in MousePaletteDlg
//! in DAT_005671a4 = red green blue yellow magenta cyan white, `DPI_COLOURS` by default), f8 report rate 0..3 = 125 / 250 / 500 / 1000 Hz (FUN_0042f9e0, radios
//! 0x20d..0x210), f6 key `profile, key_value, func_value` (FUN_00426fa0; the function type is
//! not sent), f7 profile, fc lighting, fb reset, f0 macro blocks.
//! Function values (FUN_00426730): d0 left, d1 right, d2 middle, d3 forward, d4 back, d5 DPI+,
//! d6 DPI-, d8 DPI cycle; e8..f9 consumer functions (the xyui keyboards' table, kbd.rs);
//! other values are HID key usages. The layouts' defaults use 1 left, 2 middle, 3 right,
//! 5 forward, 6 back (type 1). Profile = the driver's database row id, 1 for its first profile
//! (assumed: the mouse's own profile numbering is not in the driver).
//! Lighting (FUN_0042c060): `fc MODE-1 BRIGHT SPEED BUTTON DIR R G B`, the database row of the
//! mode as it stands (t_light_data): brightness 0..brightness_max and speed 0..speed_max as the
//! sliders give them, the colour button 0..7 (FUN_0042cdc0; 7 = colourful, the default), the
//! direction radio, the colour as a COLORREF's bytes (default 0x0051c9). Every field goes out
//! whatever the mode shows (layout attribute, gen_xy_lights.py).
//! Macros (FUN_00426cb0): a key that plays one gets no f6; its macro goes as f0..f5, 23 bytes
//! each, of one 0x8a-byte block `profile | loop, key, times, count, events` (`macro_block`).

use crate::device::{Device, DeviceConfig, DeviceProfile, MACRO_SLOT, MACRO_SLOTS};
use crate::model::Func;

/// The 2.4 GHz dongle every xyui mouse of the fleet pairs with.
pub const DONGLE: u16 = 0x8fff;
const PROFILE: u8 = 1;
/// dpi_color0..4_value of a new database (0x402c7f..): red, blue, green, cyan, magenta.
const DPI_COLOURS: [u8; 5] = [0, 2, 1, 5, 4];

/// Consumer usage of the app's media functions (du.rs order) -> xyui function value.
const MEDIA: [(u16, u8); 7] = [(0xcd, 0xee), (0xb7, 0xec), (0xb6, 0xed), (0xb5, 0xef), (0xe9, 0xea), (0xea, 0xe9), (0xe2, 0xeb)];

include!("xy_lights.in");

pub fn light(key: &str) -> Option<&'static crate::models::MouseLight> {
    LIGHTS.iter().find(|(k, _)| *k == key).map(|(_, l)| l)
}

/// The colour buttons (FUN_0043cfe0 creation order, ids 0x23c.., COLORREFs as RGB); 7 = colourful.
const BUTTONS: [u32; 7] = [0xff0000, 0x0000ff, 0x00ff00, 0x00ffff, 0xffff00, 0xff00ff, 0xffffff];
const COLOURFUL: u8 = 7;
const DEFAULT_RGB: u32 = 0xc95100;

/// The lighting packet for the profile's mode, kept in the profile image (the driver's database
/// row, nothing read back), empty while the lighting is not set.
pub fn lights_from_profile(model: &crate::models::Model, p: &crate::model::Profile, img: &mut Vec<u8>) {
    let Some(ml) = light(model.key) else { return };
    let (Some(m), Some(l)) = (ml.modes.get(p.light_mode), p.lights.get(p.light_mode)) else { return };
    if !p.lights_known {
        return;
    }
    let level = |t: &[u8], i: u8| t.get(i as usize).or(t.last()).copied().unwrap_or(0);
    let dist = |a: u32, b: u32| (0..3).map(|k| ((a >> (8 * k)) as u8).abs_diff((b >> (8 * k)) as u8) as u32).sum::<u32>();
    let button = if m.random {
        (0..BUTTONS.len()).min_by_key(|&k| dist(BUTTONS[k], l.color)).unwrap_or(0) as u8
    } else {
        COLOURFUL
    };
    let c = if m.rgb { l.color } else { DEFAULT_RGB };
    *img = vec![0xfc, m.hw.wrapping_sub(1), level(ml.light, l.brightness), level(ml.speed, l.speed), button, 0,
                (c >> 16) as u8, (c >> 8) as u8, c as u8];
}

/// The 65 bytes written for `payload` (CMD ..): no report id, then the wired / dongle prefix.
pub fn packet(dongle: bool, payload: &[u8]) -> Vec<u8> {
    let mut p = vec![0u8; 65];
    let head: &[u8] = if dongle { &[0xbb, 0xaa, 0x99, 0x88, 0x09] } else { &[0x08] };
    p[1..1 + head.len()].copy_from_slice(head);
    p[1 + head.len()..1 + head.len() + payload.len()].copy_from_slice(payload);
    p
}

/// Codes that name a mouse button in the same byte a key usage goes in, which every xyui
/// product's `defaults` confirm: [1, 3, 2, 5, 6] is Click, Menu, Middle, Forward, Back.
const MOUSE_CODES: [u8; 5] = [1, 2, 3, 5, 6];

pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    let v = match f {
        Func::Click => 0xd0,
        Func::Menu => 0xd1,
        Func::Middle => 0xd2,
        Func::Forward => 0xd3,
        Func::Back => 0xd4,
        Func::Dpi(1) => 0xd8,
        Func::Dpi(2) => 0xd5,
        Func::Dpi(3) => 0xd6,
        Func::Key(k) => match crate::device::key_usage(k)? {
            // This protocol holds a key as its bare HID usage in the same byte that holds a
            // mouse button, and the two overlap: every product's own defaults are
            // [1, 3, 2, 5, 6], which is Click, Menu, Middle, Forward, Back, so 5 and 6 are
            // taken. Usage 5 is B and usage 6 is C. Writing those would silently turn the
            // key into Forward or Back, so they are refused and the button keeps what it
            // had. The protocol cannot say B or C, and pretending otherwise sets a function
            // nobody asked for.
            u if MOUSE_CODES.contains(&u) => return None,
            u => u,
        },
        Func::Media(i) => {
            let u = *crate::du::MEDIA.get((*i as usize).checked_sub(1)?)?;
            MEDIA.iter().find(|m| m.0 == u)?.1
        }
        Func::Raw(b) => return Some(*b),
        _ => return None,
    };
    Some([v, 0, 0, 0])
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    Some(match b[0] {
        0xd0 | 1 => Func::Click,
        0xd1 | 3 => Func::Menu,
        0xd2 | 2 => Func::Middle,
        0xd3 | 5 => Func::Forward,
        0xd4 | 6 => Func::Back,
        0xd8 => Func::Dpi(1),
        0xd5 => Func::Dpi(2),
        0xd6 => Func::Dpi(3),
        v if v >= 0xe8 => {
            let u = MEDIA.iter().find(|m| m.1 == v)?.0;
            Func::Media(crate::du::MEDIA.iter().position(|&m| m == u)? as u8 + 1)
        }
        v if (4..0xe8).contains(&v) => Func::Key(crate::device::usage_key(v)),
        _ => return None,
    })
}

/// What the app assumes the mouse holds: the layout's default keys; DPI and rate unknown
/// (always sent).
fn blank(model: &crate::models::Model) -> DeviceConfig {
    let buttons = model.defaults.iter().map(|&c| c.to_le_bytes()).collect();
    let p = DeviceProfile { stage: 0xff, stages: [[0; 5]; 5], polling_ms: 0, buttons, led: [0; 7], image: Vec::new() };
    DeviceConfig { active: 0, profiles: vec![p; 5], macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() }
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    Ok(blank(d.found.model))
}

/// The packets that turn `c` into `n` (one profile: the UI's current one).
pub fn packets(model: &crate::models::Model, n: &DeviceProfile, c: &DeviceProfile) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for (i, (a, b)) in n.buttons.iter().zip(&c.buttons).enumerate() {
        // a macro key is sent as its block (write_config)
        if a != b && a[0] != MACRO {
            out.push(vec![0xf6, PROFILE, model.slot(i).off as u8, a[0]]);
        }
    }
    if n.polling_ms != c.polling_ms {
        out.push(vec![0xf8, [8, 4, 2, 1].iter().position(|&m| m == n.polling_ms).unwrap_or(3) as u8]);
    }
    if n.stages != c.stages || n.stage != c.stage {
        // each f9 also selects its group: the current stage goes last
        let cur = (n.stage as usize).min(4);
        for i in (0..5).filter(|&i| i != cur).chain([cur]) {
            out.push(vec![0xf9, i as u8, DPI_COLOURS[i], n.stages[i][1]]);
        }
    }
    if !n.image.is_empty() && n.image != c.image {
        out.push(n.image.clone());
    }
    out
}

pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let pid = std::fs::read_to_string(d.found.usb.join("idProduct")).ok().and_then(|s| u16::from_str_radix(s.trim(), 16).ok());
    let dongle = pid == Some(DONGLE);
    let (n, c) = (&new.profiles[new.active as usize % 5], &current.profiles[new.active as usize % 5]);
    for p in packets(d.found.model, n, c) {
        d.write_report(&packet(dongle, &p))?;
        // the driver waits 100 ms after every command
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    for (_, block) in new.blocks.iter().filter(|b| !current.blocks.contains(b)) {
        for (i, part) in block.chunks(23).enumerate() {
            let mut p = vec![0xf0 + i as u8];
            p.extend_from_slice(part);
            d.write_report(&packet(dongle, &p))?;
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    let mut back = new.clone();
    for p in back.profiles.iter_mut() {
        *p = n.clone();
    }
    Ok(back)
}

// ------------------------------------------------------------------ macros
//
// Block (FUN_00426cb0, FUN_00427220): [0] profile | loop (0 the play count, 0x10 until the key
// is released, 0x20 until any key is pressed), [1] the key's layout value, [2] play count
// (1-99), [3] number of events, then two bytes an event: HID usage (FUN_0044fba0 from the
// recorded virtual key), FUN_00421200(released, delay ms). Only key events are sent.

/// What a macro key holds in the app's button bytes: the block carries the rest.
const MACRO: u8 = 0xf0;
pub const MACRO_EVENTS: usize = (0x8a - 4) / 2;

/// FUN_00421200: release bit, then 10 ms steps to 310, 50 ms steps to 1550 and 100 ms steps
/// to 3100 (the same unit bits: the driver cannot tell those two apart), 1 s steps to 31 s.
pub fn delay_byte(up: bool, ms: i32) -> u8 {
    let d = ms.min(31000);
    let b = match d {
        ..=-1 => 0,
        ..=10 => 1,
        ..=310 => d / 10,
        ..=1550 => 0x20 | d / 50,
        ..=3100 => 0x20 | d / 100,
        _ => 0x60 | d / 1000,
    } as u8 | if up { 0x80 } else { 0 };
    // a byte under 2 is sent as 1
    b.max(1)
}

/// The usages the driver's recorder gives a key (FUN_0044fba0).
fn recordable(u: u8) -> bool {
    matches!(u, 0x04..=0x65 | 0x68..=0x73 | 0x88..=0x8b | 0xe0..=0xe7)
}

/// The window's macro as the block's events: a delay goes with the key event before it.
pub fn macro_events(m: &crate::model::Macro) -> Option<Vec<(u8, bool, u32)>> {
    events(m, MACRO_EVENTS)
}

/// `macro_events`, for a block that holds `max` events (the xyui keyboards' is larger).
pub fn events(m: &crate::model::Macro, max: usize) -> Option<Vec<(u8, bool, u32)>> {
    use crate::model::Action;
    let mut v: Vec<(u8, bool, u32)> = Vec::new();
    for s in &m.steps {
        let up = match s.action {
            Action::Delay => {
                v.last_mut()?.2 += s.ms;
                continue;
            }
            Action::Down => false,
            Action::Up => true,
        };
        let u = crate::device::key_usage(&s.key).filter(|&u| recordable(u))?;
        v.push((u, up, 0));
    }
    (!v.is_empty() && v.len() <= max).then_some(v)
}

/// The block of button `i` playing `m`, and the bytes its button keeps in the app.
pub fn macro_block(model: &crate::models::Model, i: usize, m: &crate::model::Macro) -> Option<([u8; 4], (u16, Vec<u8>))> {
    use crate::model::PlayMode;
    let ev = macro_events(m)?;
    let key = model.slot(i).off as u8;
    let (mode, times) = match m.mode {
        PlayMode::Loop => (0, m.loops.clamp(1, 99) as u8),
        PlayMode::WhileHeld => (0x10, 1),
        PlayMode::Toggle => (0x20, 1),
    };
    let mut b = vec![0u8; 0x8a];
    b[..4].copy_from_slice(&[PROFILE | mode, key, times, ev.len() as u8]);
    for (j, &(u, up, ms)) in ev.iter().enumerate() {
        b[4 + 2 * j] = u;
        b[5 + 2 * j] = delay_byte(up, ms.min(i32::MAX as u32) as i32);
    }
    Some(([MACRO, mode, times, ev.len() as u8], (key as u16, b)))
}

#[cfg(test)]
mod tests {
    include!("xy_driver_macros.in");

    /// FUN_00421200 run over every delay it is given, against `delay_byte`.
    #[test]
    fn delays_are_the_drivers_own() {
        for up in [false, true] {
            let steps: Vec<_> = DELAY_STEPS.iter().filter(|s| s.0 == up as u8).collect();
            for d in -20..=33000 {
                let want = steps.iter().rev().find(|s| s.1 <= d).unwrap().2;
                assert_eq!(delay_byte(up, d), want, "up {up} delay {d}");
            }
        }
        for u in (0..=0xffu8).filter(|&u| recordable(u)) {
            assert!(VK_USAGE.iter().any(|v| v.1 == u as u32), "usage {u:#x} is one the recorder gives");
        }
    }

    /// The lighting row as FUN_0042c060 sends it: mode - 1, the sliders' levels, the colour button.
    #[test]
    fn lighting_is_the_rows_packet() {
        let model = crate::models::by_key("m821-air").unwrap();
        let ml = model.mouse_lights().0.expect("listed");
        assert_eq!((ml.light.len(), ml.speed.len()), (6, 3));
        let mut p = crate::model::Profile::default();
        p.lights_known = true;
        p.light_mode = ml.modes.iter().position(|m| m.name == "Steady").unwrap();
        p.lights = vec![crate::model::LightMode { color: 0x102030, brightness: 5, speed: 1 }; ml.modes.len()];
        let mut img = Vec::new();
        lights_from_profile(model, &p, &mut img);
        assert_eq!(img, [0xfc, 4, 5, 1, COLOURFUL, 0, 0x10, 0x20, 0x30]);
        p.light_mode = ml.modes.iter().position(|m| m.name == "Breathing").unwrap();
        p.lights[p.light_mode].color = 0x0000f0;
        lights_from_profile(model, &p, &mut img);
        assert_eq!(img, [0xfc, 5, 5, 1, 1, 0, 0xc9, 0x51, 0]);
        let wired = &packet(false, &img)[..4];
        assert_eq!(wired, [0, 0x08, 0xfc, 5]);
    }

    /// A window macro becomes the block FUN_00426cb0 sends, in its six packets.
    #[test]
    fn a_macro_is_the_block_the_driver_sends() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Xyui).unwrap();
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("x");
        m.steps = vec![st(Action::Down, "LCtrl", 0), st(Action::Down, "A", 0), st(Action::Delay, "", 400),
                       st(Action::Up, "A", 0), st(Action::Up, "LCtrl", 0), st(Action::Delay, "", 2000)];
        m.loops = 150;
        let (code, (key, b)) = macro_block(model, 1, &m).unwrap();
        assert_eq!(key, model.slot(1).off);
        assert_eq!(code, [MACRO, 0, 99, 4]);
        assert_eq!(&b[..12], &[PROFILE, key as u8, 99, 4, 0xe0, 1, 4, 0x28, 4, 0x81, 0xe0, 0x80 | 0x34]);
        assert_eq!(b.len(), 6 * 23);
        m.mode = PlayMode::WhileHeld;
        assert_eq!(macro_block(model, 1, &m).unwrap().1 .1[0], PROFILE | 0x10);
        m.steps.push(st(Action::Down, "Mouse Left", 0));
        assert!(macro_block(model, 1, &m).is_none(), "the driver sends key events only");
    }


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

    /// B and C cannot be put on a button here, and must not be written as something else.
    ///
    /// Usage 5 is B and usage 6 is C, and this protocol holds a key in the same byte as a
    /// mouse button, where 5 and 6 are Forward and Back. Every product's own defaults say
    /// so: [1, 3, 2, 5, 6]. Before this, asking for B set the button to Forward with
    /// nothing said. Refusing leaves the button as it was, which is the honest answer.
    #[test]
    fn a_key_that_would_mean_a_mouse_button_is_refused_not_mistaken() {
        for (name, code) in [("B", 5u8), ("C", 6)] {
            assert_eq!(crate::device::key_usage(name), Some(code));
            assert_eq!(encode_func(&Func::Key(name.into())), None, "{name} must not encode");
            // and the code keeps meaning the button it means
            assert!(matches!(decode_func([code, 0, 0, 0]), Some(Func::Forward | Func::Back)));
        }
        // the letter either side still works: A is usage 4, D is 7
        for name in ["A", "D"] {
            let b = encode_func(&Func::Key(name.into())).unwrap();
            assert_eq!(decode_func(b), Some(Func::Key(name.into())));
        }
    }
    use super::*;

    #[test]
    fn packets_follow_the_driver() {
        assert_eq!(&packet(false, &[0xf8, 3])[..4], &[0, 0x08, 0xf8, 3]);
        assert_eq!(&packet(true, &[0xf9, 1, 1, 15])[..10], &[0, 0xbb, 0xaa, 0x99, 0x88, 0x09, 0xf9, 1, 1, 15]);
        assert_eq!(encode_func(&Func::Back), Some([0xd4, 0, 0, 0]));
        assert_eq!(decode_func([6, 0, 0, 0]), Some(Func::Back));
        assert_eq!(encode_func(&Func::Dpi(1)), Some([0xd8, 0, 0, 0]));
        // mute: consumer 0xe2 = xyui 0xeb
        let m = Func::Media(7);
        assert_eq!(encode_func(&m), Some([0xeb, 0, 0, 0]));
        assert_eq!(decode_func([0xeb, 0, 0, 0]), Some(m));
        assert_eq!(decode_func([0x04, 0, 0, 0]), Some(Func::Key(crate::device::usage_key(4))));
    }

    #[test]
    fn dpi_groups_keep_the_drivers_colours() {
        let model = crate::models::by_key("m821-air").unwrap();
        let c = blank(model).profiles[0].clone();
        let mut n = c.clone();
        n.stage = 1;
        for (i, s) in n.stages.iter_mut().enumerate() {
            s[1] = [3, 7, 15, 23, 31][i];
        }
        let p = packets(model, &n, &c);
        assert_eq!(p, [vec![0xf9, 0, 0, 3], vec![0xf9, 2, 1, 15], vec![0xf9, 3, 5, 23], vec![0xf9, 4, 4, 31], vec![0xf9, 1, 2, 7]]);
    }
}
