//! Sinowealth mice configured by Redragon's OemDrv.exe ("BY" OEM driver), from
//! the decompiled driver (build 7875e77b, tools/re/fleet/NOTES.md):
//!   command   feature report 5, 6 bytes `05 cmd 00 00 00 00`        (FUN_00413290)
//!   read      command 0x11 / 0x21 / 0x31 (mode 1-3), then GET feature report 4,
//!             520 bytes; the block starts at byte 8                    (FUN_00413720)
//!   write     SET feature report 4, 520 bytes `04 cmd 00 len 00 00 00 00 data`:
//!             0x11.. + len 0x7b = general block (0x8c bytes)          (FUN_00413800)
//!             0x12.. + len 0x50 = key matrix, 20 x 4-byte codes       (FUN_004138b0)
//! General block (FUN_00415260): [2] polling code 1-4 (low nibble), bit 7 = X/Y
//! separate; [3] enabled stages | 1-based position of the active one among
//! them << 4; [4] disabled-stage mask; [5..] one hardware DPI value per stage
//! (two, X then Y, when bit 7 of [2] is set); [0x15..] stage colours. OemDrv
//! always reads the general block first and rewrites it changed, so does this.
//! It never reads the key matrix back: here a reply that does not echo the
//! command is ignored and the matrix starts from the Cfg.ini defaults.
//! Lighting (CDev8948, `Proto::Sino`; FUN_004159a0 writes it, `sino_lights.in` lists the
//! modes): [0x2d] the mode, then one slot per mode, brightness in the high nibble and speed in
//! the low one: 1 0x2e (0x2f direction), 2 0x30 (high only; colour 0x31-0x33 in RGBIndex
//! order), 3 0x34 (0x35 colour count, colours from 0x36), 4 0x4b, 5 0x4c, 6 0x4d (high only;
//! colours from 0x4e), 7 0x6c (colours 0x6d), 8 0x73, 9 0x74, 10 0x75 (low only); [0x7a] =
//! LedOffVal when off, else 0. The driver writes the current mode's slot only (ApplyAllLed 0).
//! The BY24G drivers (FUN_0040b9a0 of 987426b5, FUN_0040b980 of 030c3779) keep the same slots
//! 0x10 further on (mode at 0x3d), the mode being the effect's place in the list + 1 (0 = off),
//! and write [0x90] = 0xa5; nothing at 0x7a.
//!
//! The "CDrvBY24G" builds (987426b5 / c1111b9b, Proto::SinoBy24g; FUN_00409f30,
//! FUN_0040a1c0, FUN_0040a480, FUN_0040a630, FUN_0040b700): command = feature report 5 of
//! 8 bytes; read = command 0x11 (wired) / 0x21 (2.4 GHz dongle) then GET feature report 8
//! (520 bytes, block at byte 8); write = feature report 8 `08 cmd 00 len 0000 0000 data`,
//! general block len 0x92, matrix 0x50 + 0xa5 after it. General block: [0] 100,
//! [2] rate | 0x80 X/Y separate, [3] enabled stages | 1-based active << 4, then the
//! enabled stages only, compacted: 16-bit DPI values from [5] (Y from [0x15]), colours
//! 3 bytes each from [0x25]. The mouse holds one profile per connection.
//!
//! The "CDrv8832" build ac3d8a3f (M712, Cfg [OPT] MsFw=10; Apply_M_CJ_8832_1 FUN_0040f310,
//! FindDev FUN_0040bc90, SetMode FUN_0040c4f0; Proto::Sino8832): no command report, three
//! feature reports of the usage page 0xff00 interface: 4 = general block (0x50 bytes after the
//! id; [1] low nibble = enabled stage count, [2] low nibble = X/Y separate, [4..12] one DPI
//! code per stage (8), | 0x80 = disabled), 8 = mode ([1] current mode + 1, [2..5] report rate
//! codes 1-4 = 125-1000 Hz per mode, [5] current DPI stage + 1), 6 = the macro buffers (0x400
//! bytes) then the key matrix (3 modes x 10 4-byte codes as above). The driver reads 4 and 8
//! back, never 6.
//!
//! Macros (CDev8948 above, `Proto::Sino`; FUN_00415610, SetMacro FUN_00413960, records
//! FUN_00414810): each macro bound somewhere goes to a buffer of its own, numbered from 1 in
//! the order the keys of mode 1, 2, 3 come up, written before the matrices as feature report 4
//! `04 30 02 00 00 00 00 00 id` + 0x1fe bytes. The key holds `70 id mode loops`. A record is
//! a big-endian count, then 3 bytes an action (`macro_record`). The mouse is never asked for
//! its buffers back.

use crate::device::{Device, DeviceConfig, DeviceProfile, MACRO_SLOT, MACRO_SLOTS};
use crate::model::{FireKey, Func};
use crate::models::Model;

pub const GENERAL: usize = 0x8c;
/// Bytes of a macro buffer that SetMacro sends, and buffers the app hands out.
pub const MACRO_BUF: usize = 0x1fe;
pub const MACROS: usize = 10;
const GENERAL24: usize = 0x92;
const MATRIX: usize = 0x50;
const STAGES: usize = 5;

/// polling code (RATE1-4 = 125/250/500/1000 Hz) <-> report interval in ms
fn rate_to_ms(code: u8) -> u8 {
    match code & 0xf {
        1 => 8,
        2 => 4,
        3 => 2,
        _ => 1,
    }
}

fn ms_to_rate(ms: u8) -> u8 {
    match ms {
        8 => 1,
        4 => 2,
        2 => 3,
        _ => 4,
    }
}

fn by24g(model: &Model) -> bool {
    model.proto == crate::models::Proto::SinoBy24g
}

fn s8832(model: &Model) -> bool {
    model.proto == crate::models::Proto::Sino8832
}

fn s8801(model: &Model) -> bool {
    model.proto == crate::models::Proto::Sino8801
}

fn general_len(model: &Model) -> usize {
    if by24g(model) { GENERAL24 } else { GENERAL }
}

fn cmd(d: &Device, c: u8) -> std::io::Result<()> {
    if by24g(d.found.model) {
        return d.set_feature(&[5, c, 0, 0, 0, 0, 0, 0], 8);
    }
    d.set_feature(&[5, c, 0, 0, 0, 0], 6)
}

fn read_block(d: &Device, c: u8, n: usize) -> std::io::Result<Option<Vec<u8>>> {
    cmd(d, c)?;
    std::thread::sleep(std::time::Duration::from_millis(40));
    if by24g(d.found.model) {
        // no echo of the command: a general block starts with 100 (the driver checks it)
        let r = d.get_feature(8, 520)?;
        return Ok((r[8] == 100).then(|| r[8..8 + n].to_vec()));
    }
    let r = d.get_feature(4, 520)?;
    Ok(if r[1] == c { Some(r[8..8 + n].to_vec()) } else { None })
}

fn write_block(d: &Device, c: u8, len: u8, data: &[u8]) -> std::io::Result<()> {
    let id = if by24g(d.found.model) { 8 } else { 4 };
    let mut pkt = vec![id, c, 0, len, 0, 0, 0, 0];
    pkt.extend_from_slice(data);
    if id == 8 && c & 0xf == 2 {
        pkt.push(0xa5); // FUN_0040a630: after the matrix
    }
    d.set_feature(&pkt, 520)?;
    std::thread::sleep(std::time::Duration::from_millis(40));
    Ok(())
}

fn defaults(model: &Model) -> Vec<u8> {
    let mut m = vec![0u8; MATRIX];
    for i in 0..20 {
        m[4 * i..4 * i + 4].copy_from_slice(&0x150u32.to_le_bytes());
    }
    for (b, &c) in model.buttons.iter().zip(model.defaults) {
        let o = b.off as usize * 4;
        if o + 4 <= MATRIX {
            m[o..o + 4].copy_from_slice(&c.to_le_bytes());
        }
    }
    m
}

fn buttons_of(model: &Model, matrix: &[u8]) -> Vec<[u8; 4]> {
    model.buttons.iter().map(|b| {
        let o = b.off as usize * 4;
        let mut c = [0u8; 4];
        if o + 4 <= matrix.len() {
            c.copy_from_slice(&matrix[o..o + 4]);
        }
        c
    }).collect()
}

/// BY24G general block (only the enabled stages, 16-bit values) -> device profile.
fn decode24(model: &Model, g: &[u8], matrix: &[u8]) -> DeviceProfile {
    let xy = g[2] & 0x80 != 0;
    let n = ((g[3] & 0xf) as usize).clamp(1, STAGES);
    let first = model.dpi_encode(model.dpi_min());
    let mut stages = [[0, first as u8, (first >> 8) as u8, first as u8, (first >> 8) as u8]; STAGES];
    for (i, s) in stages.iter_mut().enumerate().take(n) {
        let (x, y) = (5 + 2 * i, if xy { 0x15 + 2 * i } else { 5 + 2 * i });
        *s = [1, g[x], g[x + 1], g[y], g[y + 1]];
    }
    let stage = ((g[3] >> 4) as usize).clamp(1, n) - 1;
    let mut image = g.to_vec();
    image.extend_from_slice(matrix);
    DeviceProfile { stage: stage as u8, stages, polling_ms: rate_to_ms(g[2]), buttons: buttons_of(model, matrix), led: [0; 7], image }
}

/// FUN_0040b700: the enabled stages compacted from [5], count and active position in [3].
fn encode24(p: &DeviceProfile, mut g: Vec<u8>) -> Vec<u8> {
    let xy = g[2] & 0x80 != 0;
    g[0] = 100;
    g[2] = (g[2] & 0xf0) | ms_to_rate(p.polling_ms);
    g[5..0x25].fill(0);
    let (mut k, mut pos) = (0, 0);
    for (i, s) in p.stages.iter().enumerate() {
        if s[0] == 0 {
            continue;
        }
        g[5 + 2 * k..7 + 2 * k].copy_from_slice(&s[1..3]);
        if xy {
            g[0x15 + 2 * k..0x17 + 2 * k].copy_from_slice(&s[3..5]);
        }
        k += 1;
        if i == p.stage as usize {
            pos = k;
        }
    }
    g[3] = k as u8 | (pos.max(1) as u8) << 4;
    g
}

/// General block + matrix of one mode -> the app's device profile.
fn decode(model: &Model, general: &[u8], matrix: &[u8]) -> DeviceProfile {
    if by24g(model) {
        return decode24(model, general, matrix);
    }
    let xy = general[2] & 0x80 != 0;
    let enabled = |i: usize| general[4] & (1 << i) == 0;
    let mut stages = [[0u8; 5]; 5];
    for (i, s) in stages.iter_mut().enumerate() {
        let (x, y) = if xy { (general[5 + 2 * i], general[6 + 2 * i]) } else { (general[5 + i], general[5 + i]) };
        *s = [enabled(i) as u8, x, 0, y, 0];
    }
    // the active stage is stored as its position among the enabled ones
    let pos = (general[3] >> 4) as usize;
    let mut stage = 0;
    let mut k = 0;
    for i in 0..8 {
        if enabled(i) {
            k += 1;
            if k == pos {
                stage = i;
                break;
            }
        }
    }
    let buttons = buttons_of(model, matrix);
    let mut image = general.to_vec();
    image.extend_from_slice(matrix);
    DeviceProfile { stage: stage.min(STAGES - 1) as u8, stages, polling_ms: rate_to_ms(general[2]), buttons, led: [0; 7], image }
}

/// The device profile put back into its general block and matrix.
pub fn encode(model: &Model, p: &DeviceProfile) -> (Vec<u8>, Vec<u8>) {
    let gl = general_len(model);
    let mut g = p.image.get(..gl).map(<[u8]>::to_vec).unwrap_or_else(|| vec![0; gl]);
    let mut m = p.image.get(gl..gl + MATRIX).map(<[u8]>::to_vec).unwrap_or_else(|| defaults(model));
    for (b, c) in model.buttons.iter().zip(&p.buttons) {
        let o = b.off as usize * 4;
        if o + 4 <= MATRIX {
            m[o..o + 4].copy_from_slice(c);
        }
    }
    if by24g(model) {
        return (encode24(p, g), m);
    }
    let xy = g[2] & 0x80 != 0;
    g[0] = 100; // FUN_00415260 always sets it
    g[2] = (g[2] & 0xf0) | ms_to_rate(p.polling_ms);
    let mut mask = g[4] & !0x1f;
    for i in 0..STAGES {
        let s = &p.stages[i];
        if s[0] == 0 {
            mask |= 1 << i;
        }
        if xy {
            g[5 + 2 * i] = s[1];
            g[6 + 2 * i] = s[3];
        } else {
            g[5 + i] = s[1];
        }
    }
    g[4] = mask;
    let on = (0..8).filter(|&i| mask & (1 << i) == 0).count() as u8;
    let pos = (0..=p.stage as usize).filter(|&i| mask & (1 << i) == 0).count() as u8;
    g[3] = (on & 0xf) | (pos.max(1) << 4);
    (g, m)
}

// ------------------------------------------------------------------ lighting

/// A mouse's light list and how its block takes it: the colour's byte order (Cfg [MS]
/// RGBIndex), what goes to 0x7a when off (LedOffVal; None: the BY24G drivers write nothing) and
/// where the light fields start (0x10 further on the BY24G block).
pub struct SinoLight {
    pub light: crate::models::MouseLight,
    pub rgb: [usize; 3],
    pub off: Option<u8>,
    pub at: usize,
}

include!("sino_lights.in");

pub fn light(key: &str) -> Option<&'static SinoLight> {
    LIGHTS.iter().find(|(k, _)| *k == key).map(|(_, l)| l)
}

/// Each mode's slot: the byte and whether it holds the speed (low nibble) and brightness (high).
fn light_slot(mode: u8) -> Option<(usize, bool, bool)> {
    Some(match mode {
        1 => (0x2e, true, true),
        2 => (0x30, false, true),
        3 => (0x34, true, true),
        4 => (0x4b, true, true),
        5 => (0x4c, true, true),
        6 => (0x4d, false, true),
        7 => (0x6c, true, true),
        8 => (0x73, true, true),
        9 => (0x74, true, true),
        10 => (0x75, true, false),
        _ => return None,
    })
}

/// The window's lighting from the general block (an unlisted mode leaves it unedited).
pub fn lights_to_profile(model: &Model, img: &[u8], p: &mut crate::model::Profile) {
    let (Some(sl), Some(g)) = (light(model.key), img.get(..general_len(model))) else { return };
    let (ml, o) = (&sl.light, sl.at);
    let Some(i) = ml.modes.iter().position(|m| m.hw == g[o + 0x2d]) else { return };
    p.lights_known = true;
    p.light_mode = i;
    let place = crate::compx::place;
    for (k, m) in ml.modes.iter().enumerate() {
        let mut l = p.lights.get(k).cloned().unwrap_or(crate::model::LightMode { color: 0xff0000, brightness: 0, speed: 0 });
        if let Some((at, _, _)) = light_slot(m.hw) {
            l.speed = place(ml.speed, g[o + at] & 0xf);
            l.brightness = place(ml.light, g[o + at] >> 4);
        }
        if m.hw == 2 {
            let c = &g[o + 0x31..o + 0x34];
            l.color = (c[sl.rgb[0]] as u32) << 16 | (c[sl.rgb[1]] as u32) << 8 | c[sl.rgb[2]] as u32;
        }
        if p.lights.len() <= k {
            p.lights.resize(k + 1, l.clone());
        }
        p.lights[k] = l;
    }
}

/// The window's lighting put into the general block: the mode, and in its slot only what the
/// mode's page shows.
pub fn lights_from_profile(model: &Model, p: &crate::model::Profile, img: &mut [u8]) {
    if !p.lights_known || img.len() < general_len(model) {
        return;
    }
    let Some(sl) = light(model.key) else { return };
    let (ml, o) = (&sl.light, sl.at);
    let (Some(m), Some(l)) = (ml.modes.get(p.light_mode), p.lights.get(p.light_mode)) else { return };
    img[o + 0x2d] = m.hw;
    if let Some(off) = sl.off {
        img[0x7a] = if m.hw == 0 { off } else { 0 };
    }
    if let Some((at, lo, hi)) = light_slot(m.hw) {
        let at = o + at;
        if let (true, true, Some(&v)) = (lo, m.speed, ml.speed.get(l.speed as usize)) {
            img[at] = (img[at] & 0xf0) | v;
        }
        if let (true, true, Some(&v)) = (hi, m.light, ml.light.get(l.brightness as usize)) {
            img[at] = (img[at] & 0x0f) | v << 4;
        }
    }
    if m.hw == 2 && m.color {
        let rgb = [(l.color >> 16) as u8, (l.color >> 8) as u8, l.color as u8];
        for (k, &v) in rgb.iter().enumerate() {
            img[o + 0x31 + sl.rgb[k]] = v;
        }
    }
}

fn mode_cmd(mode: usize, block: u8) -> u8 {
    ((mode as u8 + 1) << 4) | block
}

/// BY24G: the mode is the connection (Apply_24G: nProIndex 1 = PID, 2 = PID2).
fn mode_of(d: &Device, mode: usize) -> usize {
    if !by24g(d.found.model) {
        return mode;
    }
    let pid = std::fs::read_to_string(d.found.usb.join("idProduct")).ok().and_then(|s| u16::from_str_radix(s.trim(), 16).ok());
    (pid != Some(d.found.model.pid)) as usize
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    if s8832(model) {
        return s8832_read(d);
    }
    if s8801(model) {
        return s8801_read(d);
    }
    let mut profiles = Vec::new();
    for p in 0..5 {
        // the UI has five profiles; the ones past the mouse's modes stay local
        let mode = mode_of(d, p.min(model.modes.max(1) as usize - 1));
        let general = read_block(d, mode_cmd(mode, 1), general_len(model))?
            .ok_or_else(|| std::io::Error::other(format!("no reply reading mode {}", mode + 1)))?;
        // (BY24G drivers never read the matrix back)
        let matrix = if by24g(model) { None } else { read_block(d, mode_cmd(mode, 2), MATRIX)? }.unwrap_or_else(|| defaults(model));
        profiles.push(decode(model, &general, &matrix));
    }
    Ok(DeviceConfig { active: 0, profiles, macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() })
}

pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    if s8832(model) {
        return s8832_write(d, new);
    }
    if s8801(model) {
        return s8801_write(d, new);
    }
    let new = &number_macros(model, new)?;
    // the macros first, as the driver sends them (20 ms before each); CDrvBY24G sends the same
    // bytes as its data report 8 (SetMacro FUN_0040a710, SendData FUN_0040a100)
    for (id, rec) in &new.blocks {
        std::thread::sleep(std::time::Duration::from_millis(20));
        let mut pkt = vec![if by24g(model) { 8 } else { 4 }, 0x30, 2, 0, 0, 0, 0, 0, *id as u8];
        pkt.extend_from_slice(rec);
        pkt.resize(9 + MACRO_BUF, 0);
        d.set_feature(&pkt, 520)?;
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    for mode in 0..(model.modes.max(1) as usize).min(new.profiles.len()) {
        let (n, c) = (&new.profiles[mode], &current.profiles[mode]);
        let (g, m) = encode(model, n);
        let (cg, cm) = encode(model, c);
        let dm = mode_of(d, mode);
        if g != cg {
            write_block(d, mode_cmd(dm, 1), if by24g(model) { GENERAL24 as u8 } else { 0x7b }, &g)?;
        }
        if m != cm {
            write_block(d, mode_cmd(dm, 2), 0x50, &m)?;
        }
    }
    let back = read_config(d)?;
    for mode in 0..(model.modes.max(1) as usize).min(new.profiles.len()) {
        let (a, b) = (&back.profiles[mode], &new.profiles[mode]);
        if (a.stage, a.stages, a.polling_ms) != (b.stage, b.stages, b.polling_ms) {
            return Err(std::io::Error::other("read-back differs from what was written"));
        }
    }
    Ok(back)
}

// ------------------------------------------------------------------ macros

/// HID usages the driver's VK table (DAT_005e8618) names: the keys a macro can press.
const MACRO_KEYS: [u8; 108] = [0x64, 0x29, 0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2b, 0x39, 0x28, 0x2a, 0x2c, 0x2f, 0x30, 0x31, 0x33, 0x34, 0x36, 0x37, 0x38, 0x35, 0x2e, 0x2d, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x4b, 0x4c, 0x4d, 0x4e, 0x52, 0x51, 0x50, 0x4f, 0x59, 0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x5f, 0x60, 0x61, 0x62, 0x57, 0x56, 0x55, 0x54, 0x53, 0x58, 0x63, 0xe0, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0x65, 0x85, 0x87, 0x89];

/// One action of a record: kind 1 mouse button (bit), 5 key (usage), 6 modifier (1 Ctrl, 2 Shift,
/// 4 Alt, 8 Win), 2-4 movement; `press` only for 1, 5 and 6; the delay after it, ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SinoAct {
    pub kind: u8,
    pub value: u8,
    pub press: bool,
    pub delay: u32,
}

/// The bytes FUN_00414810 makes of a macro: count (big-endian), then per action
/// `kind << 4 | delay bits 8-11 | 0x80 when pressed`, the delay's low byte (0 sent as 1), value.
pub fn macro_record(acts: &[SinoAct]) -> Vec<u8> {
    let n = acts.len().min((MACRO_BUF - 4) / 3);
    let mut v = vec![(n >> 8) as u8, n as u8];
    for a in &acts[..n] {
        let b0 = a.kind << 4 | (a.delay >> 8) as u8 & 0xf;
        v.push(if a.press && matches!(a.kind, 1 | 5 | 6) { b0 | 0x80 } else { b0 });
        v.push(if a.delay as u8 == 0 { 1 } else { a.delay as u8 });
        v.push(a.value);
    }
    v
}

const MAC_BUTTONS: [(&str, u8); 5] =
    [("Mouse Left", 1), ("Mouse Right", 2), ("Mouse Middle", 4), ("Mouse Back", 8), ("Mouse Forward", 0x10)];

/// The window's macro as record actions, or nothing when the mouse cannot hold it: a delay
/// belongs to the action before it and has 12 bits; right-hand modifiers are the left ones.
/// The CDrvBY24G driver's table (by24g_driver_macros.in) lacks five of CDev8948's keys.
pub fn macro_acts(model: &Model, m: &crate::model::Macro) -> Option<Vec<SinoAct>> {
    use crate::model::Action;
    let mut v: Vec<SinoAct> = Vec::new();
    for s in &m.steps {
        let press = match s.action {
            Action::Delay => {
                let a = v.last_mut()?;
                a.delay = (a.delay + s.ms).min(0xfff);
                continue;
            }
            Action::Down => true,
            Action::Up => false,
        };
        let (kind, value) = match MAC_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, bit)) => (1, bit),
            None => match crate::device::key_usage(&s.key)? {
                u @ 0xe0..=0xe7 => (6, [1, 2, 4, 8][(u & 3) as usize]),
                u if MACRO_KEYS.contains(&u) && !(by24g(model) && matches!(u, 0x58 | 0x64 | 0x85 | 0x87 | 0x89)) => (5, u),
                _ => return None,
            },
        };
        v.push(SinoAct { kind, value, press, delay: 0 });
    }
    (!v.is_empty() && v.len() <= (MACRO_BUF - 4) / 3).then_some(v)
}

/// The key code of a macro before `number_macros` gives it its buffer: `70 n mode loops`, n
/// 0x80 + the macro's place in the app's list, apart from the buffers (1-14) a mouse holds.
/// Modes as the G5 driver's (FUN_004140d0).
pub fn macro_key(model: &Model, n: usize, m: &crate::model::Macro) -> Option<[u8; 4]> {
    use crate::model::PlayMode;
    macro_acts(model, m)?;
    let (mode, loops) = match m.mode {
        PlayMode::Loop => (1, m.loops.clamp(1, 255) as u8),
        PlayMode::WhileHeld => (2, 1),
        PlayMode::Toggle => (4, 1),
    };
    Some([0x70, u8::try_from(n).ok().filter(|&n| n < 0x80)? | 0x80, mode, loops])
}

/// Buffers numbered the driver's way: from 1, in the order the keys of each mode come up
/// (FUN_00415610), the key codes and the records following them; refused past `MACROS`.
/// With no macro of the app bound, the keys keep what the mouse holds, buffers and all.
fn number_macros(model: &Model, new: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let mut out = new.clone();
    if new.blocks.is_empty() {
        return Ok(out);
    }
    let mut order: Vec<u8> = Vec::new();
    for p in out.profiles.iter_mut().take(model.modes.max(1) as usize) {
        for b in p.buttons.iter_mut().filter(|b| b[0] == 0x70) {
            if b[1] < 0x80 {
                return Err(std::io::Error::other("a key plays a macro the mouse got from elsewhere; bind it again"));
            }
            let id = match order.iter().position(|&n| n == b[1]) {
                Some(i) => i,
                None => {
                    order.push(b[1]);
                    order.len() - 1
                }
            };
            b[1] = id as u8 + 1;
        }
    }
    if order.len() > MACROS {
        return Err(std::io::Error::other(format!("the mouse holds {MACROS} macros, {} are bound", order.len())));
    }
    out.blocks = Vec::new();
    for (i, n) in order.iter().enumerate() {
        let rec = new.blocks.iter().find(|b| b.0 == *n as u16).map(|b| b.1.clone())
            .ok_or_else(|| std::io::Error::other("a key plays a macro the app has no record of"))?;
        out.blocks.push((i as u16 + 1, rec));
    }
    Ok(out)
}

// ------------------------------------------------------------------ CDrv8832 (M712)

const G8832: usize = 0x51;
const M8832: usize = 0x479;
const KEYS8832: usize = 10;
/// Report 6: the macro buffers before the matrix (Apply_M_CJ_8832_1 copies the matrix to 0x400
/// of the buffer whose start FillMatrix fills with the records).
const AREA8832: usize = 0x400;
/// Bytes of a record (MacroBufferSize, fixed in this build) and records the driver hands out
/// (MacroBufferNum: 8 without Cfg [OPT] KbFw).
const REC8832: usize = 0x80;
const MACROS8832: usize = 8;

/// Size of feature report `id` in the interface's report descriptor (with the id byte).
fn feature_len(d: &Device, id: u8) -> Option<usize> {
    feature_size(&std::fs::read(d.found.hidraw_sys().join("device/report_descriptor")).ok()?, id)
}

/// Size of feature report `id` in report descriptor `rd` (with the id byte).
pub fn feature_size(rd: &[u8], id: u8) -> Option<usize> {
    crate::hid::Desc::of(rd).len_of(id, crate::hid::Kind::Feat)
}

// ------------------------------------------------------------------ CDrv8832 lighting
//
// Apply (FUN_0040f310) always rewrites general [0x14..0x2b] from the profile's current effect
// (0x7614 index, 0x38 bytes an effect from 0x7618: speed, brightness, direction 3 up / 4 down,
// a check box, 7 colours, their mask; FUN_0042eae0 from the window):
//   [0x14] (effect + 1) << 4 | level, effect 11 ("None") = 0; level = the speed (slider 1..3),
//          for Steady the brightness (05 15 .. 75 -> 1..8, 85 / 100 % -> 9)
//   [0x15] Breathing: the number of colours; Colorful Streaming / Streaming: 0x80 for "up";
//          Response: 0x80 with its check box, else the number of colours; others 0
//   [0x16..0x2b] the enabled colours, R G B each, packed
// Which settings each effect shows: [MS] LedOpt1..12 (speed, brightness, direction, check box,
// colour count; built-in defaults at DAT_0060de90, LedOpt6 = 5 colours in the M712's Cfg).
// Default colours DAT_0060dea4: ff0000 0000ff 00ff00 8000ff fac603 fa036a fa00fa.

const LED8832: usize = 0x14;
const PALETTE8832: [u32; 7] = [0xff0000, 0x0000ff, 0x00ff00, 0x8000ff, 0xfac603, 0xfa036a, 0xfa00fa];

pub static LIGHT8832: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        crate::compx::led_mode(1, "Colorful Streaming", false, true, false),
        crate::compx::led_mode(2, "Steady", true, false, true),
        crate::compx::led_mode(3, "Breathing", true, true, false),
        crate::compx::led_mode(4, "Tail", false, true, false),
        crate::compx::led_mode(5, "Neon", false, true, false),
        crate::compx::led_mode(6, "Colorful Steady", false, false, false),
        crate::compx::led_mode(7, "Flicker", false, false, false),
        crate::compx::led_mode(8, "Response", true, true, false),
        crate::compx::led_mode(9, "Streaming", false, true, false),
        crate::compx::led_mode(10, "Wave", false, true, false),
        crate::compx::led_mode(11, "Trailing", false, true, false),
        crate::compx::led_mode(0, "None", false, false, false),
    ],
    light: &[1, 2, 3, 4, 5, 6, 7, 8, 9],
    speed: &[1, 2, 3],
};

/// Colours an effect without a colour choice here sends: the driver's defaults, as many as its
/// LedOpt shows (Colorful Steady 5 in the M712's Cfg, Flicker 2).
fn palette8832(hw: u8) -> usize {
    match hw {
        6 => 5,
        7 => 2,
        _ => 0,
    }
}

pub fn lights8832_to_profile(img: &[u8], p: &mut crate::model::Profile) {
    let Some(b) = img.get(LED8832..LED8832 + 5) else { return };
    let (hw, level) = (b[0] >> 4, b[0] & 0xf);
    let Some(i) = LIGHT8832.modes.iter().position(|m| m.hw == hw) else { return };
    p.lights_known = true;
    p.light_mode = i;
    let m = &LIGHT8832.modes[i];
    let mut l = p.lights.get(i).cloned().unwrap_or(crate::model::LightMode { color: 0xff0000, brightness: 0, speed: 0 });
    if m.color {
        l.color = (b[2] as u32) << 16 | (b[3] as u32) << 8 | b[4] as u32;
    }
    if m.light {
        l.brightness = crate::compx::place(LIGHT8832.light, level).min(LIGHT8832.light.len() as u8 - 1);
    }
    if m.speed {
        l.speed = crate::compx::place(LIGHT8832.speed, level).min(LIGHT8832.speed.len() as u8 - 1);
    }
    if p.lights.len() <= i {
        p.lights.resize(i + 1, l.clone());
    }
    p.lights[i] = l;
}

pub fn lights8832_from_profile(p: &crate::model::Profile, img: &mut [u8]) {
    if !p.lights_known || img.len() < LED8832 + 0x17 {
        return;
    }
    let Some(m) = LIGHT8832.modes.get(p.light_mode) else { return };
    let l = p.lights.get(p.light_mode).cloned().unwrap_or(crate::model::LightMode { color: 0xff0000, brightness: 0, speed: 0 });
    let pick = |t: &[u8], i: u8| t.get(i as usize).or(t.last()).copied().unwrap_or(1);
    let level = if m.light { pick(LIGHT8832.light, l.brightness) } else if m.speed { pick(LIGHT8832.speed, l.speed) } else { 2 };
    let colours: Vec<u32> = if m.color { vec![l.color] } else { PALETTE8832[..palette8832(m.hw)].to_vec() };
    let b = &mut img[LED8832..LED8832 + 0x17];
    b.fill(0);
    b[0] = m.hw << 4 | if m.hw == 0 { 0 } else { level };
    b[1] = match m.hw {
        3 | 8 => colours.len() as u8,
        _ => 0,
    };
    for (k, c) in colours.iter().enumerate() {
        b[2 + 3 * k..5 + 3 * k].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]);
    }
}

fn s8832_decode(model: &Model, g: &[u8], mode: &[u8], m: usize, matrix: &[u8]) -> DeviceProfile {
    let xy = g[2] & 0xf != 0;
    let mut stages = [[0u8; 5]; 5];
    for (i, s) in stages.iter_mut().enumerate() {
        let (x, y) = if xy { (g[4 + 2 * i], g[5 + 2 * i]) } else { (g[4 + i], g[4 + i]) };
        *s = [(x & 0x80 == 0) as u8, x & 0x7f, 0, y & 0x7f, 0];
    }
    let mut image = g.to_vec();
    image.extend_from_slice(mode);
    DeviceProfile {
        stage: (mode.get(5).copied().unwrap_or(1).max(1) - 1).min(STAGES as u8 - 1),
        stages,
        polling_ms: rate_to_ms(mode.get(2 + m).copied().unwrap_or(4)),
        buttons: buttons_of(model, &matrix[m * KEYS8832 * 4..]),
        led: [0; 7],
        image,
    }
}

fn s8832_read(d: &Device) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let g = d.get_feature(4, feature_len(d, 4).unwrap_or(G8832))?;
    let mode = d.get_feature(8, feature_len(d, 8).unwrap_or(9))?;
    // the key matrix is never read back: the Cfg.ini defaults for every mode
    let one = defaults(model);
    let matrix: Vec<u8> = (0..3).flat_map(|_| one[..KEYS8832 * 4].to_vec()).collect();
    let modes = model.modes.max(1) as usize;
    let profiles = (0..5).map(|p| s8832_decode(model, &g, &mode, p.min(modes - 1).min(2), &matrix)).collect();
    let active = (mode[1].max(1) - 1).min(modes as u8 - 1);
    Ok(DeviceConfig { active, profiles, macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() })
}

fn s8832_write(d: &Device, new: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let modes = (model.modes.max(1) as usize).min(3);
    let a = (new.active as usize).min(modes - 1);
    let p = &new.profiles[a];
    // general block: the DPI stages of the active profile (one set on the mouse)
    let gl = feature_len(d, 4).unwrap_or(G8832);
    let mut g = d.get_feature(4, gl)?;
    let xy = g[2] & 0xf != 0;
    let mut on = 0;
    for (i, s) in p.stages.iter().enumerate() {
        let off = if s[0] == 0 { 0x80 } else { on += 1; 0 };
        if xy {
            g[4 + 2 * i] = s[1] & 0x7f | off;
            g[5 + 2 * i] = s[3] & 0x7f | off;
        } else {
            g[4 + i] = s[1] & 0x7f | off;
        }
    }
    for i in STAGES..8 {
        // the driver's three spare stages: disabled
        if xy {
            g[4 + 2 * i] |= 0x80;
            g[5 + 2 * i] |= 0x80;
        } else {
            g[4 + i] |= 0x80;
        }
    }
    g[1] = g[1] & 0xf0 | on.max(1);
    if let (Some(src), Some(dst)) = (p.image.get(LED8832..LED8832 + 0x17), g.get_mut(LED8832..LED8832 + 0x17)) {
        dst.copy_from_slice(src);
    }
    d.set_feature(&g, gl)?;
    std::thread::sleep(std::time::Duration::from_millis(20));
    // mode: current mode, its report rate, the current stage
    let ml = feature_len(d, 8).unwrap_or(9);
    let mut mode = d.get_feature(8, ml)?;
    mode[1] = a as u8 + 1;
    for (m, q) in new.profiles.iter().take(modes).enumerate() {
        mode[2 + m] = ms_to_rate(q.polling_ms);
    }
    if mode.len() > 5 {
        mode[5] = p.stage + 1;
    }
    d.set_feature(&mode, ml)?;
    std::thread::sleep(std::time::Duration::from_millis(20));
    // the macro buffers, then the key matrix: 3 modes x 10 keys
    let mut m = vec![0u8; feature_len(d, 6).unwrap_or(M8832).max(1 + AREA8832)];
    m[0] = 6;
    let (area, keys) = s8832_matrix(model, new)?;
    m[1..1 + AREA8832].copy_from_slice(&area);
    let n = m.len();
    let k = (n - 1 - AREA8832).min(keys.len());
    m[1 + AREA8832..1 + AREA8832 + k].copy_from_slice(&keys[..k]);
    d.set_feature(&m, n)?;
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut back = s8832_read(d)?;
    for (k, q) in new.profiles.iter().enumerate() {
        back.profiles[k].buttons = q.buttons.clone();
    }
    back.active = new.active;
    Ok(back)
}

/// The macro buffers of report 6 and the three modes' keys, as FillMatrix lays them out
/// (FUN_0040d990 of the M712's driver, the Apply FUN_00408e50 of the M701's): walking the keys of
/// mode 1, 2, 3, each macro a key plays gets the next buffer id from 1 and its record at
/// 0x80 * (id - 1); the key holds `90 MODE|ID<<4 00 00` (keyinfo_to_hardware_code, FUN_0040caa0
/// / FUN_00408430: 0x190 N times, 0x290 while held, 0x490 until another key; FillMatrix puts the
/// id in bits 12-15). The window's keys play macro n of its list as `70 80|n MODE 0`
/// (`macro80_key`), its records come as blocks 0x80 + n.
fn macro_buffers(model: &Model, new: &DeviceConfig) -> std::io::Result<(Vec<u8>, Vec<Vec<[u8; 4]>>)> {
    let modes = (model.modes.max(1) as usize).min(3);
    let mut area = vec![0u8; AREA8832];
    let mut keys = Vec::new();
    let mut order: Vec<u8> = Vec::new();
    for k in 0..3 {
        let mut q = new.profiles[k.min(modes - 1)].buttons.clone();
        for c in q.iter_mut().filter(|c| c[0] == 0x70) {
            let id = match order.iter().position(|&n| n == c[1]) {
                Some(i) => i,
                None => {
                    if order.len() == MACROS8832 {
                        return Err(std::io::Error::other(format!("the mouse holds {MACROS8832} macros, more are bound")));
                    }
                    let rec = new.blocks.iter().find(|b| b.0 == c[1] as u16).map(|b| &b.1)
                        .ok_or_else(|| std::io::Error::other("a key plays a macro the app has no record of"))?;
                    let at = REC8832 * order.len();
                    area[at..at + REC8832].copy_from_slice(&rec[..REC8832]);
                    order.push(c[1]);
                    order.len() - 1
                }
            };
            *c = [0x90, c[2] | (id as u8 + 1) << 4, 0, 0];
        }
        keys.push(q);
    }
    Ok((area, keys))
}

/// The M712's macro buffers and key matrix (3 modes x 10 codes, the Cfg.ini defaults under
/// what the window sets).
fn s8832_matrix(model: &Model, new: &DeviceConfig) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    let (area, modes) = macro_buffers(model, new)?;
    let one = defaults(model);
    let mut keys = vec![0u8; 3 * KEYS8832 * 4];
    for (k, q) in modes.iter().enumerate() {
        let o = k * KEYS8832 * 4;
        keys[o..o + KEYS8832 * 4].copy_from_slice(&one[..KEYS8832 * 4]);
        for (b, c) in model.buttons.iter().zip(q) {
            let i = b.off as usize;
            if i < KEYS8832 {
                keys[o + 4 * i..o + 4 * i + 4].copy_from_slice(c);
            }
        }
    }
    Ok((area, keys))
}

/// The macro record of both drivers: the play count big-endian (0 sent as 1), then per event
/// `0x80 when released | delay / unit (at least 1), usage` for a delay up to 0x7f units, else
/// `.. | delay % 100, usage, delay / 100, 03`; it stops before an event that would reach the
/// last 3 bytes (5 for a long one) and ends with `00 00`. The unit: 1 ms for the M712
/// (FUN_0040d090, Cfg [OPT] MacProtocol 2), 10 for the M701 (FUN_00408b40, Cfg [OPT] MinDelay,
/// 10 when absent). Events: (usage, f0..f2 for the mouse buttons, 0 for a key the driver does
/// not know; pressed; delay ms). Also whether every event went in.
pub fn record80(count: u16, events: &[(u8, bool, u32)], unit: u32) -> ([u8; REC8832], bool) {
    let mut r = [0u8; REC8832];
    r[..2].copy_from_slice(&if count == 0 { [0, 1] } else { count.to_be_bytes() });
    let mut at = 2;
    for &(usage, pressed, delay) in events {
        let long = delay > unit * 0x7f;
        if REC8832 - if long { 5 } else { 3 } <= at {
            return (r, false);
        }
        let flag = if pressed { 0 } else { 0x80 };
        if long {
            r[at..at + 4].copy_from_slice(&[flag | (delay % 100) as u8, usage, (delay / 100) as u8, 3]);
            at += 4;
        } else {
            r[at..at + 2].copy_from_slice(&[flag | (delay / unit).max(1) as u8, usage]);
            at += 2;
        }
    }
    (r, true)
}

/// The usages the driver's table gives a key (VK_USAGE of the fixtures: the M701's lacks keypad
/// Enter, 64, 85 and 87); right-hand modifiers are recorded as the left ones.
fn recordable80(model: &Model, u: u8) -> bool {
    if s8801(model) {
        return matches!(u, 0x04..=0x31 | 0x33..=0x57 | 0x59..=0x63 | 0x65 | 0xe0..=0xe3);
    }
    matches!(u, 0x04..=0x31 | 0x33..=0x65 | 0x85 | 0x87 | 0xe0..=0xe3)
}

const BUTTONS80: [(&str, u8); 3] = [("Mouse Left", 0xf0), ("Mouse Right", 0xf1), ("Mouse Middle", 0xf2)];

/// The window's macro as its record and the key's mode, or nothing when the mouse cannot hold
/// it: a delay belongs to the step before it and stays under 25600 ms (one byte of hundreds).
pub fn macro80(model: &Model, m: &crate::model::Macro) -> Option<([u8; REC8832], u8)> {
    use crate::model::{Action, PlayMode};
    let mut ev: Vec<(u8, bool, u32)> = Vec::new();
    for s in &m.steps {
        let pressed = match s.action {
            Action::Delay => {
                let e = ev.last_mut()?;
                e.2 = e.2.saturating_add(s.ms);
                if e.2 > 25599 {
                    return None;
                }
                continue;
            }
            Action::Down => true,
            Action::Up => false,
        };
        let u = match BUTTONS80.iter().find(|b| b.0 == s.key) {
            Some(&(_, u)) => u,
            None => match crate::device::key_usage(&s.key)? {
                u @ 0xe4..=0xe7 => u - 4,
                u => Some(u).filter(|&u| recordable80(model, u))?,
            },
        };
        ev.push((u, pressed, 0));
    }
    let (count, mode) = match m.mode {
        PlayMode::Loop => (m.loops.clamp(1, 0xffff) as u16, 1),
        PlayMode::WhileHeld => (1, 2),
        PlayMode::Toggle => (1, 4),
    };
    let (r, all) = record80(count, &ev, if s8801(model) { 10 } else { 1 });
    (!ev.is_empty() && all).then_some((r, mode))
}

/// The key code of macro n of the window's list before `macro_buffers` gives it its buffer.
pub fn macro80_key(model: &Model, n: usize, m: &crate::model::Macro) -> Option<[u8; 4]> {
    let (_, mode) = macro80(model, m)?;
    Some([0x70, u8::try_from(n).ok().filter(|&n| n < 0x80)? | 0x80, mode, 0])
}

// ------------------------------------------------------------------ build 7a7c5b20 (Lavawolf M701)
//
// OemDrv 7a7c5b20 (Cfg appdir BY8801; decompile ghidra/out/sino-ms-7a7c5b20.c, NOTES.md "BY8801").
// FindDev FUN_00432a00: VID_258A&PID_1007, usage page 0xff00 usage 1, m_hDevice (feature report 6)
// and m_hGeneral (feature report 4). Get / set FUN_00432f50 / FUN_00432ec0: id, then the data.
// General block (0x99 bytes after the id, Apply FUN_00408e50): [7] >> 4 = report rate code 1-4,
// [0x46] low nibble = enabled stage count, [0x47] >> 4 = sensor index (FUN_0042bd50, 7 = 0x3610), bit 0
// = X/Y separate (0x9800 / 0x3360 only), [0x49..0x59] 16 DPI codes (X/Y pairs when separate) & 0x7f,
// | 0x80 = disabled, [0x5c..0x60] lighting, [0x63..] stage colours, [0x93..0x99] the mouse's password.
// Matrix report 6 (0x47f bytes after the id): [0..0x400] macro buffers, [0x400] current mode + 1,
// [0x401..0x479] 3 modes x 10 dwords (FUN_00408a10: low nibble of the first byte = key number 1-10),
// [0x479..] the password again. The driver never reads the matrix back; the current DPI stage is
// not in either block (the driver keeps what the mouse has).

const G8801: usize = 0x9a;
const M8801: usize = 0x480;

/// FUN_00408430 (keyinfo -> hardware code), little endian, key number nibble cleared.
const MOUSE8801: [(Func, u8); 5] = [(Func::Click, 0xf0), (Func::Menu, 0xf1), (Func::Middle, 0xf2), (Func::Forward, 0xf3), (Func::Back, 0xf4)];

fn encode8801(f: &Func) -> Option<[u8; 4]> {
    if let Some(m) = MOUSE8801.iter().find(|m| &m.0 == f) {
        return Some([0x10, m.1, 0, 0]);
    }
    Some(match f {
        // kind 2: 60 mods usage usage2
        Func::Key(k) => [0x60, 0, crate::device::key_usage(k)?, 0],
        Func::Combo(spec) => {
            let parts: Vec<&str> = spec.split('+').collect();
            let (key, mods) = parts.split_last()?;
            let mut mask = 0;
            for m in mods {
                mask |= crate::device::combo_mask(m)?;
            }
            [0x60, mask, crate::device::key_usage(key)?, 0]
        }
        Func::Dpi(1) => [0x40, 0, 0, 0],
        Func::Dpi(2) => [0x40, 0x20, 0, 0],
        Func::Dpi(3) => [0x40, 0x40, 0, 0],
        Func::Disabled => [0x50, 0x01, 0, 0],
        Func::Raw(b) => [b[0] & 0xf0, b[1], b[2], b[3]],
        _ => return None,
    })
}

fn decode8801(b: [u8; 4]) -> Option<Func> {
    let b = [b[0] & 0xf0, b[1], b[2], b[3]];
    if b[0] == 0x10 {
        if let Some(m) = MOUSE8801.iter().find(|m| m.1 == b[1]) {
            return Some(m.0.clone());
        }
    }
    decode_func_like(b, 0x60).or(match b {
        [0x40, 0, ..] => Some(Func::Dpi(1)),
        [0x40, 0x20, ..] => Some(Func::Dpi(2)),
        [0x40, 0x40, ..] => Some(Func::Dpi(3)),
        [0x50, 0x01, ..] => Some(Func::Disabled),
        _ => None,
    })
}

/// A key / combination code with kind byte `kind` (`kind mods usage 00`).
fn decode_func_like(b: [u8; 4], kind: u8) -> Option<Func> {
    if b[0] != kind || b[3] != 0 || b[2] == 0 {
        return None;
    }
    decode_std([0x21, b[1], b[2], 0])
}

fn s8801_matrix(model: &Model, buttons: &[[u8; 4]]) -> Vec<u8> {
    let mut m = vec![0u8; KEYS8832 * 4];
    for i in 0..KEYS8832 {
        m[4 * i..4 * i + 4].copy_from_slice(&0x150u32.to_le_bytes());
    }
    for (b, &c) in model.buttons.iter().zip(model.defaults) {
        let o = b.off as usize * 4;
        if o + 4 <= m.len() {
            m[o..o + 4].copy_from_slice(&c.to_le_bytes());
        }
    }
    for (b, c) in model.buttons.iter().zip(buttons) {
        let o = b.off as usize * 4;
        if o + 4 <= m.len() {
            m[o..o + 4].copy_from_slice(c);
        }
    }
    for i in 0..KEYS8832 {
        m[4 * i] = m[4 * i] & 0xf0 | (i as u8 + 1);
    }
    m
}

// ------------------------------------------------------------------ BY8801 lighting
//
// Apply (FUN_00408e50) puts profile +0x740..0x747 in general [0x5c..0x60] (after the id):
//   [0x5c] TYPE << 4 | A   [0x5d] B   [0x5e] C   [0x5f] D | E << 4
// from the four panels of the window (FUN_00404980; each radio resets its panel to the
// defaults): "平穏" with brightness (TYPE 2, A 8, D 2, E = 1..10 = 5..100 %, default 9),
// "呼吸" breathing (TYPE 2, A 2, D 2, E = 1..5 = 4..8 s, default 1), "明滅" flicker (TYPE 4,
// B = 1..10 Hz (default 1), C = count 1..10 (3), effect A / D, E = 1..5 (1)) and a second
// "平穏" with a time (TYPE 8, B = 1..10 = 0.5..5 s (2), effect A / D, E (1), C 0). Effects
// (tc_adv_str16..23): breathing 2/2, steady 8/2, neon 4/0, colourful flash 2/4, seven-colour
// steady 8/4, single breathing 2/1, single steady 8/1. Here the effect, count and E of the last
// two panels stay as the mouse has them (the defaults when switching to them).

const LED8801: usize = 0x5c;

pub static LIGHT8801: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        crate::compx::led_mode(0x28, "Steady", false, false, true),
        crate::compx::led_mode(0x22, "Breathing", false, true, false),
        crate::compx::led_mode(0x40, "Flicker", false, true, false),
        crate::compx::led_mode(0x80, "Timed", false, true, false),
    ],
    light: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
    speed: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
};

/// The window's mode for general [0x5c] (after the id).
fn mode8801(b: u8) -> Option<usize> {
    LIGHT8801.modes.iter().position(|m| m.hw == b || b >> 4 != 2 && m.hw == b & 0xf0)
}

pub fn lights8801_to_profile(img: &[u8], p: &mut crate::model::Profile) {
    let Some(x) = img.get(1 + LED8801..1 + LED8801 + 4) else { return };
    let Some(i) = mode8801(x[0]) else { return };
    p.lights_known = true;
    p.light_mode = i;
    let mut l = p.lights.get(i).cloned().unwrap_or(crate::model::LightMode { color: 0xff0000, brightness: 0, speed: 0 });
    let v = match i {
        0 | 1 => x[3] >> 4,
        _ => x[1],
    };
    let at = (v.max(1) - 1).min(9);
    if i == 0 { l.brightness = at } else { l.speed = at.min(if i == 1 { 4 } else { 9 }) }
    if p.lights.len() <= i {
        p.lights.resize(i + 1, l.clone());
    }
    p.lights[i] = l;
}

pub fn lights8801_from_profile(p: &crate::model::Profile, img: &mut [u8]) {
    if !p.lights_known || img.len() < 1 + LED8801 + 4 {
        return;
    }
    let Some(m) = LIGHT8801.modes.get(p.light_mode) else { return };
    let l = p.lights.get(p.light_mode).cloned().unwrap_or(crate::model::LightMode { color: 0xff0000, brightness: 0, speed: 0 });
    let x = &mut img[1 + LED8801..1 + LED8801 + 4];
    let same = mode8801(x[0]) == Some(p.light_mode);
    let v = match m.hw {
        0x28 => [0x28, 0, 0, 0x02 | (l.brightness.min(9) + 1) << 4],
        0x22 => [0x22, 0, 0, 0x02 | (l.speed.min(4) + 1) << 4],
        0x40 if same => [x[0], l.speed.min(9) + 1, x[2], x[3]],
        0x40 => [0x42, l.speed.min(9) + 1, 3, 0x12],
        _ if same => [x[0], l.speed.min(9) + 1, 0, x[3]],
        _ => [0x82, l.speed.min(9) + 1, 0, 0x12],
    };
    x.copy_from_slice(&v);
}

fn s8801_decode(g: &[u8], buttons: Vec<[u8; 4]>) -> DeviceProfile {
    let d = &g[1..];
    let xy = d[0x47] & 1 != 0;
    let mut stages = [[0u8; 5]; 5];
    for (i, s) in stages.iter_mut().enumerate() {
        let (x, y) = if xy { (d[0x49 + 2 * i], d[0x4a + 2 * i]) } else { (d[0x49 + i], d[0x49 + i]) };
        *s = [(x & 0x80 == 0) as u8, x & 0x7f, 0, y & 0x7f, 0];
    }
    let first = stages.iter().position(|s| s[0] != 0).unwrap_or(0);
    DeviceProfile { stage: first as u8, stages, polling_ms: rate_to_ms(d[7] >> 4), buttons, led: [0; 7], image: g.to_vec() }
}

fn s8801_read(d: &Device) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let g = d.get_feature(4, feature_len(d, 4).unwrap_or(G8801))?;
    if g.len() < G8801 {
        return Err(std::io::Error::other("general block too short"));
    }
    let profiles = (0..5).map(|_| {
        let b = buttons_of(model, &defaults(model));
        s8801_decode(&g, b)
    }).collect();
    Ok(DeviceConfig { active: 0, profiles, macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() })
}

fn s8801_write(d: &Device, new: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let modes = (model.modes.max(1) as usize).min(3);
    let a = (new.active as usize).min(modes - 1);
    let p = &new.profiles[a];
    // general block, read-modify-write as Apply does: rate, stage count, DPI codes
    let gl = feature_len(d, 4).unwrap_or(G8801);
    let mut g = d.get_feature(4, gl)?;
    if g.len() < G8801 {
        return Err(std::io::Error::other("general block too short"));
    }
    {
        let x = &mut g[1..];
        x[7] = x[7] & 0xf | ms_to_rate(p.polling_ms) << 4;
        let xy = x[0x47] & 1 != 0;
        x[0x49..0x59].fill(0x80);
        let mut on = 0;
        for (i, s) in p.stages.iter().enumerate() {
            let off = if s[0] == 0 { 0x80 } else { on += 1; 0 };
            if xy {
                x[0x49 + 2 * i] = s[1] & 0x7f | off;
                x[0x4a + 2 * i] = s[3] & 0x7f | off;
            } else {
                x[0x49 + i] = s[1] & 0x7f | off;
            }
        }
        x[0x46] = x[0x46] & 0xf0 | (on.max(1) & 0xf);
        if let Some(src) = p.image.get(1 + LED8801..1 + LED8801 + 4) {
            x[LED8801..LED8801 + 4].copy_from_slice(src);
        }
    }
    d.set_feature(&g, gl)?;
    std::thread::sleep(std::time::Duration::from_millis(100));
    // matrix: the macro buffers, current mode, 3 modes x 10 keys, the password
    let mut m = vec![0u8; feature_len(d, 6).unwrap_or(M8801).max(M8801)];
    m[0] = 6;
    let (area, keys) = macro_buffers(model, new)?;
    m[1..1 + AREA8832].copy_from_slice(&area);
    m[1 + 0x400] = a as u8 + 1;
    for (k, q) in keys.iter().enumerate() {
        let o = 1 + 0x401 + k * KEYS8832 * 4;
        m[o..o + KEYS8832 * 4].copy_from_slice(&s8801_matrix(model, q));
    }
    m[1 + 0x479..1 + 0x47f].copy_from_slice(&g[1 + 0x93..1 + 0x99]);
    let n = m.len();
    d.set_feature(&m, n)?;
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut back = s8801_read(d)?;
    for (k, q) in new.profiles.iter().enumerate() {
        back.profiles[k].buttons = q.buttons.clone();
        back.profiles[k].stage = q.stage;
    }
    back.active = new.active;
    Ok(back)
}

// ------------------------------------------------------------------ buttons
//
// OemDrv FUN_004140d0 (keyinfo -> hardware code), little endian:
//   11 m        mouse button, m = 01 left 02 right 04 middle 08 forward 10 back
//   12 01 / ff  wheel up / down          21 mods key 00   key / combination
//   31 m t n    m clicked n times every t ms (double click = 31 01 32 02)
//   41 00/01/02 DPI cycle / + / -        50 01            disabled

pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    if s8801(crate::models::current()) {
        return encode8801(f);
    }
    Some(match f {
        Func::Click => [0x11, 0x01, 0, 0],
        Func::Menu => [0x11, 0x02, 0, 0],
        Func::Middle => [0x11, 0x04, 0, 0],
        Func::Forward => [0x11, 0x08, 0, 0],
        Func::Back => [0x11, 0x10, 0, 0],
        Func::ScrollUp => [0x12, 0x01, 0, 0],
        Func::ScrollDown => [0x12, 0xff, 0, 0],
        Func::Key(k) => [0x21, 0, crate::device::key_usage(k)?, 0],
        Func::Combo(spec) => {
            let parts: Vec<&str> = spec.split('+').collect();
            let (key, mods) = parts.split_last()?;
            let mut mask = 0;
            for m in mods {
                mask |= crate::device::combo_mask(m)?;
            }
            [0x21, mask, crate::device::key_usage(key)?, 0]
        }
        Func::FireKey(fk) if fk.target < 3 => {
            [0x31, [1, 2, 4][fk.target as usize], fk.delay_ms.clamp(1, 255) as u8, fk.times.clamp(1, 255) as u8]
        }
        Func::Dpi(1) => [0x41, 0, 0, 0],
        Func::Dpi(2) => [0x41, 1, 0, 0],
        Func::Dpi(3) => [0x41, 2, 0, 0],
        Func::Disabled => [0x50, 0x01, 0, 0],
        Func::Raw(b) => *b,
        _ => return None,
    })
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    if s8801(crate::models::current()) {
        return decode8801(b);
    }
    decode_std(b)
}

fn decode_std(b: [u8; 4]) -> Option<Func> {
    Some(match b {
        [0x11, 0x01, ..] => Func::Click,
        [0x11, 0x02, ..] => Func::Menu,
        [0x11, 0x04, ..] => Func::Middle,
        [0x11, 0x08, ..] => Func::Forward,
        [0x11, 0x10, ..] => Func::Back,
        [0x12, 0x01, ..] => Func::ScrollUp,
        [0x12, 0xff, ..] => Func::ScrollDown,
        [0x21, 0, k, 0] => Func::Key(crate::device::usage_key(k)),
        [0x21, mask, k, 0] => {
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
        [0x31, m @ (1 | 2 | 4), t, n] => Func::FireKey(FireKey {
            target: match m { 1 => 0, 2 => 1, _ => 2 },
            key: String::new(),
            times: n as u32,
            delay_ms: t as u32,
        }),
        [0x41, 0, ..] => Func::Dpi(1),
        [0x41, 1, ..] => Func::Dpi(2),
        [0x41, 2, ..] => Func::Dpi(3),
        [0x50, 0x01, ..] => Func::Disabled,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {

    include!("sino_driver_macros.in");

    /// FUN_004159a0's slots: the mode, its nibbles and the Steady colour in RGBIndex order;
    /// nothing else of the block moves.
    #[test]
    fn lights_are_the_general_blocks_slots() {
        let m = crate::models::by_key("m616-rgb").unwrap();
        let ml = m.mouse_lights().0.expect("listed");
        assert_eq!(ml.modes.iter().map(|x| x.hw).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 10, 9, 0]);
        let mut g = vec![0u8; GENERAL];
        g[0x2d] = 3;
        g[0x34] = 0x42;
        g[0x30] = 0x35;
        g[0x31..0x34].copy_from_slice(&[0x10, 0x20, 0x30]);
        let mut p = crate::model::Profile::default();
        lights_to_profile(m, &g, &mut p);
        assert!(p.lights_known);
        assert_eq!(p.light_mode, 2, "Breathing");
        assert_eq!((p.lights[2].speed, p.lights[2].brightness), (1, 3));
        assert_eq!((p.lights[1].color, p.lights[1].brightness), (0x102030, 2));
        let mut back = g.clone();
        lights_from_profile(m, &p, &mut back);
        assert_eq!(back, g, "unchanged window, unchanged block");
        p.light_mode = 1;
        p.lights[1] = crate::model::LightMode { color: 0xaabbcc, brightness: 0, speed: 2 };
        lights_from_profile(m, &p, &mut back);
        assert_eq!((back[0x2d], back[0x30], &back[0x31..0x34]), (2, 0x15, &[0xaa, 0xbb, 0xcc][..]));
        assert_eq!(back[0x34], 0x42, "only the mode's own slot");
        p.light_mode = 5;
        p.lights[5].speed = 2;
        lights_from_profile(m, &p, &mut back);
        assert_eq!((back[0x2d], back[0x75]), (10, 3));
        p.light_mode = 7;
        lights_from_profile(m, &p, &mut back);
        assert_eq!((back[0x2d], back[0x7a]), (0, 0));
        let mut q = crate::model::Profile::default();
        g[0x2d] = 6;
        lights_to_profile(m, &g, &mut q);
        assert!(!q.lights_known, "Colorful Steady is masked off on this mouse");
    }

    /// The BY24G drivers: the list's place + 1 at 0x3d, the off effect 0, the slots 0x10 on.
    #[test]
    fn by24g_lights_are_0x10_further_on() {
        let m = crate::models::by_key("m602-ks").unwrap();
        let ml = m.mouse_lights().0.expect("listed");
        assert_eq!(ml.modes.iter().map(|x| x.hw).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 8, 9, 0]);
        let mut g = vec![0u8; GENERAL24];
        g[0x3d] = 2;
        g[0x40] = 0x40;
        let mut p = crate::model::Profile::default();
        lights_to_profile(m, &g, &mut p);
        assert_eq!((p.light_mode, p.lights[1].brightness), (1, 3));
        p.light_mode = 3;
        p.lights[3].speed = 2;
        let mut back = g.clone();
        lights_from_profile(m, &p, &mut back);
        assert_eq!((back[0x3d], back[0x5b]), (4, 3));
        assert_eq!(back[0x7a], 0);
        let m811 = crate::models::by_key("m811-rgb-pro-m811w").unwrap().mouse_lights().0.unwrap();
        assert_eq!(m811.modes.len(), 3, "LedMask 0xff8");
        assert_eq!((m811.light, m811.speed), (&[0, 1, 2, 3, 4][..], &[0, 1, 2, 3, 4][..]));
        assert!(!m811.modes[1].color, "SubFw 1: Steady's palette stays as the mouse holds it");
    }

    #[test]
    fn every_sino_light_key_is_a_sino_mouse() {
        for (k, l) in LIGHTS {
            let m = crate::models::by_key(k).unwrap_or_else(|| panic!("{k}"));
            assert_eq!(l.at == 0x10, m.proto == crate::models::Proto::SinoBy24g, "{k}");
            assert!(matches!(m.proto, crate::models::Proto::Sino | crate::models::Proto::SinoBy24g), "{k}");
        }
    }

    /// What FUN_00414810 makes of one action of its macro object (VK, parameter, flags 0 =
    /// down, delay), read out of its switch: the driver's half of the comparison below.
    fn driver_act(vk: u8, param: u8, flags: u16, delay: u32) -> SinoAct {
        let neg = param.wrapping_neg();
        let (mut kind, mut value, mut press) = match vk {
            0x10 | 0xa0 | 0xa1 => (6, 2, true),
            0x11 | 0xa2 | 0xa3 => (6, 1, true),
            0x12 | 0xa4 | 0xa5 => (6, 4, true),
            0x5b | 0x5c => (6, 8, true),
            0xf0..=0xf4 => (1, 1 << (vk - 0xf0), true),
            0xf5 => (4, param, false),
            0xf6 => (4, neg, false),
            0xf7 => (3, neg, false),
            0xf8 => (3, param, false),
            0xf9 => (2, neg, false),
            0xfa => (2, param, false),
            _ => (5, 0, true),
        };
        if kind == 5 || value == 0 && matches!(vk, 0xf5..=0xfa) {
            // a movement of 0 falls to the key table too, and stays without the press bit
            press = kind == 5;
            kind = 5;
            value = VK_HID.iter().find(|h| h.1 == vk).map_or(0, |h| h.0);
        }
        SinoAct { kind, value, press: press && flags == 0, delay }
    }

    /// Every record the driver's serializer made, made again here from the same actions.
    #[test]
    fn the_records_are_the_drivers_own() {
        assert_eq!(MACRO_KEYS.to_vec(), VK_HID.iter().map(|h| h.0).collect::<Vec<_>>());
        for (i, &(acts, want)) in DRIVER_MACROS.iter().enumerate() {
            let end = acts.iter().position(|a| a.0 == 0 && a.3 == 0).unwrap_or(acts.len());
            let ours: Vec<SinoAct> = acts[..end].iter().map(|&(v, p, f, d)| driver_act(v, p, f, d)).collect();
            assert_eq!(macro_record(&ours), want, "macro {i}: {:?}", &acts[..end.min(4)]);
        }
        assert_eq!(DRIVER_MACROS.len(), 400);
    }

    /// The window's macros go to buffers numbered as the driver numbers them, and the keys
    /// follow; a code the mouse got elsewhere is refused rather than pointed at our records.
    #[test]
    fn macros_get_the_drivers_buffers() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Sino && m.modes >= 2).unwrap();
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("Q");
        m.steps = vec![st(Action::Down, "RShift", 0), st(Action::Down, "Q", 0), st(Action::Delay, "", 300),
                       st(Action::Up, "Q", 0), st(Action::Delay, "", 9000), st(Action::Up, "RShift", 0)];
        let acts = macro_acts(model, &m).unwrap();
        assert_eq!(macro_record(&acts), vec![0, 4, 0xe0, 1, 2, 0xd1, 0x2c, 0x14, 0x5f, 0xff, 0x14, 0x60, 1, 2]);
        m.mode = PlayMode::WhileHeld;
        assert_eq!(macro_key(model, 3, &m), Some([0x70, 0x83, 2, 1]));
        let prof = |b: Vec<[u8; 4]>| DeviceProfile { stage: 0, stages: [[0; 5]; 5], polling_ms: 1, buttons: b, led: [0; 7], image: Vec::new() };
        let new = DeviceConfig {
            active: 0,
            profiles: vec![prof(vec![[0x11, 1, 0, 0], [0x70, 0x85, 1, 3]]), prof(vec![[0x70, 0x83, 2, 1], [0x70, 0x85, 1, 3]])],
            macros: Vec::new(),
            blocks: vec![(0x83, vec![3]), (0x85, vec![5])],
        };
        let out = number_macros(model, &new).unwrap();
        assert_eq!(out.profiles[0].buttons[1], [0x70, 1, 1, 3]);
        assert_eq!(out.profiles[1].buttons, vec![[0x70, 2, 2, 1], [0x70, 1, 1, 3]]);
        assert_eq!(out.blocks, vec![(1, vec![5]), (2, vec![3])]);
        let mut foreign = new.clone();
        foreign.profiles[1].buttons[0] = [0x70, 1, 1, 1];
        assert!(number_macros(model, &foreign).is_err());
        foreign.blocks.clear();
        assert_eq!(number_macros(model, &foreign).unwrap(), foreign, "nothing of ours bound: left as it is");
        m.steps.push(st(Action::Down, "F13", 0));
        assert_eq!(macro_key(model, 3, &m), None, "a key outside the driver's table is not bound");
    }

    mod s8832 {
        use super::super::*;
        include!("s8832_driver_macros.in");

        /// FUN_0040d090 of the M712's driver run on random macros (keys it knows and keys it does
        /// not, short and long delays, delays past one byte of hundreds, play counts of 0 and
        /// past 255, records that overflow), against `record80`.
        #[test]
        fn the_m712_record_is_the_drivers_own() {
            let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Sino8832).unwrap();
            for (n, (count, ev, want)) in DRIVER_RECORDS.iter().enumerate() {
                let hex: String = record80(*count, ev, 1).0.iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(hex, *want, "case {n}");
            }
            for &(_, u) in VK_USAGE.iter() {
                assert!(recordable80(model, u) || (0xf0..=0xf2).contains(&u), "{u:#04x}");
            }
            for u in (0..=0xff).filter(|&u| recordable80(model, u)) {
                assert!(VK_USAGE.iter().any(|&(_, x)| x == u), "{u:#04x} is not in the driver's table");
            }
        }

        /// The window's macros into the buffers before the matrix, numbered in key order over
        /// the three modes, and the keys' `90 MODE|ID<<4 00 00`.
        #[test]
        fn m712_macros_fill_report_6() {
            use crate::model::{Action, Macro, MacroStep, PlayMode};
            let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Sino8832).unwrap();
            let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
            let mut m = Macro::new("Q");
            m.loops = 3;
            m.steps = vec![st(Action::Down, "RShift", 0), st(Action::Down, "Mouse Left", 0), st(Action::Delay, "", 300),
                           st(Action::Up, "Mouse Left", 0), st(Action::Up, "RShift", 0)];
            let (r, mode) = macro80(model, &m).unwrap();
            assert_eq!((r[..12].to_vec(), mode), (vec![0, 3, 1, 0xe1, 0, 0xf0, 3, 3, 0x81, 0xf0, 0x81, 0xe1], 1));
            m.mode = PlayMode::WhileHeld;
            assert_eq!(macro80_key(model, 3, &m), Some([0x70, 0x83, 2, 0]));
            m.steps[2].ms = 25600;
            assert_eq!(macro80(model, &m), None, "the hundreds take one byte");
            m.steps[2].ms = 300;
            let prof = |b: Vec<[u8; 4]>| DeviceProfile { stage: 0, stages: [[0; 5]; 5], polling_ms: 1, buttons: b, led: [0; 7], image: Vec::new() };
            let keep = [0x11, 1, 0, 0];
            let new = DeviceConfig {
                active: 0,
                profiles: vec![prof(vec![keep, [0x70, 0x85, 1, 0]]), prof(vec![[0x70, 0x83, 2, 0], [0x70, 0x85, 1, 0]])],
                macros: Vec::new(),
                blocks: vec![(0x83, vec![3; REC8832]), (0x85, vec![5; REC8832])],
            };
            let (area, keys) = s8832_matrix(model, &new).unwrap();
            assert_eq!((area[0], area[REC8832], area[2 * REC8832]), (5, 3, 0));
            assert_eq!(keys[..8], [0x11, 1, 0, 0, 0x90, 0x11, 0, 0]);
            assert_eq!(keys[40..48], [0x90, 0x22, 0, 0, 0x90, 0x11, 0, 0]);
            assert_eq!(keys[80..88], keys[40..48], "the third mode is the second's");
            let mut many = new.clone();
            many.profiles[0].buttons = (0..9).map(|n| [0x70, 0x80 + n, 1, 0]).collect();
            many.blocks = (0..9).map(|n| (0x80 + n, vec![0; REC8832])).collect();
            assert!(s8832_matrix(model, &many).is_err(), "eight buffers");
        }
    }

    mod by24g {
        use super::super::*;
        include!("by24g_driver_macros.in");

        /// The CDrvBY24G serializer of the M602-KS's driver (the M910-KS, M811-RGB-PRO and
        /// M690-PRO builds give the same bytes) run on random macros of keys, modifiers and
        /// mouse buttons, against `macro_record`; and the keys `macro_acts` lets through are
        /// the ones its table holds.
        #[test]
        fn by24g_records_are_the_drivers_own() {
            for (n, (ev, want)) in DRIVER_RECORDS.iter().enumerate() {
                let acts: Vec<SinoAct> = ev
                    .iter()
                    .map(|&(u, flags, delay)| {
                        let (kind, value) = match u {
                            0xf0..=0xf4 => (1, 1 << (u - 0xf0)),
                            0xe0..=0xe7 => (6, [1, 2, 4, 8][(u & 3) as usize]),
                            u => (5, u),
                        };
                        SinoAct { kind, value, press: flags == 0, delay }
                    })
                    .collect();
                let hex: String = macro_record(&acts).iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(hex, *want, "case {n}");
            }
            let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::SinoBy24g).unwrap();
            let one = |u: u8| {
                let mut m = crate::model::Macro::new("k");
                let key = crate::device::usage_key(u);
                m.steps = vec![crate::model::MacroStep { action: crate::model::Action::Down, key, ms: 0 }];
                macro_acts(model, &m).is_some()
            };
            for &u in MACRO_KEYS.iter().filter(|&&u| crate::device::key_usage(&crate::device::usage_key(u)) == Some(u)) {
                assert_eq!(one(u), USAGES.contains(&u), "{u:#04x}");
            }
        }
    }

    mod s8801 {
        use super::super::*;
        include!("s8801_driver_macros.in");

        /// FUN_00408b40 of the M701's driver (delays in steps of 10 ms) run on random macros,
        /// against `record80`.
        #[test]
        fn the_m701_record_is_the_drivers_own() {
            let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Sino8801).unwrap();
            for (n, (count, ev, want)) in DRIVER_RECORDS.iter().enumerate() {
                let hex: String = record80(*count, ev, 10).0.iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(hex, *want, "case {n}");
            }
            for &(_, u) in VK_USAGE.iter() {
                assert!(recordable80(model, u) || (0xf0..=0xf2).contains(&u), "{u:#04x}");
            }
            for u in (0..=0xff).filter(|&u| recordable80(model, u)) {
                assert!(VK_USAGE.iter().any(|&(_, x)| x == u), "{u:#04x} is not in the driver's table");
            }
            let st = |action, key: &str, ms| crate::model::MacroStep { action, key: key.into(), ms };
            let mut m = crate::model::Macro::new("P");
            m.steps = vec![st(crate::model::Action::Down, "A", 0), st(crate::model::Action::Delay, "", 1234),
                           st(crate::model::Action::Up, "A", 0)];
            assert_eq!(macro80(model, &m).unwrap().0[..6], [0, 1, 0x7b, 4, 0x81, 4]);
            // the key's number in the low nibble, as for every key of this matrix
            let keys = s8801_matrix(model, &[[0x90, 0x21, 0, 0]]);
            let i = model.buttons[0].off as usize;
            assert_eq!(keys[4 * i..4 * i + 2], [0x90 | (i as u8 + 1), 0x21]);
        }
    }

    /// Every function this protocol can name, back as itself.
    ///
    /// A button whose bytes decode to something other than what was asked for is the worst
    /// kind of fault here: the mouse obeys, and what it was told is wrong. The keys are swept
    /// rather than sampled, because one bad row in a table is what sampling walks past, and
    /// only usages `usage_key` names are offered, since the menu names a key to assign it.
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
            trip(Func::Key(name.clone()), &mut n);
            // combos take the same shape with the modifier mask filled in
            for m in ["CTRL", "SHIFT", "ALT", "WIN", "CTRL+SHIFT", "CTRL+ALT"] {
                trip(Func::Combo(format!("{m}+{name}")), &mut n);
            }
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
        assert!(n >= 100, "only {n} functions round-tripped, a table must have shrunk");
    }
    use super::*;

    #[test]
    fn s8832_general_decodes() {
        let m = crate::models::by_key("m712").unwrap();
        let mut g = vec![0u8; G8832];
        g[0] = 4;
        g[1] = 4;
        g[4..12].copy_from_slice(&[4, 9, 0x13, 0x1d, 0x80 | 0x27, 0x80, 0x80, 0x80]);
        let mode = [8, 1, 3, 3, 3, 2, 3, 1, 0];
        let p = s8832_decode(m, &g, &mode, 0, &vec![0u8; 3 * KEYS8832 * 4]);
        assert_eq!((p.stage, p.polling_ms, p.stages[1], p.stages[4][0]), (1, 2, [1, 9, 0, 9, 0], 0));
    }

    /// BY8801: the four panels' bytes at general [0x5c..0x60]; flicker keeps its effect and count.
    #[test]
    fn s8801_lighting_is_the_apply_bytes() {
        let mut img = vec![0u8; G8801];
        let mut pr = crate::model::Profile::default();
        pr.lights_known = true;
        pr.light_mode = 0;
        pr.lights[0].brightness = 8; // 85 %, the driver's default
        lights8801_from_profile(&pr, &mut img);
        assert_eq!(img[0x5d..0x61], [0x28, 0, 0, 0x92]);
        pr.light_mode = 2;
        pr.lights[2].speed = 4; // 5 Hz
        lights8801_from_profile(&pr, &mut img);
        assert_eq!(img[0x5d..0x61], [0x42, 5, 3, 0x12]);
        img[0x5d..0x61].copy_from_slice(&[0x44, 5, 7, 0x30]); // neon, 7 times, 4.0 s... as set on Windows
        pr.lights[2].speed = 9;
        lights8801_from_profile(&pr, &mut img);
        assert_eq!(img[0x5d..0x61], [0x44, 10, 7, 0x30]);
        let mut back = crate::model::Profile::default();
        lights8801_to_profile(&img, &mut back);
        assert_eq!((back.light_mode, back.lights[2].speed), (2, 9));
        img[0x5d..0x61].copy_from_slice(&[0x22, 0, 0, 0x32]);
        lights8801_to_profile(&img, &mut back);
        assert_eq!((back.light_mode, back.lights[1].speed), (1, 2));
    }

    /// The LED block Apply builds: effect << 4 | level, the count / direction byte, the colours.
    #[test]
    fn s8832_lighting_is_the_apply_block() {
        let mut img = vec![0u8; G8832];
        let mut pr = crate::model::Profile::default();
        pr.lights_known = true;
        pr.light_mode = 1; // Steady, brightness level 9 (85 / 100 %)
        pr.lights[1] = crate::model::LightMode { color: 0x102030, brightness: 8, speed: 0 };
        lights8832_from_profile(&pr, &mut img);
        assert_eq!(img[0x14..0x1a], [0x29, 0, 0x10, 0x20, 0x30, 0]);
        pr.light_mode = 2; // Breathing, speed 3, one colour
        pr.lights[2] = crate::model::LightMode { color: 0xff8000, brightness: 0, speed: 2 };
        lights8832_from_profile(&pr, &mut img);
        assert_eq!(img[0x14..0x1a], [0x33, 1, 0xff, 0x80, 0, 0]);
        pr.light_mode = 5; // Colorful Steady: the driver's five default colours
        lights8832_from_profile(&pr, &mut img);
        assert_eq!(img[0x14..0x25], [0x62, 0, 0xff, 0, 0, 0, 0, 0xff, 0, 0xff, 0, 0x80, 0, 0xff, 0xfa, 0xc6, 3]);
        pr.light_mode = 11; // None
        lights8832_from_profile(&pr, &mut img);
        assert!(img[0x14..0x2b].iter().all(|&b| b == 0));
        let mut back = crate::model::Profile::default();
        img[0x14] = 0x33;
        img[0x16..0x19].copy_from_slice(&[1, 2, 3]);
        lights8832_to_profile(&img, &mut back);
        assert_eq!((back.light_mode, back.lights[2].speed, back.lights[2].color), (2, 2, 0x010203));
    }

    #[test]
    fn s8801_codes_and_blocks() {
        let m = crate::models::by_key("lavawolf-m701").unwrap();
        assert_eq!(encode8801(&Func::Back), Some([0x10, 0xf4, 0, 0]));
        assert_eq!(decode8801([0x13, 0xf1, 0, 0]), Some(Func::Menu));
        assert_eq!(decode8801([0x67, 0, 0x04, 0]), Some(Func::Key(crate::device::usage_key(4))));
        assert_eq!(decode8801([0x48, 0x40, 0, 0]), Some(Func::Dpi(3)));
        // general: 500 Hz, stages 1..5 = codes 3/5/7/10/14, the 4th disabled
        let mut g = vec![0u8; G8801];
        g[0] = 4;
        g[1 + 7] = 3 << 4;
        g[1 + 0x49..1 + 0x4e].copy_from_slice(&[3, 5, 7, 0x80 | 10, 14]);
        let p = s8801_decode(&g, Vec::new());
        assert_eq!((p.polling_ms, p.stages[1], p.stages[3][0]), (2, [1, 5, 0, 5, 0], 0));
        // matrix: defaults from the Cfg, key number in the low nibble
        let mx = s8801_matrix(m, &[[0x50, 1, 0, 0]]);
        assert_eq!(&mx[..8], &[0x51, 1, 0, 0, 0x12, 0xf1, 0, 0]);
    }

    #[test]
    fn general_block_round_trips() {
        let m = crate::models::by_key("m719-rgb-lit").unwrap();
        // 5 stages, stage 3 (index 2) active, hw values 4/8/16/24/40, 500 Hz
        let mut g = vec![0u8; GENERAL];
        g[0] = 100;
        g[2] = 3;
        g[3] = 5 | 3 << 4;
        g[4] = 0xe0;
        g[5..10].copy_from_slice(&[4, 8, 16, 24, 40]);
        let p = decode(m, &g, &defaults(m));
        assert_eq!((p.stage, p.polling_ms), (2, 2));
        assert_eq!(p.stages[4], [1, 40, 0, 40, 0]);
        assert_eq!(decode_func(p.buttons[0]), Some(Func::Click));
        let mut q = p.clone();
        q.stages[1][0] = 0; // disable stage 2: stage 3 becomes the 2nd enabled one
        let (g2, _) = encode(m, &q);
        assert_eq!((g2[3], g2[4]), (4 | 2 << 4, 0xe2));
        let (g3, m3) = encode(m, &p);
        assert_eq!(g3, g);
        assert_eq!(decode(m, &g3, &m3), p);
    }

    #[test]
    fn by24g_block_compacts_enabled_stages() {
        let m = crate::models::by_key("m602-ks").unwrap();
        // FUN_0040b700 layout: 3 enabled stages, the 2nd active, 1000 Hz, 16-bit values
        let mut g = vec![0u8; GENERAL24];
        g[0] = 100;
        g[2] = 4;
        g[3] = 3 | 2 << 4;
        g[5..11].copy_from_slice(&[4, 0, 8, 0, 0x10, 1]);
        let p = decode(m, &g, &defaults(m));
        assert_eq!((p.stage, p.polling_ms), (1, 1));
        assert_eq!(p.stages[2], [1, 0x10, 1, 0x10, 1]);
        assert_eq!(p.stages[3][0], 0);
        assert_eq!(encode(m, &p).0, g);
        let mut q = p.clone();
        q.stages[0][0] = 0; // the active stage moves to the 1st position
        let (g2, _) = encode(m, &q);
        assert_eq!((g2[3], &g2[5..9]), (2 | 1 << 4, &[8, 0, 0x10, 1][..]));
    }

    #[test]
    fn button_codes_match_oemdrv() {
        assert_eq!(u32::from_le_bytes(encode_func(&Func::Middle).unwrap()), 0x411);
        assert_eq!(u32::from_le_bytes(encode_func(&Func::Back).unwrap()), 0x1011);
        assert_eq!(u32::from_le_bytes(encode_func(&Func::Dpi(2)).unwrap()), 0x141);
        assert_eq!(u32::from_le_bytes(encode_func(&Func::Disabled).unwrap()), 0x150);
        // Cfg.ini double click (K 0x01,0x16) = 0x2320131
        assert!(matches!(decode_func(0x2320131u32.to_le_bytes()), Some(Func::FireKey(FireKey { target: 0, times: 2, delay_ms: 50, .. }))));
    }
}
