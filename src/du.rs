//! duilib mice (Evision firmware, USB 320f:xxxx wired / 2.4 GHz dongle) configured by
//! Redragon's DuiLib drivers (M916-PLUS build decompiled; tools/re/fleet/NOTES.md
//! "duilib mice"). Same 64-byte packets as the HidServ keyboards (kbd.rs `hs_packet`) on the
//! usage page 0xff1c / usage 0x92 interface:
//!   04 SUM_LO SUM_HI CMD LEN OFF_LO OFF_HI 00 DATA      SUM = bytes 3..63
//!   the answer echoes CMD at [3]; [7] 0xff / 0xfe = refused; data from [8]
//! Commands (FUN_00484bf0 ..): 01 / 02 begin / end of a write, 03 device info (0x22 bytes),
//! 04 write it back (first run: [7] 0 -> 0x16), 05 / 06 read / write settings, 07 / 09 read /
//! write the key table (3 bytes per key), 0xaa does the dongle see the mouse ([8] = 0xff).
//! Info (FUN_004af040): [0] 0x55aa, [5] number of keys, [7] the build's "initialised" flag
//! (`init_flag`), [9] sensor, [0xb] DPI step, [0xc] DPI max, [0xe] DPI min.
//! Settings: [0] active profile; profile p at p * 0x80, 0x57 bytes (FUN_004b2830 / 004af610):
//!   01 light mode  02 brightness  03 4 - speed  04 direction  05 colourful  06 R  07 G  08 B
//!   0b report rate (0 125 .. 3 1000 Hz)  0c current stage
//!   0e + 9i  stage i (7): enabled, ?, DPI (2 bytes; sensor 8925: one byte written twice), ?, ?, R, G, B
//!   4d-50 sleep timers  51 debounce  52 lift-off  53 linear correction  54 ripple  56 light mode
//! Key codes [type, p1, p2] (FUN_00410db0 and its tables): 10 mouse button mask, 13 DPI
//! (1 +, 2 -, 3 cycle), 20 key (p1 modifier mask, p2 usage), 30 consumer usage (lo, hi),
//! 40 system, 14 fire (interval ms, count), 11 / 12 swing / wheel, 70 / 71 macro.
//! Macros (M916-LIT build, FUN_004ac3f0 / FUN_004acd60, `macro_image`): the key holds
//! `70 n mode` (mode 0 once, 1 until released, 2 until pressed again, 3 stop at release) or
//! `71 n times`, n = the macro's place in an image of every macro the keys play, numbered by
//! first appearance, written with command 0x15 from 0 between 01 and 02.
//! Lighting (FUN_004aba70 reads, the slider handlers FUN_00470010 / FUN_00470100 set): block
//! 01 = the mode's "value" in default_light.json group 1 (`du_lights.in`), 02 brightness 0..4,
//! 03 = 4 - speed, 06-08 R G B; 04 direction and 05 colourful stay as the mouse holds them.
//! The sensor extras are left as the mouse holds them.

use std::sync::Mutex;

use crate::device::{Device, DeviceConfig, DeviceProfile, MACRO_SLOT, MACRO_SLOTS};
use crate::model::Func;

const BLOCK: usize = 0x57;
const STRIDE: u16 = 0x80;
const CHUNK: usize = 0x38;
const STAGE: usize = 0x0e;

/// What the mouse said about its sensor (command 3): the DPI codec depends on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Info {
    pub sensor: u16,
    pub step: u8,
    pub max: u16,
    pub min: u16,
    /// Room for macros, in 0x80-byte units (info [6], checked by FUN_004acd60).
    pub macro_room: u8,
}

static INFO: Mutex<Option<(Info, &'static [(u32, u16)])>> = Mutex::new(None);

/// The CPI the driver shows for a register value (FUN_004b8470).
pub fn cpi(i: &Info, raw: u32) -> u32 {
    let (step, min) = (i.step.max(1) as u32, i.min as u32);
    match i.sensor {
        0x3325 if raw <= 0x30 => raw * step + min,
        0x3325 => step * 0x30 + (raw - 0x30) * 200 + min,
        0x3395 => raw * 50 + 50,
        0x8925 if raw <= 99 => raw * 50 + 50,
        0x8925 => (raw - 50) * 100 + 100,
        0x3104 => match raw {
            0 => 200,
            1 => 400,
            2..=0x34 => (raw - 2) * 50 + 400,
            _ => (raw.saturating_sub(0x36) * 100 + 3000).min(8000),
        },
        0x0070 if raw <= 30000 => raw + 10,
        0x0070 if raw > 0x7526 => (raw + 10 + (raw & 1)).min(45000),
        0x0070 => raw,
        _ => raw * step + min,
    }
}

/// (cpi, register) of the DPI slider: the driver's ranges (FUN_004af040), 0x70 in 10-CPI steps.
pub fn table(i: &Info) -> Vec<(u32, u16)> {
    let raws: Vec<u32> = match i.sensor {
        0x8925 => (0..=0x95).collect(),
        0x3395 => (0..=0x207).collect(),
        0x3104 => (0..=(i.max as u32).saturating_sub(10)).collect(),
        0x0070 => (40..=44990).step_by(10).collect(),
        _ => (0..=0xffff).take_while(|&r| cpi(i, r) <= (i.max as u32).max(i.min as u32 + 1)).collect(),
    };
    raws.into_iter().map(|r| (cpi(i, r), r as u16)).collect()
}

/// The table of the mouse last read, once its sensor is known.
pub fn runtime_table() -> Option<&'static [(u32, u16)]> {
    INFO.lock().ok()?.map(|(_, t)| t)
}

fn set_info(i: Info) {
    let Ok(mut g) = INFO.lock() else { return };
    if g.is_none_or(|(old, _)| old != i) {
        *g = Some((i, Box::leak(table(&i).into_boxed_slice())));
    }
}

fn one_byte_dpi() -> bool {
    // before any read: the generator's guess (gen_duilib.py), 8925 = a 150-step table
    INFO.lock().ok().and_then(|g| g.map(|(i, _)| i.sensor == 0x8925)).unwrap_or(crate::models::current().dpi_values().len() == 0x96)
}

pub(crate) fn cmd(d: &Device, c: u8, off: u16, len: u8, data: &[u8]) -> std::io::Result<Vec<u8>> {
    let pkt = crate::kbd::hs_packet(c, off, len, data);
    for _ in 0..4 {
        while d.read_report(0)?.is_some() {}
        d.write_report(&pkt)?;
        for _ in 0..4 {
            match d.read_report(300)? {
                Some(r) if r.len() >= 8 && r[0] == 4 && r[3] == c => {
                    if c != 0xaa && (r[7] == 0xff || r[7] == 0xfe) {
                        return Err(std::io::Error::other(format!("device refused command {c:02x} ({:02x})", r[7])));
                    }
                    return Ok(r);
                }
                Some(_) => continue,
                None => break,
            }
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer (wireless device asleep or off?)"))
}

pub(crate) fn read(d: &Device, c: u8, off: u16, n: usize) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        let k = (n - out.len()).min(CHUNK);
        let r = cmd(d, c, off + out.len() as u16, k as u8, &[])?;
        out.extend_from_slice(r.get(8..8 + k).ok_or_else(|| std::io::Error::other("short answer"))?);
    }
    Ok(out)
}

pub(crate) fn write(d: &Device, c: u8, off: u16, data: &[u8]) -> std::io::Result<()> {
    for (i, ch) in data.chunks(CHUNK).enumerate() {
        cmd(d, c, off + (i * CHUNK) as u16, ch.len() as u8, ch)?;
    }
    Ok(())
}

/// Byte 7 of the info block: the flag the driver of each build accepts as "this mouse holds a
/// configuration" and writes to a factory-fresh one. The M916-PLUS build uses 0x16
/// (FUN_004af040), the M916-LIT build 0x01 (`cmp byte [ecx+0x153b], 1` at 0x4ab794 and
/// `mov byte [ecx+0x153b], 1` on a fresh mouse, Redragon M916-LIT-1K.exe sha256 b9ef889b).
/// `info` accepts any non-zero flag, whichever driver wrote it, and only sends this one when the
/// mouse is fresh, so the Windows driver still recognises its own value afterwards.
fn init_flag(m: &crate::models::Model) -> u8 {
    match m.key {
        "m916-lit" => 0x01,
        _ => 0x16,
    }
}

/// Info block; initialises a factory-fresh mouse the way the driver does.
pub(crate) fn info(d: &Device) -> std::io::Result<(Info, usize)> {
    let pid = std::fs::read_to_string(d.found.usb.join("idProduct")).ok().and_then(|s| u16::from_str_radix(s.trim(), 16).ok());
    if pid.is_some_and(|p| p != d.found.model.pid) {
        // the dongle answers for the mouse only while it is linked (Hid2_4GDeviceIsLink)
        let r = cmd(d, 0xaa, 0, 0, &[])?;
        if r.get(8) != Some(&0xff) || r[7] == 0xff || r[7] == 0xfe {
            return Err(std::io::Error::other("the dongle does not see the device (asleep or off?)"));
        }
    }
    let mut b = read(d, 3, 0, 0x22)?;
    let le = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    if b[7] == 0 {
        if le(0) != 0x55aa {
            return Err(std::io::Error::other("the device reports no configuration (not initialised)"));
        }
        b[7] = init_flag(d.found.model);
        cmd(d, 1, 0, 0, &[])?;
        write(d, 4, 0, &b)?;
        cmd(d, 2, 0, 0, &[])?;
    }
    let le = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    Ok((Info { sensor: le(9), step: b[0xb], max: le(0xc), min: le(0xe), macro_room: b[6] }, b[5] as usize))
}

fn rate_ms(code: u8) -> u8 {
    [8, 4, 2, 1].get(code as usize).copied().unwrap_or(1)
}

fn decode(model: &crate::models::Model, image: &[u8], one_byte: bool) -> DeviceProfile {
    let blk = &image[..BLOCK];
    let keys = &image[BLOCK..];
    let mut stages = [[0u8; 5]; 5];
    for (i, s) in stages.iter_mut().enumerate() {
        let o = STAGE + 9 * i;
        let reg = if one_byte { blk[o + 2] as u16 } else { u16::from_le_bytes([blk[o + 2], blk[o + 3]]) };
        *s = [(blk[o] != 0) as u8, reg as u8, (reg >> 8) as u8, reg as u8, (reg >> 8) as u8];
    }
    let buttons = model.buttons.iter().map(|b| {
        let o = 3 * b.off as usize;
        keys.get(o..o + 3).map_or([0; 4], |k| [k[0], k[1], k[2], 0])
    }).collect();
    DeviceProfile {
        stage: blk[0xc].min(4),
        stages,
        polling_ms: rate_ms(blk[0xb]),
        buttons,
        led: [0; 7],
        image: image.to_vec(),
    }
}

/// The profile block and key table with the profile's settings put in.
pub fn encode(model: &crate::models::Model, p: &DeviceProfile, one_byte: bool) -> Vec<u8> {
    let mut img = p.image.clone();
    if img.len() < BLOCK {
        img.resize(BLOCK, 0);
    }
    let blk = &mut img[..BLOCK];
    if rate_ms(blk[0xb]) != p.polling_ms {
        blk[0xb] = [8, 4, 2, 1].iter().position(|&m| m == p.polling_ms).unwrap_or(3) as u8;
    }
    blk[0xc] = p.stage;
    for (i, s) in p.stages.iter().enumerate() {
        let o = STAGE + 9 * i;
        blk[o] = s[0];
        if one_byte {
            blk[o + 2] = s[1];
            blk[o + 3] = s[1];
        } else {
            blk[o + 2] = s[1];
            blk[o + 3] = s[2];
        }
    }
    for (b, c) in model.buttons.iter().zip(&p.buttons) {
        let o = BLOCK + 3 * b.off as usize;
        if let Some(k) = img.get_mut(o..o + 3) {
            k.copy_from_slice(&c[..3]);
        }
    }
    img
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let (inf, nkeys) = info(d)?;
    set_info(inf);
    let active = read(d, 5, 0, 1)?[0];
    let mut image = read(d, 5, active as u16 * STRIDE, BLOCK)?;
    image[0] = active;
    image.extend(read(d, 7, 0, 3 * nkeys.min(0xaa))?);
    let p = decode(model, &image, inf.sensor == 0x8925);
    // the active profile only; the UI's other four stay local (like the CompX mice)
    Ok(DeviceConfig { active: 0, profiles: vec![p; 5], macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() })
}

pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let one = one_byte_dpi();
    let new = &number_macros(new)?;
    if let Some((_, img)) = new.blocks.first() {
        let room = INFO.lock().ok().and_then(|g| g.map(|(i, _)| i.macro_room as usize * 0x80)).unwrap_or(0);
        if img.len() > room {
            return Err(std::io::Error::other(format!("the macros take {} bytes, the mouse holds {room}", img.len())));
        }
        // before the keys that play them
        cmd(d, 1, 0, 0, &[])?;
        write(d, 0x15, 0, img)?;
        cmd(d, 2, 0, 0, &[])?;
    }
    let (n, c) = (encode(model, &new.profiles[0], one), encode(model, &current.profiles[0], one));
    let active = n[0];
    if n[..BLOCK] != c[..BLOCK] {
        cmd(d, 1, 0, 0, &[])?;
        write(d, 6, active as u16 * STRIDE, &n[..BLOCK])?;
        cmd(d, 2, 0, 0, &[])?;
    }
    if n[BLOCK..] != c[BLOCK..] {
        cmd(d, 1, 0, 0, &[])?;
        write(d, 9, 0, &n[BLOCK..])?;
        cmd(d, 2, 0, 0, &[])?;
    }
    let back = read_config(d)?;
    let want = decode(model, &n, one);
    let a = &back.profiles[0];
    if (a.stage, a.polling_ms, &a.buttons, a.stages) != (want.stage, want.polling_ms, &want.buttons, want.stages) {
        return Err(std::io::Error::other("read-back differs from what was written"));
    }
    Ok(back)
}

// ------------------------------------------------------------------ lighting

include!("du_lights.in");

/// The light modes of a duilib mouse, if its package lists them.
pub fn light(key: &str) -> Option<&'static crate::models::MouseLight> {
    LIGHTS.iter().find(|(k, _)| *k == key).map(|(_, l)| l)
}

/// The window's lighting from the profile block (the mode is the first one of that value, as
/// the driver's reader finds it; an unknown mode leaves the lighting unedited).
pub fn lights_to_profile(model: &crate::models::Model, img: &[u8], p: &mut crate::model::Profile) {
    let (Some(ml), Some(b)) = (model.mouse_lights().0, img.get(..BLOCK)) else { return };
    let Some(i) = ml.modes.iter().position(|m| m.hw == b[1]) else { return };
    p.lights_known = true;
    p.light_mode = i;
    let color = (b[6] as u32) << 16 | (b[7] as u32) << 8 | b[8] as u32;
    let l = crate::model::LightMode { color, brightness: crate::compx::place(ml.light, b[2]), speed: crate::compx::place(ml.speed, b[3]) };
    p.lights.resize(p.lights.len().max(ml.modes.len()), l.clone());
    for x in p.lights.iter_mut().take(ml.modes.len()) {
        *x = l.clone();
    }
}

/// The window's lighting put into the profile block: what the mode does not take stays.
pub fn lights_from_profile(model: &crate::models::Model, p: &crate::model::Profile, img: &mut [u8]) {
    if !p.lights_known || img.len() < BLOCK {
        return;
    }
    let Some((ml, m)) = model.mouse_lights().0.and_then(|ml| ml.modes.get(p.light_mode).map(|m| (ml, m))) else { return };
    let Some(l) = p.lights.get(p.light_mode) else { return };
    img[1] = m.hw;
    if m.color {
        img[6..9].copy_from_slice(&[(l.color >> 16) as u8, (l.color >> 8) as u8, l.color as u8]);
    }
    if let (true, Some(&v)) = (m.light, ml.light.get(l.brightness as usize)) {
        img[2] = v;
    }
    if let (true, Some(&v)) = (m.speed, ml.speed.get(l.speed as usize)) {
        img[3] = v;
    }
}

// ------------------------------------------------------------------ macros
//
// The image FUN_004acd60 sends (command 0x15, offset 0):
//   00 55aa   02 its length   04 number of macros N   06-0f left as the heap had them (0 here)
//   10 + 2i   offset of macro i
//   macro     event count (2 bytes), 2 bytes the driver leaves unset (0 here), 4 bytes an event:
//             delay before it (2 bytes, ms), type | 0x80 when pressed, value
// Types (the recorder, FUN_0042f5xx / FUN_00433xxx): 1 mouse button (1 left, 2 right, 4 middle,
// 8 back, 0x10 forward), 9 modifier (LCtrl 1 .. RWin 0x80), 0x0a key (usage). At most 0x40
// events a macro, and the image within info [6] * 0x80 bytes.

/// One event of a duilib macro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuEvent {
    pub kind: u8,
    pub value: u8,
    pub press: bool,
    pub delay: u16,
}

pub const MACRO_EVENTS: usize = 0x40;

/// The usages the driver's recorder gives a key (its table at 0x6d1e88).
fn recordable(u: u8) -> bool {
    matches!(u, 0x04..=0x31 | 0x33..=0x65 | 0x85 | 0x87..=0x8b | 0x90 | 0x91)
}

/// The image of macros, in the order the keys number them.
pub fn macro_image(macros: &[Vec<DuEvent>]) -> Vec<u8> {
    let mut v = vec![0u8; 0x10 + 2 * macros.len()];
    for (i, m) in macros.iter().enumerate() {
        let at = v.len() as u16;
        v[0x10 + 2 * i..0x12 + 2 * i].copy_from_slice(&at.to_le_bytes());
        v.extend_from_slice(&(m.len() as u16).to_le_bytes());
        v.extend_from_slice(&[0, 0]);
        for e in m {
            v.extend_from_slice(&e.delay.to_le_bytes());
            v.push(e.kind | if e.press { 0x80 } else { 0 });
            v.push(e.value);
        }
    }
    let len = v.len() as u16;
    v[..6].copy_from_slice(&[0xaa, 0x55, len as u8, (len >> 8) as u8, macros.len() as u8, (macros.len() >> 8) as u8]);
    v
}

const MAC_BUTTONS: [(&str, u8); 5] =
    [("Mouse Left", 1), ("Mouse Right", 2), ("Mouse Middle", 4), ("Mouse Back", 8), ("Mouse Forward", 0x10)];

/// The window's macro as events, the way the driver's recorder makes them: a delay is the
/// time before the event that follows it (16 bits); a trailing delay has no event to go with.
pub fn macro_events(m: &crate::model::Macro) -> Option<Vec<DuEvent>> {
    use crate::model::Action;
    let (mut v, mut wait) = (Vec::new(), 0u32);
    for s in &m.steps {
        let press = match s.action {
            Action::Delay => {
                wait = (wait + s.ms).min(0xffff);
                continue;
            }
            Action::Down => true,
            Action::Up => false,
        };
        let (kind, value) = match MAC_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, bit)) => (1, bit),
            None => match crate::device::key_usage(&s.key)? {
                u @ 0xe0..=0xe7 => (9, 1 << (u - 0xe0)),
                u if recordable(u) => (0x0a, u),
                _ => return None,
            },
        };
        v.push(DuEvent { kind, value, press, delay: wait as u16 });
        wait = 0;
    }
    (!v.is_empty() && v.len() <= MACRO_EVENTS).then_some(v)
}

/// The key code of a macro before `number_macros` places it: 0x80 + its place in the app's list.
pub fn macro_key(n: usize, m: &crate::model::Macro) -> Option<[u8; 4]> {
    use crate::model::PlayMode;
    macro_events(m)?;
    let n = u8::try_from(n).ok().filter(|&n| n < 0x80)? | 0x80;
    Some(match m.mode {
        PlayMode::Loop if m.loops > 1 => [0x71, n, m.loops.min(255) as u8, 0],
        PlayMode::Loop => [0x70, n, 0, 0],
        PlayMode::WhileHeld => [0x70, n, 1, 0],
        PlayMode::Toggle => [0x70, n, 2, 0],
    })
}

/// The keys' macros numbered as FUN_004ac3f0 numbers them (first appearance), and the image
/// in that order as the one block. With none of the app's bound, left as the mouse holds them.
fn number_macros(new: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let mut out = new.clone();
    if new.blocks.is_empty() {
        return Ok(out);
    }
    let mut order: Vec<u8> = Vec::new();
    for b in out.profiles[0].buttons.iter_mut().filter(|b| matches!(b[0], 0x70 | 0x71)) {
        if b[1] < 0x80 {
            return Err(std::io::Error::other("a key plays a macro the mouse got from elsewhere; bind it again"));
        }
        let i = order.iter().position(|&n| n == b[1]).unwrap_or_else(|| {
            order.push(b[1]);
            order.len() - 1
        });
        b[1] = i as u8;
    }
    let mut events = Vec::new();
    for n in &order {
        let rec = new.blocks.iter().find(|b| b.0 == *n as u16).map(|b| b.1.clone())
            .ok_or_else(|| std::io::Error::other("a key plays a macro the app has no record of"))?;
        events.push(rec.chunks(4).map(|e| DuEvent { kind: e[2] & 0x7f, value: e[3], press: e[2] & 0x80 != 0, delay: u16::from_le_bytes([e[0], e[1]]) }).collect());
    }
    out.blocks = vec![(0, macro_image(&events))];
    Ok(out)
}

/// One macro's events as `DeviceConfig::blocks` carries them before `number_macros`.
pub fn macro_block(n: usize, m: &crate::model::Macro) -> Option<(u16, Vec<u8>)> {
    let ev = macro_events(m)?;
    let mut v = Vec::new();
    for e in ev {
        v.extend_from_slice(&e.delay.to_le_bytes());
        v.push(e.kind | if e.press { 0x80 } else { 0 });
        v.push(e.value);
    }
    Some((0x80 + u16::try_from(n).ok().filter(|&n| n < 0x80)?, v))
}

// ------------------------------------------------------------------ buttons

pub(crate) const MEDIA: [u16; 7] = [0xcd, 0xb7, 0xb6, 0xb5, 0xe9, 0xea, 0xe2];

pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    Some(match f {
        Func::Click => [0x10, 0x01, 0, 0],
        Func::Menu => [0x10, 0x02, 0, 0],
        Func::Middle => [0x10, 0x04, 0, 0],
        Func::Back => [0x10, 0x08, 0, 0],
        Func::Forward => [0x10, 0x10, 0, 0],
        Func::Dpi(1) => [0x13, 3, 0, 0],
        Func::Dpi(2) => [0x13, 1, 0, 0],
        Func::Dpi(3) => [0x13, 2, 0, 0],
        Func::Key(k) => [0x20, 0, crate::device::key_usage(k)?, 0],
        Func::Combo(spec) => {
            let parts: Vec<&str> = spec.split('+').collect();
            let (key, mods) = parts.split_last()?;
            let mut mask = 0;
            for m in mods {
                mask |= crate::device::combo_mask(m)?;
            }
            [0x20, mask, crate::device::key_usage(key)?, 0]
        }
        Func::Media(i) => {
            let u = *MEDIA.get((*i as usize).checked_sub(1)?)?;
            [0x30, u as u8, (u >> 8) as u8, 0]
        }
        Func::FireKey(fk) if fk.target == 0 => [0x14, fk.delay_ms.clamp(10, 255) as u8, fk.times.clamp(1, 255) as u8, 0],
        Func::Disabled => [0, 0, 0, 0],
        Func::Raw(b) => *b,
        _ => return None,
    })
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    Some(match b {
        [0x10, 0x01, ..] => Func::Click,
        [0x10, 0x02, ..] => Func::Menu,
        [0x10, 0x04, ..] => Func::Middle,
        [0x10, 0x08, ..] => Func::Back,
        [0x10, 0x10, ..] => Func::Forward,
        [0x13, 3, ..] => Func::Dpi(1),
        [0x13, 1, ..] => Func::Dpi(2),
        [0x13, 2, ..] => Func::Dpi(3),
        [0x20, 0, k, _] => Func::Key(crate::device::usage_key(k)),
        [0x20, mask, k, _] if mask & 0xf0 == 0 => {
            let mut spec = String::new();
            for (bit, name) in [(1, "CTRL"), (2, "SHIFT"), (4, "ALT"), (8, "WIN")] {
                if mask & bit != 0 {
                    spec.push_str(name);
                    spec.push('+');
                }
            }
            spec.push_str(&crate::device::usage_key(k));
            Func::Combo(spec)
        }
        [0x30, lo, hi, _] => Func::Media(MEDIA.iter().position(|&m| m == (lo as u16 | (hi as u16) << 8))? as u8 + 1),
        [0x14, ms, n, _] => Func::FireKey(crate::model::FireKey { target: 0, key: String::new(), times: n as u32, delay_ms: ms as u32 }),
        [0, 0, 0, 0] => Func::Disabled,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {

    /// Each mode's byte, and only what the mode takes, goes into the block; reading it back
    /// gives the same window.
    #[test]
    fn lights_are_the_blocks_bytes() {
        let m = crate::models::by_key("m916-lit").unwrap();
        let ml = m.mouse_lights().0.expect("m916-lit lists its modes");
        assert_eq!(ml.modes.iter().map(|x| x.hw).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
        let mut img = vec![0u8; BLOCK + 3];
        img[1..9].copy_from_slice(&[3, 2, 1, 0, 0, 0x11, 0x22, 0x33]);
        let mut p = crate::model::Profile::default();
        lights_to_profile(m, &img, &mut p);
        assert!(p.lights_known);
        assert_eq!(p.light_mode, 3, "Normal");
        assert_eq!((p.lights[3].color, p.lights[3].brightness, p.lights[3].speed), (0x112233, 2, 3));
        let mut back = img.clone();
        lights_from_profile(m, &p, &mut back);
        assert_eq!(back, img, "unchanged window, unchanged block");
        p.light_mode = 1;
        p.lights[1] = crate::model::LightMode { color: 0xff0000, brightness: 4, speed: 4 };
        lights_from_profile(m, &p, &mut back);
        assert_eq!(&back[1..9], &[1, 4, 0, 0, 0, 0x11, 0x22, 0x33], "Spectrum takes no colour");
        p.light_mode = 0;
        p.lights[0] = crate::model::LightMode { color: 0x0000ff, brightness: 0, speed: 0 };
        lights_from_profile(m, &p, &mut back);
        assert_eq!(&back[1..9], &[0, 0, 4, 0, 0, 0, 0, 0xff]);
        img[1] = 9;
        let mut q = crate::model::Profile::default();
        lights_to_profile(m, &img, &mut q);
        assert!(!q.lights_known, "a mode the list lacks is left alone");
    }

    #[test]
    fn every_duilib_light_key_is_a_duilib_mouse() {
        for (k, l) in LIGHTS {
            assert!(crate::models::by_key(k).is_some_and(|m| m.is_du()), "{k}");
            assert!(!l.modes.is_empty(), "{k}");
        }
    }

    /// The image is laid out the way FUN_004acd60 lays it out, and the keys are numbered by
    /// first appearance as FUN_004ac3f0 numbers them.
    #[test]
    fn macros_are_laid_out_as_the_driver_lays_them() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("A");
        m.steps = vec![st(Action::Delay, "", 7), st(Action::Down, "RGui", 0), st(Action::Delay, "", 300),
                       st(Action::Down, "Mouse Back", 0), st(Action::Up, "Mouse Back", 0), st(Action::Up, "RGui", 0),
                       st(Action::Delay, "", 50)];
        let ev = macro_events(&m).unwrap();
        assert_eq!(ev[0], DuEvent { kind: 9, value: 0x80, press: true, delay: 7 });
        assert_eq!(ev[1], DuEvent { kind: 1, value: 8, press: true, delay: 300 });
        assert_eq!(ev.len(), 4, "a trailing delay has no event to go with");
        let img = macro_image(&[ev.clone(), ev[..1].to_vec()]);
        assert_eq!(&img[..6], &[0xaa, 0x55, img.len() as u8, 0, 2, 0]);
        assert_eq!(&img[0x10..0x14], &[0x14, 0, 0x28, 0]);
        assert_eq!(&img[0x14..0x1c], &[4, 0, 0, 0, 7, 0, 0x89, 0x80]);
        assert_eq!(img.len(), 0x10 + 6 * 2 + 4 * 5);
        assert_eq!(macro_key(2, &m), Some([0x70, 0x82, 0, 0]));
        m.loops = 9;
        assert_eq!(macro_key(2, &m), Some([0x71, 0x82, 9, 0]));
        m.mode = PlayMode::Toggle;
        assert_eq!(macro_key(2, &m), Some([0x70, 0x82, 2, 0]));
        let (_, rec) = macro_block(2, &m).unwrap();
        let prof = DeviceProfile { stage: 0, stages: [[0; 5]; 5], polling_ms: 1, buttons: vec![[0x10, 1, 0, 0], [0x70, 0x85, 1, 0], [0x70, 0x82, 2, 0], [0x71, 0x85, 3, 0]], led: [0; 7], image: Vec::new() };
        let new = DeviceConfig { active: 0, profiles: vec![prof], macros: Vec::new(), blocks: vec![(0x82, rec.clone()), (0x85, rec[..4].to_vec())] };
        let out = number_macros(&new).unwrap();
        assert_eq!(out.profiles[0].buttons, vec![[0x10, 1, 0, 0], [0x70, 0, 1, 0], [0x70, 1, 2, 0], [0x71, 0, 3, 0]]);
        assert_eq!(out.blocks, vec![(0, macro_image(&[ev[..1].to_vec(), ev]))]);
        m.steps.push(st(Action::Down, "F13", 0));
        assert_eq!(macro_key(2, &m), None, "a key the driver's recorder cannot give is not bound");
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
    use super::*;

    fn model() -> &'static crate::models::Model {
        crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Duilib).unwrap()
    }

    #[test]
    fn dpi_follows_the_driver() {
        let i = |sensor| Info { sensor, step: 50, max: 26000, min: 50, macro_room: 0 };
        assert_eq!(cpi(&i(0x3395), 0x207), 26000);
        assert_eq!((cpi(&i(0x8925), 7), cpi(&i(0x8925), 0x95)), (400, 10000));
        assert_eq!((cpi(&i(0x0070), 390), cpi(&i(0x0070), 44990)), (400, 45000));
        assert_eq!((cpi(&i(0x3104), 0), cpi(&i(0x3104), 0x36)), (200, 3000));
        let t = table(&i(0x8925));
        assert_eq!((t[0], t[t.len() - 1]), ((50, 0), (10000, 0x95)));
    }

    #[test]
    fn init_flag_follows_the_build() {
        // the M916-LIT build accepts and writes 0x01, every other one 0x16
        assert_eq!(init_flag(crate::models::by_key("m916-lit").unwrap()), 0x01);
        assert_eq!(init_flag(crate::models::by_key("m916-plus").unwrap()), 0x16);
        assert_eq!(init_flag(model()), 0x16);
    }

    #[test]
    fn block_round_trips() {
        let m = model();
        let mut img = vec![0u8; BLOCK + 3 * 11];
        img[0xb] = 2;
        img[0xc] = 1;
        for i in 0..7 {
            img[STAGE + 9 * i] = (i < 4) as u8;
            img[STAGE + 9 * i + 2] = 7 + 8 * i as u8;
            img[STAGE + 9 * i + 3] = 7 + 8 * i as u8;
        }
        img[BLOCK..BLOCK + 6].copy_from_slice(&[0x10, 1, 0, 0x10, 2, 0]);
        let p = decode(m, &img, true);
        assert_eq!((p.stage, p.polling_ms), (1, 2));
        assert_eq!(p.stages[2], [1, 23, 0, 23, 0]);
        assert_eq!(p.stages[4][0], 0);
        assert_eq!(decode_func(p.buttons[0]), Some(Func::Click));
        assert_eq!(encode(m, &p, true), img);
        let mut q = p.clone();
        q.stages[0][1] = 9;
        q.polling_ms = 1;
        let g = encode(m, &q, true);
        assert_eq!((g[STAGE + 2], g[STAGE + 3], g[0xb]), (9, 9, 3));
        assert_eq!(encode_func(&Func::Dpi(2)), Some([0x13, 1, 0, 0]));
        assert_eq!(decode_func([0x30, 0xe9, 0, 0]), Some(Func::Media(5)));
    }
}
