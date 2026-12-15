//! CompX mice (USB 3554:xxxx; wired, 2.4 GHz dongle or both) configured by
//! Redragon's "Mouse Drive Beta.exe" and the Qt drivers. Both talk through the
//! vendor's HIDUsb.dll (decompiled; tools/re/fleet/NOTES.md "CompX"):
//!   17-byte output / input report 8 on interface 1:
//!     08 CMD 00 ADDR_HI ADDR_LO LEN DATA[10] CHK      CHK = 0x55 - sum of the 16 bytes before
//!   CMD 08 = read LEN bytes of the settings flash at ADDR (the reply carries them),
//!   CMD 07 = write them (UsbServer_ReadFalshData / FUN_10005460).
//! Flash map (CS_ProtocolDataParser / MouseConfigParser); every field ends with its
//! own check byte 0x55 - sum(field):
//!   00 report rate code (1/2/4/8 = 1000/500/250/125 Hz, 0x10/0x20 = 2k/4k)
//!   02 number of DPI stages            04 current stage
//!   0c + 4i  stage i: x, y, DPIex      2c + 4i  stage i colour
//!   60 + 4k  button k: type, param1, param2 (KEY_CLASS: 0 off, 1 mouse button,
//!            2 DPI, 5 shortcut -> keys at 100 + 20k: count, count x (state|type, lo, hi))
//! The old Sinowealth OemDrv builds (Lowerdev.dll, e.g. build 670711b3 FUN_00440da0 /
//! FUN_0043f7f0) send the same packets as feature report 8 and get the answer as
//! input report 9, laid out exactly like the question and closing with the same check byte:
//!   09 CMD STATUS(0 = ok, 1 = refused) ADDR_HI ADDR_LO LEN DATA[n] CHK
//! where n is whatever fits the report that mouse declares, so asking for more than n is
//! refused rather than answered (issue #9). Same flash map and key codes.
//! Macros (KC_MacroKey = 6): button k holds `06 k cycles`, its macro the bytes HIDUsb.dll's
//! MacroKeyToBuffer makes at 0x300 + 0x180 * k (`macro_buffer`, held to that function run
//! under emulation). Lighting: `BAR` and `DPI_LIGHT` below. The sensor extras are left as the
//! mouse holds them.

use crate::device::{Device, DeviceConfig, DeviceProfile, MACRO_SLOT, MACRO_SLOTS};
use crate::model::Func;
use crate::models::Model;

/// Bytes of the flash the driver's "read all" fetches (settings, DPI, buttons, LED).
pub const FLASH: usize = 0xc0;
const SHORTCUT: u16 = 0x100;
const STAGES: usize = 5;

fn chk(b: &[u8]) -> u8 {
    0x55u8.wrapping_sub(b.iter().fold(0u8, |a, &x| a.wrapping_add(x)))
}

fn packet(cmd: u8, addr: u16, data: &[u8], len: u8) -> [u8; 17] {
    let mut p = [0u8; 17];
    p[..6].copy_from_slice(&[8, cmd, 0, (addr >> 8) as u8, addr as u8, len]);
    p[6..6 + data.len()].copy_from_slice(data);
    p[16] = chk(&p[..16]);
    p
}

/// The lengths of the two reports an exchange uses, the report id included: the one a command
/// goes out on and the one the answer comes back on.
///
/// Both carry six header bytes, then the data, then the check byte, so a report of `n` bytes
/// carries `n - 7` of data. The full-length seventeen gives the ten every CompX mouse used.
///
/// The OemDrv mice declare these reports themselves and some declare them shorter. The M656 of
/// issue #9 declares both as fifteen, so it carries eight data bytes, and asking it for more
/// than eight is refused: it answers with the second byte set to 1 instead of 0, which is what
/// kept it looking silent.
///
/// The plain output path is left alone, and so is any mouse whose descriptor cannot be read:
/// those keep the lengths every CompX mouse used before.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Sizes {
    out: usize,
    reply: usize,
}

impl Sizes {
    fn of(d: &Device, feature: bool) -> Sizes {
        if !feature {
            return Sizes { out: 17, reply: 17 };
        }
        let desc = std::fs::read(d.found.hidraw_sys().join("device/report_descriptor"))
            .ok()
            .map(|rd| crate::hid::Desc::of(&rd));
        let len = |id, k| desc.as_ref().and_then(|x: &crate::hid::Desc| x.len_of(id, k));
        Sizes {
            out: len(8, crate::hid::Kind::Feat).unwrap_or(17).clamp(8, 17),
            reply: len(9, crate::hid::Kind::In).unwrap_or(17).clamp(8, 17),
        }
    }

    /// Data bytes one exchange carries: the answer without its six header bytes and its check
    /// byte. Asking a mouse for more than this is refused rather than answered.
    fn data(&self) -> usize {
        self.reply.saturating_sub(7).min(10)
    }
}

/// The command codes that read and write the settings flash. Two driver families speak this
/// same packet over feature report 8 and they do not agree on these two numbers.
///
/// The builds whose Cfg.ini has a `[DEV_n]` section, the ones whose mice answer CheckPsd with a
/// CID and a MID, read with 4 and write with 3. That is ReadEEPROM and WriteEEPROM of build
/// 2bb2937b, the M656's own driver, decompiled for issue #9: `uStack_34 = 4` then
/// `SendCommand`, and the answer is taken only when its status byte is 0 and it echoes the
/// address asked for. The packet around the command is byte for byte the one this module
/// already builds.
///
/// The other builds, the Lowerdev.dll ones, read with 8 and write with 7.
///
/// The registry already separates them: a CompxFeature model carries its CID and MID in `bcd`,
/// and only the `[DEV_n]` builds have any. Six of the fourteen do.
const PAIRS: [(u8, u8); 2] = [(8, 7), (4, 3)];

fn eeprom(model: &Model) -> (u8, u8) {
    match model.bcd != (0, 0) {
        true => PAIRS[1],
        false => PAIRS[0],
    }
}

/// The pair this mouse actually uses, settled by asking it rather than by trusting the
/// registry alone.
///
/// Only the read is ever put to the mouse. A read it does not understand is refused and costs
/// nothing; a write it misunderstands is not something to find out by trying, and the same
/// number is a read in one family and a write in the other. So the write is never probed: it
/// is the partner of whichever read answered.
///
/// The mouse says which it understood. Byte 2 of the answer is 0 when it served the request
/// and 1 when it refused it, so this is a question with a real answer rather than a guess.
///
/// `eeprom` gives the order to try, so a mouse the registry has right costs one exchange and
/// a mouse it has wrong still works.
fn negotiate(d: &Device) -> (u8, u8) {
    let first = eeprom(d.found.model);
    if !matches!(d.found.model.proto, crate::models::Proto::CompxFeature) {
        return first;
    }
    // every pair known to this protocol, the registry's guess first. A read is the only thing
    // put to the mouse, so this list holds no write code that is not the partner of a read
    // already tried.
    for pair in [first, PAIRS[0], PAIRS[1]] {
        if xfer_tries(d, true, pair.0, 0, &[], 1, 1).is_ok() {
            return pair;
        }
    }
    first
}

/// Data bytes one exchange of the mouse in hand carries.
fn step(d: &Device) -> usize {
    Sizes::of(d, crate::models::current().proto == crate::models::Proto::CompxFeature).data()
}

/// Sends one command and waits for the mouse's answer to it (the driver retries
/// up to 5 times with 1 s apart).
fn xfer(d: &Device, cmd: u8, addr: u16, data: &[u8], len: u8) -> std::io::Result<[u8; 10]> {
    xfer_via(d, crate::models::current().proto == crate::models::Proto::CompxFeature, cmd, addr, data, len)
}

/// `feature`: the OemDrv builds: SetFeature, answer = input report 9 [9 cmd status ..], which
/// closes with the same check byte as the question does
fn xfer_via(d: &Device, feature: bool, cmd: u8, addr: u16, data: &[u8], len: u8) -> std::io::Result<[u8; 10]> {
    xfer_tries(d, feature, cmd, addr, data, len, 3)
}

fn xfer_tries(d: &Device, feature: bool, cmd: u8, addr: u16, data: &[u8], len: u8, tries: u8) -> std::io::Result<[u8; 10]> {
    let p = packet(cmd, addr, data, len);
    let z = Sizes::of(d, feature);
    for _ in 0..tries {
        if feature {
            d.set_feature(&p[..z.out], z.out)?;
        } else {
            d.write_report(&p)?;
        }
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_millis(1000) {
            let Some(r) = d.read_report(200)?.filter(|r| r.len() >= z.reply) else { continue };
            let ok = if feature {
                r[0] == 9 && r[1] == cmd && r[2] == 0
            } else {
                r[0] == 8 && r[1] == cmd && r[3..5] == p[3..5] && r[16] == chk(&r[..16])
            };
            if ok {
                let mut out = [0u8; 10];
                let n = z.data();
                out[..n].copy_from_slice(&r[6..6 + n]);
                return Ok(out);
            }
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        format!(
            "the mouse did not answer (wireless mouse asleep or off?); sent {} bytes, waited for {}",
            z.out, z.reply
        ),
    ))
}

/// OemDrv CheckPsd (build 43d56b1f FUN_0044ff10): command 1 with a 4-byte challenge,
/// len 8; the answer carries the mouse's chip ids CID, MID at data 4, 5.
pub fn psd(d: &Device) -> Option<(u8, u8)> {
    psd_via(d, true)
}

/// The same question over the plain output report 8 of the "Mouse Drive Beta" mice
/// (`feature` false). Their registry entries carry no CID / MID yet, so `--diagnose` prints
/// what the mouse answers: that is what names one product among the dozens sharing
/// 3554:f55d / f55e / f5d5 (issue #1).
pub fn psd_via(d: &Device, feature: bool) -> Option<(u8, u8)> {
    let r = xfer_via(d, feature, 1, 0, &[0x11, 0x22, 0x33, 0x44], 8).ok()?;
    (r[4] != 0 || r[5] != 0).then_some((r[4], r[5]))
}

fn read_flash(d: &Device, addr: u16, n: usize) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(n);
    let step = step(d);
    let rd = negotiate(d).0;
    while out.len() < n {
        let k = (n - out.len()).min(step);
        let r = xfer(d, rd, addr + out.len() as u16, &[], k as u8)?;
        out.extend_from_slice(&r[..k]);
    }
    Ok(out)
}

fn write_flash(d: &Device, addr: u16, data: &[u8]) -> std::io::Result<()> {
    let step = step(d);
    let wr = negotiate(d).1;
    for (i, c) in data.chunks(step).enumerate() {
        xfer(d, wr, addr + (step * i) as u16, c, c.len() as u8)?;
    }
    Ok(())
}

fn rate_to_ms(code: u8) -> u8 {
    match code {
        2 | 4 | 8 => code,
        _ => 1,
    }
}

/// A shortcut slot holding one key (with modifiers) -> (modifier mask, usage).
fn shortcut_key(s: &[u8]) -> Option<(u8, u8)> {
    let n = *s.first()? as usize;
    if !(2..=6).contains(&n) || s.len() < 3 * n + 2 || s[3 * n + 1] != chk(&s[..3 * n + 1]) {
        return None;
    }
    let (mut mods, mut key) = (0, None);
    for e in s[1..1 + 3 * n].chunks(3) {
        match (e[0] & 0xc0, e[0] & 0xf) {
            (0x80, 0) => mods |= e[1],
            (0x80, 1) if key.is_none() => key = Some(e[1]),
            (0x80, _) => return None,
            _ => {}
        }
    }
    Some((mods, key?))
}

/// mdb ValueConvert.App_AddShortCutKey: every key pressed, then released in reverse.
fn shortcut_bytes(mods: u8, usage: u8) -> Vec<u8> {
    let mut keys: Vec<(u8, u8)> = (0..8).filter(|b| mods & (1 << b) != 0).map(|b| (0, 1 << b)).collect();
    keys.push((1, usage));
    let mut v = vec![2 * keys.len() as u8];
    for &(t, c) in &keys {
        v.extend_from_slice(&[0x80 | t, c, 0]);
    }
    for &(t, c) in keys.iter().rev() {
        v.extend_from_slice(&[0x40 | t, c, 0]);
    }
    v.push(chk(&v));
    v
}

fn decode(model: &Model, flash: &[u8], shortcuts: &[Vec<u8>]) -> DeviceProfile {
    let n = (flash[2] as usize).clamp(1, 8);
    let mut stages = [[0u8; 5]; 5];
    for (i, s) in stages.iter_mut().enumerate() {
        let o = 0xc + 4 * i;
        *s = [(i < n) as u8, flash[o], flash[o + 2], flash[o + 1], flash[o + 2]];
    }
    let buttons = model.buttons.iter().map(|b| {
        let o = 0x60 + 4 * b.off as usize;
        let f = [flash[o], flash[o + 1], flash[o + 2], 0];
        match shortcuts.get(b.off as usize).and_then(|s| shortcut_key(s)) {
            Some((m, u)) if f[0] == 5 => [5, m, u, 1],
            _ => f,
        }
    }).collect();
    DeviceProfile {
        stage: (flash[4] as usize).min(n - 1).min(STAGES - 1) as u8,
        stages,
        polling_ms: rate_to_ms(flash[0]),
        buttons,
        led: [0; 7],
        image: flash.to_vec(),
    }
}

/// The flash image with the profile's settings put in, and the shortcut slots it needs.
pub fn encode(model: &Model, p: &DeviceProfile) -> (Vec<u8>, Vec<(u16, Vec<u8>)>) {
    let mut f = p.image.clone();
    f.resize(FLASH, 0);
    let field = |f: &mut Vec<u8>, at: usize, v: &[u8]| {
        f[at..at + v.len()].copy_from_slice(v);
        f[at + v.len()] = chk(v);
    };
    // the polling code only changes when the UI's value differs (2k/4k stay)
    if rate_to_ms(f[0]) != p.polling_ms {
        field(&mut f, 0, &[p.polling_ms]);
    }
    // the firmware cycles through the first N stages: enabled ones go first
    let on: Vec<usize> = (0..STAGES).filter(|&i| p.stages[i][0] != 0).collect();
    let on = if on.is_empty() { vec![p.stage as usize] } else { on };
    if f[2] as usize != on.len() || f[3] != chk(&[f[2]]) {
        field(&mut f, 2, &[on.len() as u8]);
    }
    let cur = on.iter().position(|&i| i == p.stage as usize).unwrap_or(0) as u8;
    if f[4] != cur || f[5] != chk(&[f[4]]) {
        field(&mut f, 4, &[cur]);
    }
    for (j, &i) in on.iter().enumerate() {
        let s = p.stages[i];
        let o = 0xc + 4 * j;
        if f[o..o + 3] != [s[1], s[3], s[2]] {
            field(&mut f, o, &[s[1], s[3], s[2]]);
        }
    }
    let mut shortcuts = Vec::new();
    for (b, c) in model.buttons.iter().zip(&p.buttons) {
        let k = b.off as usize;
        let o = 0x60 + 4 * k;
        if c[0] == 5 && c[3] == 1 {
            shortcuts.push((SHORTCUT + 0x20 * k as u16, shortcut_bytes(c[1], c[2])));
            field(&mut f, o, &[5, 0, 0]);
        } else if f[o..o + 3] != c[..3] {
            field(&mut f, o, &c[..3]);
        }
    }
    (f, shortcuts)
}

fn read_shortcuts(d: &Device, model: &Model, flash: &[u8]) -> std::io::Result<Vec<Vec<u8>>> {
    let mut out = vec![Vec::new(); 16];
    for b in model.buttons {
        let k = b.off as usize;
        if k < 16 && flash[0x60 + 4 * k] == 5 {
            let head = read_flash(d, SHORTCUT + 0x20 * k as u16, 1)?[0] as usize;
            if (2..=6).contains(&head) {
                out[k] = read_flash(d, SHORTCUT + 0x20 * k as u16, 3 * head + 2)?;
            }
        }
    }
    Ok(out)
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let flash = read_flash(d, 0, FLASH)?;
    let shortcuts = read_shortcuts(d, model, &flash)?;
    let p = decode(model, &flash, &shortcuts);
    // the macros the buttons play, so the window can name them
    let mut blocks = Vec::new();
    for b in model.buttons {
        let k = b.off as usize;
        if k < 16 && flash[0x60 + 4 * k] == 6 {
            let at = MACRO_AT + MACRO_STRIDE * k as u16;
            let n = read_flash(d, at + 0x1f, 1)?[0] as usize;
            if (2..=MACRO_ACTS).contains(&n) {
                let bytes = read_flash(d, at, 0x21 + 5 * n)?;
                if macro_unbuffer(&bytes).is_some() {
                    blocks.push((at, bytes));
                }
            }
        }
    }
    // one configuration on the mouse; the UI's other four profiles stay local
    Ok(DeviceConfig { active: 0, profiles: vec![p; 5], macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks })
}

pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let (n, c) = (&new.profiles[0], &current.profiles[0]);
    let (f, shortcuts) = encode(model, n);
    let (cf, cshort) = encode(model, c);
    for (addr, bytes) in &shortcuts {
        if !cshort.contains(&(*addr, bytes.clone())) {
            write_flash(d, *addr, bytes)?;
        }
    }
    // macros before the buttons that play them, each only when the mouse holds other bytes
    for (addr, bytes) in &new.blocks {
        if read_flash(d, *addr, bytes.len())? != *bytes {
            write_flash(d, *addr, bytes)?;
            if read_flash(d, *addr, bytes.len())? != *bytes {
                return Err(std::io::Error::other("the mouse holds a macro other than the one written"));
            }
        }
    }
    // changed fields only, each with its check byte
    let mut i = 0;
    while i < FLASH {
        if f[i] != cf[i] {
            let start = i;
            while i < FLASH && (f[i] != cf[i] || i - start < 2) {
                i += 1;
            }
            write_flash(d, start as u16, &f[start..i])?;
        } else {
            i += 1;
        }
    }
    let back = read_config(d)?;
    let (a, b) = (&back.profiles[0], &encode_back(model, n));
    if (a.stage, a.polling_ms, &a.buttons) != (b.stage, b.polling_ms, &b.buttons) || a.stages != b.stages {
        return Err(std::io::Error::other("read-back differs from what was written"));
    }
    Ok(back)
}

// ------------------------------------------------------------------ lighting
//
// "Mouse Drive Beta.exe" (FormMain light page, _2In1 / _3In1 "DPI Light Effects") through
// HIDUsb.dll's ProtocolDataParser and ProtocolDataUpdate (FUN_10006d40 of the M991RGB-PRO's
// costura32.hidusb32.dll), each value followed by its check byte:
//   4c mode, 4e brightness, 50 speed, 52 enable: the DPI light (DPILed). The window offers off
//      (enable 0, the mode kept), 1 fixed (its 1..10 brightness steps: DPIIndexToBrightness) and
//      2 flicker (speed 1..5).
//   a0 mode R G B speed brightness CHK, a7 enable CHK: the light bar (LedBar). Modes 0..6 (the
//      language file's customComboBox_LEDMode values), 0 = off with enable 0; speed and
//      brightness 0..9; which of colour / speed / brightness a mode takes: ValueConvert.SetLEDMode.
// A field whose check fails reads as the driver's default (DPILed 2, 0x80, 3, 1; LedBar 1, white,
// 8, 9, 1). The bar is on the page of the packages with Config.ini [Device1] DisplayLight = 1,
// the DPI light on those whose SensorUI's third value is not 0 (or that have none).

pub(crate) const fn led_mode(hw: u8, name: &'static str, color: bool, speed: bool, light: bool) -> crate::kbd::LedOpt {
    crate::kbd::LedOpt { hw, name, speed, light, color, random: false, rgb: false }
}

pub static BAR: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        led_mode(0, "Off", false, false, false),
        led_mode(1, "Rainbow Moving", false, true, true),
        led_mode(2, "Single color", true, true, true),
        led_mode(3, "Rainbow Fixed", true, false, true),
        led_mode(4, "Neon", false, true, true),
        led_mode(5, "Rainbow Flicker", false, true, true),
        led_mode(6, "Colorful Fixed", false, false, true),
    ],
    light: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    speed: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
};

pub static DPI_LIGHT: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[led_mode(0, "Off", false, false, false), led_mode(1, "Fixed light", false, false, true), led_mode(2, "Flicker", false, true, false)],
    light: &[16, 30, 60, 90, 128, 150, 180, 210, 230, 255],
    speed: &[1, 2, 3, 4, 5],
};

/// The mice whose window has the light bar: "Mouse Drive Beta" with Config.ini DisplayLight = 1,
/// the Qt drivers with [Drive1] MouseLight = 1 (FUN_0042f350 of the M913-WL's shows the
/// MouseLight frame by it; the same HIDUsb.dll ProtocolDataUpdate writes it).
pub const BAR_KEYS: &[&str] = &[
    "m612rgb-pro", "m693-rgb", "m719-wl", "m810rgb-max", "m816-pro", "m816-std", "m914p-rgb-ks", "m991rgb-pro",
    "m729-wl", "m732-wl", "m733-ult", "m913-wl", "m913w-wl", "m921-wl",
];

/// The mice whose window shows the DPI light's effects: "Mouse Drive Beta" by SensorUI, the Qt
/// drivers whose Config.ini sets its default (LightMode).
pub const DPI_LIGHT_KEYS: &[&str] = &[
    "m729-wl", "m732-wl", "m733-ult", "m734wb-wl", "m913-wl", "m913w-wl", "m919-ult", "m919ob-ult", "m919w-ult", "m921-wl", "m990-wl",
    "m612rgb-pro", "m693-rgb", "m719-wl", "m810rgb-max", "m815-pro", "m815-std", "m816-std", "m817ak-pro-std", "m818-pro",
    "m913-max", "m914p-rgb-ks", "m916-pro-1k", "m916-std-1k", "m918-pro", "m991rgb-pro", "m997-pr0-1k", "m997-ult", "m998-std-1k",
];

const BAR_AT: usize = 0xa0;
const DPI_LIGHT_AT: usize = 0x4c;

// The old OemDrv builds (Proto::CompxFeature with Lowerdev.dll; FUN_0040acc0 "Set LED" of
// 670711b3) write their lighting without reading it (defaults: Cfg [OPT] MainRGB / LogoRGB /
// DpiRGB), each field with its check byte, the effect being the combo's value (FUN_00411c60..):
//   a0 HW R G B SPEED BRIGHT CHK (7 bytes, Cfg ShowMainEffect): effects 1 Steady, 2 Respiration,
//      3 Streaming = hw 2 / 1 / 0; 0 Off = the 7 bytes read back with hw 4. Steps 1..10 through
//      DAT_005cb237 (DAT_005cb22b for Streaming) and DAT_005cb243.
//   54 R G B CHK EFFECT CHK BRIGHT CHK (ShowLogoEffect): 1 Steady, 2 Respiration, 3 Neon;
//      2 and 3 then write 5c SPEED CHK (speed 1..5); 0 Off writes 58 `00 55`. Brightness
//      steps through DAT_005cb21f.
//   4c EFFECT CHK BRIGHT CHK SPEED CHK (ShowDpiEffect): 1 Steady, 2 Respiration; 0 Off writes
//      `00 55 00 00 00 00`. Brightness steps through DAT_005ca40b.
// Which settings each effect shows: LedOpt / LogoLedOpt defaults (FUN_00412670 / FUN_00412760)
// and FUN_00405540; the logo's Neon shows none, its speed is offered here as the driver sends it.
const OLD_SPEED: [u8; 10] = [0xff, 0xe6, 0xd2, 0xbe, 0xaa, 0x96, 0x82, 0x6e, 0x46, 0x28];
const OLD_STREAM_SPEED: [u8; 10] = [0x2d, 0x28, 0x23, 0x1e, 0x19, 0x13, 0x0f, 0x0a, 0x05, 0x03];

pub static OLD_MAIN: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        led_mode(1, "Steady", true, false, true),
        led_mode(2, "Respiration", true, true, true),
        led_mode(3, "Streaming", false, true, true),
        led_mode(0, "OFF", false, false, false),
    ],
    light: &[0x19, 0x32, 0x4b, 0x64, 0x7d, 0x96, 0xaf, 0xc8, 0xe1, 0xff],
    speed: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
};

pub static OLD_LOGO: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        led_mode(1, "Steady", true, false, true),
        led_mode(2, "Respiration", true, true, false),
        led_mode(3, "Neon", false, true, false),
        led_mode(0, "OFF", false, false, false),
    ],
    light: &[0x01, 0x1e, 0x3c, 0x5a, 0x80, 0x96, 0xb4, 0xd2, 0xe6, 0xff],
    speed: &[1, 2, 3, 4, 5],
};

pub static OLD_DPI: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[led_mode(1, "Steady", false, false, true), led_mode(2, "Respiration", false, true, false), led_mode(0, "OFF", false, false, false)],
    light: &[0x01, 0x1e, 0x3c, 0x5a, 0x80, 0x96, 0xb4, 0xd2, 0xe6, 0xff],
    speed: &[1, 2, 3, 4, 5],
};

// The DEV_n builds (43d56b1f, bede2dce, 6124669c; same FUN_00410fxx "Set LED" writes) keep the
// layout with seven main effects (FUN_004184d8 list, hidden by [DEV_n] LedMask): 1 Steady,
// 2 Breathing, 3 Streaming, 4 Neon, 5 Single color flow, 6 Colorful breathing = hw 2 / 1 / 0 /
// 3 / 5 / 7, 0 OFF = hw 4 over what is read back; speed / brightness steps through
// DAT_005dd59b / DAT_005dd5a7 (DAT_005dd58f / DAT_005dd583 for Streaming). DPI as above with
// DAT_005dd577. Shown by [DEV_n] ShowMainEffect (DEV +0x61c, default 1), ShowDpiLED (+0x618, 1);
// ShowLogoEffect (0) is set by none. Effect settings: [OPT] LedOpt1..7 (the built-in defaults).
const DEV_SPEED: [u8; 10] = OLD_SPEED;
const DEV_BRIGHT: [u8; 10] = [0x2d, 0x32, 0x4b, 0x64, 0x7d, 0x96, 0xaf, 0xc8, 0xe1, 0xff];
const DEV_STREAM_SPEED: [u8; 10] = [0x0a, 0x09, 0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01];
const DEV_STREAM_BRIGHT: [u8; 10] = [0x48, 0x5c, 0x70, 0x84, 0x98, 0xac, 0xc0, 0xd4, 0xe8, 0xfc];

pub static DEV_MAIN: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[
        led_mode(1, "Steady", true, false, true),
        led_mode(2, "Breathing", true, true, true),
        led_mode(3, "Streaming", false, true, true),
        led_mode(4, "Neon", false, true, true),
        led_mode(5, "Single color flow", true, true, true),
        led_mode(6, "Colorful breathing", false, true, true),
        led_mode(0, "OFF", false, false, false),
    ],
    light: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
    speed: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
};

pub static DEV_DPI: crate::models::MouseLight = crate::models::MouseLight {
    modes: &[led_mode(1, "Steady", false, false, true), led_mode(2, "Breathing", false, true, false), led_mode(0, "OFF", false, false, false)],
    light: &[0x10, 0x1e, 0x3c, 0x5a, 0x80, 0x96, 0xb4, 0xd2, 0xe6, 0xff],
    speed: &[1, 2, 3, 4, 5],
};

/// The DEV_n entries showing the main effect / the DPI effect (the M656's build, 2bb2937b,
/// writes its lighting another way: not here).
pub const DEV_MAIN_KEYS: &[&str] = &["m693-rgb-b", "m806rgb-pro", "m914"];
pub const DEV_DPI_KEYS: &[&str] = &["m693-rgb-b", "m806rgb-pro", "m914", "m917-pro-b", "m994", "m995-pro"];

/// The old builds' packages showing the main / logo / DPI effect (Cfg ShowMainEffect,
/// ShowLogoEffect, ShowDpiEffect, each 1 when absent). The M801P-RGB shows main and logo: its
/// logo takes the second light's place (it has no DPI effect).
pub const OLD_MAIN_KEYS: &[&str] = &["m686-rgb", "m719rgb-pro", "m801p-rgb", "m808-ks", "m810rgb-pro", "m901p-ks", "m915rgb-wl"];
pub const OLD_LOGO_KEYS: &[&str] = &["m913"];
pub const OLD_MAIN_LOGO_KEYS: &[&str] = &["m801p-rgb"];
pub const OLD_DPI_KEYS: &[&str] = &["m686-rgb", "m719rgb-pro", "m808-ks", "m810rgb-pro"];

/// The old builds' writes for the window's lighting (nothing read: the image keeps the rest).
fn old_lights_from_profile(model: &Model, p: &crate::model::Profile, f: &mut [u8]) {
    let (bar, dpi) = model.mouse_lights();
    let rgb = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8];
    let step = |t: &[u8], i: u8| t.get(i as usize).or(t.last()).copied().unwrap_or(0);
    let logo = |f: &mut [u8], ml: &crate::models::MouseLight, m: &crate::kbd::LedOpt, l: &crate::model::LightMode| {
        if m.hw == 0 {
            f[0x58..0x5a].copy_from_slice(&[0, 0x55]);
        } else {
            let (c, v) = (rgb(l.color), step(ml.light, l.brightness));
            f[0x54..0x5c].copy_from_slice(&[c[0], c[1], c[2], chk(&c), m.hw, chk(&[m.hw]), v, chk(&[v])]);
            if m.hw != 1 {
                let s = step(ml.speed, l.speed);
                f[0x5c..0x5e].copy_from_slice(&[s, chk(&[s])]);
            }
        }
    };
    if let Some((ml, m)) = bar.and_then(|ml| ml.modes.get(p.light_mode).map(|m| (ml, m))) {
        let l = p.lights.get(p.light_mode).cloned().unwrap_or(crate::model::LightMode { color: 0, brightness: 0, speed: 0 });
        if std::ptr::eq(ml, &DEV_MAIN) {
            let mut b = [0u8; 6];
            b.copy_from_slice(&f[BAR_AT..BAR_AT + 6]);
            if m.hw == 0 {
                b[0] = 4;
            } else {
                let (speed, bright) = if m.hw == 3 { (&DEV_STREAM_SPEED, &DEV_STREAM_BRIGHT) } else { (&DEV_SPEED, &DEV_BRIGHT) };
                b = [[0, 2, 1, 0, 3, 5, 7][m.hw as usize], 0, 0, 0, step(speed, l.speed), step(bright, l.brightness)];
                b[1..4].copy_from_slice(&rgb(l.color));
            }
            f[BAR_AT..BAR_AT + 6].copy_from_slice(&b);
            f[BAR_AT + 6] = chk(&b);
        } else if std::ptr::eq(ml, &OLD_MAIN) {
            let mut b = [0u8; 6];
            b.copy_from_slice(&f[BAR_AT..BAR_AT + 6]);
            if m.hw == 0 {
                b[0] = 4;
            } else {
                let speed = if m.hw == 3 { &OLD_STREAM_SPEED } else { &OLD_SPEED };
                b = [[0, 2, 1, 0][m.hw as usize], 0, 0, 0, step(speed, l.speed), step(ml.light, l.brightness)];
                b[1..4].copy_from_slice(&rgb(l.color));
            }
            f[BAR_AT..BAR_AT + 6].copy_from_slice(&b);
            f[BAR_AT + 6] = chk(&b);
        } else {
            logo(f, ml, m, &l);
        }
    }
    if let Some((ml, m, l)) = dpi.and_then(|ml| ml.modes.get(p.dpi_light.0).map(|m| (ml, m, &p.dpi_light.1))) {
        if std::ptr::eq(ml, &OLD_LOGO) {
            return logo(f, ml, m, l);
        }
        let b = if m.hw == 0 {
            [0, 0x55, 0, 0, 0, 0]
        } else {
            let (v, s) = (step(ml.light, l.brightness), step(ml.speed, l.speed));
            [m.hw, chk(&[m.hw]), v, chk(&[v]), s, chk(&[s])]
        };
        f[DPI_LIGHT_AT..DPI_LIGHT_AT + 6].copy_from_slice(&b);
    }
}

/// Bytes `at..at + n` of the image when their check byte holds, else `default`.
fn field_or(f: &[u8], at: usize, default: &[u8]) -> Vec<u8> {
    let n = default.len();
    match f.get(at..=at + n) {
        Some(b) if chk(&b[..n]) == b[n] => b[..n].to_vec(),
        _ => default.to_vec(),
    }
}

/// The light bar as the driver reads it: (mode, R, G, B, speed, brightness), enable.
fn bar_of(f: &[u8]) -> ([u8; 6], u8) {
    let b = field_or(f, BAR_AT, &[1, 0xff, 0xff, 0xff, 8, 9]);
    (b[..].try_into().unwrap(), field_or(f, BAR_AT + 7, &[1])[0])
}

/// The DPI light as the driver reads it: mode, brightness, speed, enable.
fn dpi_light_of(f: &[u8]) -> [u8; 4] {
    let v = |i: usize, d: u8| field_or(f, DPI_LIGHT_AT + 2 * i, &[d])[0];
    [v(0, 2), v(1, 0x80), v(2, 3), v(3, 1)]
}

pub(crate) fn place(t: &[u8], v: u8) -> u8 {
    t.iter().position(|&x| x == v).unwrap_or(t.len()) as u8
}

/// The window's lighting from the flash image (each mode shows the one setting the mouse holds).
pub fn lights_to_profile(model: &Model, f: &[u8], p: &mut crate::model::Profile) {
    if model.proto == crate::models::Proto::CompxFeature {
        return;
    }
    let (bar, dpi) = model.mouse_lights();
    p.lights_known |= bar.is_some() || dpi.is_some();
    if let Some(ml) = bar {
        let (b, enable) = bar_of(f);
        let hw = if enable == 0 { 0 } else { b[0] };
        if let Some(i) = ml.modes.iter().position(|m| m.hw == hw) {
            p.light_mode = i;
            let color = (b[1] as u32) << 16 | (b[2] as u32) << 8 | b[3] as u32;
            let l = crate::model::LightMode { color, brightness: place(ml.light, b[5]), speed: place(ml.speed, b[4]) };
            p.lights.resize(p.lights.len().max(ml.modes.len()), l.clone());
            for x in p.lights.iter_mut().take(ml.modes.len()) {
                *x = l.clone();
            }
        }
    }
    if let Some(ml) = dpi {
        let d = dpi_light_of(f);
        let hw = if d[3] == 0 { 0 } else { d[0] };
        if let Some(i) = ml.modes.iter().position(|m| m.hw == hw) {
            p.dpi_light = (i, crate::model::LightMode { color: 0, brightness: place(ml.light, d[1]), speed: place(ml.speed, d[2]) });
        }
    }
}

/// The window's lighting put into the flash image the way ProtocolDataUpdate does it: a value
/// the mode does not take, or a step past the table, stays as the mouse holds it, and nothing
/// changes when the window shows what the mouse already does.
pub fn lights_from_profile(model: &Model, p: &crate::model::Profile, f: &mut Vec<u8>) {
    if f.len() < FLASH || !p.lights_known {
        return;
    }
    if model.proto == crate::models::Proto::CompxFeature {
        return old_lights_from_profile(model, p, f);
    }
    // like the driver, against what it read (a field it could not read counts as its default)
    let put = |f: &mut Vec<u8>, at: usize, v: &[u8], was: &[u8]| {
        if v != was {
            f[at..at + v.len()].copy_from_slice(v);
            f[at + v.len()] = chk(v);
        }
    };
    let (bar, dpi) = model.mouse_lights();
    if let Some(m) = bar.and_then(|ml| ml.modes.get(p.light_mode).map(|m| (ml, m))) {
        let (ml, m) = m;
        let (was, on) = bar_of(f);
        let mut b = was;
        let l = p.lights.get(p.light_mode).cloned().unwrap_or(crate::model::LightMode { color: 0, brightness: 0, speed: 0 });
        // off and already off: the mode byte stays
        if m.hw != 0 || on != 0 {
            b[0] = m.hw;
        }
        if m.color {
            b[1..4].copy_from_slice(&[(l.color >> 16) as u8, (l.color >> 8) as u8, l.color as u8]);
        }
        if let (true, Some(&s)) = (m.speed, ml.speed.get(l.speed as usize)) {
            b[4] = s;
        }
        if let (true, Some(&v)) = (m.light, ml.light.get(l.brightness as usize)) {
            b[5] = v;
        }
        put(f, BAR_AT, &b, &was);
        put(f, BAR_AT + 7, &[(m.hw != 0) as u8], &[on]);
    }
    if let Some((ml, (i, l))) = dpi.map(|ml| (ml, &p.dpi_light)) {
        let Some(m) = ml.modes.get(*i) else { return };
        let d = dpi_light_of(f);
        // off keeps the mode the light had (customComboBox_DPIEffect: index 0 = enable 0)
        let mode = if m.hw == 0 { d[0] } else { m.hw };
        let bright = ml.light.get(l.brightness as usize).filter(|_| m.light).copied().unwrap_or(d[1]);
        let speed = ml.speed.get(l.speed as usize).filter(|_| m.speed).copied().unwrap_or(d[2]);
        for (k, v) in [mode, bright, speed, (m.hw != 0) as u8].into_iter().enumerate() {
            put(f, DPI_LIGHT_AT + 2 * k, &[v], &[d[k]]);
        }
    }
}

/// What reading the profile back should give (enabled stages move to the front).
fn encode_back(model: &Model, p: &DeviceProfile) -> DeviceProfile {
    let (f, shortcuts) = encode(model, p);
    let mut s = vec![Vec::new(); 16];
    for (addr, b) in shortcuts {
        s[((addr - SHORTCUT) / 0x20) as usize] = b;
    }
    decode(model, &f, &s)
}

// ------------------------------------------------------------------ macros
//
// Read out of HIDUsb.dll (ProtocolDataParser / ProtocolDataUpdate / MacroKeyToBuffer) and the
// .NET "Mouse Drive Beta.exe" (DriverLib.MacroKey, MacroKeyDriver, CustomKeyFunction):
//   0x300 + 0x180 * k   the macro of button k:
//     00  name length (at most 30)     01..  the name, 0xff past it
//     1f  number of actions N (at most 70)
//     20 + 5i  action i: state << 6 | type (KeyDown 0x80, KeyUp 0x40), value lo, value hi,
//              delay hi, delay lo (the delay after the action, ms)
//     20 + 5N  check byte over 1f..20+5N, 0x55 - their sum
//   type (HID_CODE_TYPE): 0 modifier (value = its bit), 1 key (usage), 2 media, 4 mouse button
//   button: 06 k cycles; cycles 1-250 = that many times, 253 until the button is pressed again,
//   254 while it is held, 255 until any key is pressed.

/// Where button 0's macro starts, and how far apart the buttons' are.
pub const MACRO_AT: u16 = 0x300;
pub const MACRO_STRIDE: u16 = 0x180;
/// Most actions a macro holds (`MacroKey.context`), and longest name (`MacroKey.name`).
pub const MACRO_ACTS: usize = 70;
pub const MACRO_NAME: usize = 30;

/// One action of a CompX macro (`DriverLib.MacroContext`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CxAct {
    /// 0 down, 1 up, 2 neither
    pub state: u8,
    pub kind: u8,
    pub value: u16,
    pub delay: u32,
}

/// The bytes MacroKeyToBuffer makes of a macro, as ProtocolDataUpdate writes them.
pub fn macro_buffer(name: &[u8], acts: &[CxAct]) -> Vec<u8> {
    let name = &name[..name.len().min(MACRO_NAME)];
    let end = 0x20 + 5 * acts.len();
    let mut b = vec![0xffu8; end + 1];
    b[0] = name.len() as u8;
    b[1..1 + name.len()].copy_from_slice(name);
    b[0x1f] = acts.len() as u8;
    for (i, a) in acts.iter().enumerate() {
        let st = match a.state {
            0 => 0x80,
            1 => 0x40,
            _ => 0,
        };
        b[0x20 + 5 * i..0x25 + 5 * i].copy_from_slice(&[
            a.kind & 0xf | st,
            a.value as u8,
            (a.value >> 8) as u8,
            (a.delay >> 8) as u8,
            a.delay as u8,
        ]);
    }
    b[end] = chk(&b[0x1f..end]);
    b
}

/// A macro read back (BufferToMacroKey), or nothing when its count or check byte is off.
pub fn macro_unbuffer(b: &[u8]) -> Option<(Vec<u8>, Vec<CxAct>)> {
    let n = *b.get(0x1f)? as usize;
    let end = 0x20 + 5 * n;
    if !(2..=MACRO_ACTS).contains(&n) || b.len() <= end || b[end] != chk(&b[0x1f..end]) {
        return None;
    }
    let nl = (b[0] as usize).min(MACRO_NAME);
    let acts = b[0x20..end]
        .chunks(5)
        .map(|a| CxAct {
            state: match a[0] & 0xc0 {
                0x80 => 0,
                0x40 => 1,
                _ => 2,
            },
            kind: a[0] & 0xf,
            value: u16::from_le_bytes([a[1], a[2]]),
            delay: (a[3] as u32) << 8 | a[4] as u32,
        })
        .collect();
    Some((b[1..1 + nl].to_vec(), acts))
}

/// Mouse buttons by the macro editor's name, and the bit the mouse holds for each.
const MAC_BUTTONS: [(&str, u16); 5] =
    [("Mouse Left", 1), ("Mouse Right", 2), ("Mouse Middle", 4), ("Mouse Back", 8), ("Mouse Forward", 0x10)];

/// The window's macro as CompX actions, the way MacroKeyDriver.AddMacroKey builds them: a delay
/// belongs to the action before it, clamped to 65535 as the driver's editor clamps it.
pub fn macro_acts(m: &crate::model::Macro) -> Option<Vec<CxAct>> {
    use crate::model::Action;
    let mut v: Vec<CxAct> = Vec::new();
    for s in &m.steps {
        let state = match s.action {
            Action::Delay => {
                if let Some(a) = v.last_mut() {
                    a.delay = (a.delay + s.ms).min(0xffff);
                }
                continue;
            }
            Action::Down => 0,
            Action::Up => 1,
        };
        let (kind, value) = match MAC_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, bit)) => (4, bit),
            None => match crate::device::key_usage(&s.key)? {
                u @ 0xe0..=0xe7 => (0, 1 << (u - 0xe0)),
                0 => return None,
                u => (1, u as u16),
            },
        };
        v.push(CxAct { state, kind, value, delay: 0 });
    }
    (v.len() <= MACRO_ACTS).then_some(v)
}

/// The steps of the window's macro editor for CompX actions, the inverse of `macro_acts`.
pub fn macro_steps(acts: &[CxAct]) -> Vec<crate::model::MacroStep> {
    use crate::model::{Action, MacroStep};
    let mut v = Vec::new();
    for a in acts {
        let key = match a.kind {
            0 if a.value.count_ones() == 1 && a.value < 0x100 => crate::device::usage_key(0xe0 + a.value.trailing_zeros() as u8),
            1 => crate::device::usage_key(a.value as u8),
            4 => MAC_BUTTONS.iter().find(|b| b.1 == a.value).map_or_else(|| format!("Mouse {:#x}", a.value), |b| b.0.into()),
            k => format!("action {k} {:#06x}", a.value),
        };
        let action = match a.state {
            0 => Action::Down,
            _ => Action::Up,
        };
        v.push(MacroStep { action, key, ms: 0 });
        if a.delay > 0 {
            v.push(MacroStep { action: Action::Delay, key: String::new(), ms: a.delay });
        }
    }
    v
}

/// The macros a mouse holds, by the button index they sit at: name, steps, play mode.
pub fn macros_held(cfg: &DeviceConfig) -> Vec<(u8, crate::model::Macro)> {
    use crate::model::{Macro, PlayMode};
    let mut v = Vec::new();
    for (at, bytes) in &cfg.blocks {
        let Some((name, acts)) = macro_unbuffer(bytes) else { continue };
        let k = ((at - MACRO_AT) / MACRO_STRIDE) as u8;
        let mut m = Macro::new(&String::from_utf8_lossy(&name));
        m.steps = macro_steps(&acts);
        if let Some(b) = cfg.profiles.first().and_then(|p| p.buttons.iter().find(|b| b[0] == 6 && b[1] == k)) {
            (m.mode, m.loops) = match b[2] {
                253 | 255 => (PlayMode::Toggle, 1),
                254 => (PlayMode::WhileHeld, 1),
                n => (PlayMode::Loop, n.max(1) as u32),
            };
        }
        v.push((k, m));
    }
    v
}

/// The key function of button `i` of `model` bound to `m` (CustomKeyFunction: type 6, the
/// button's own index, the cycle count), or nothing when the macro cannot be held.
pub fn macro_key(model: &Model, i: usize, m: &crate::model::Macro) -> Option<[u8; 4]> {
    use crate::model::PlayMode;
    let k = u8::try_from(model.buttons.get(i)?.off).ok().filter(|&k| k < 16)?;
    macro_acts(m)?;
    let cycles = match m.mode {
        PlayMode::Loop => m.loops.clamp(1, 250) as u8,
        PlayMode::Toggle => 253,
        PlayMode::WhileHeld => 254,
    };
    Some([6, k, cycles, 0])
}

/// Where button `i`'s macro goes and the bytes it is, for `DeviceConfig::blocks`.
pub fn macro_block(model: &Model, i: usize, m: &crate::model::Macro) -> Option<(u16, Vec<u8>)> {
    let k = model.buttons.get(i)?.off.min(16);
    if k >= 16 {
        return None;
    }
    let acts = macro_acts(m)?;
    Some((MACRO_AT + MACRO_STRIDE * k, macro_buffer(m.name.as_bytes(), &acts)))
}

// ------------------------------------------------------------------ buttons
//
// [type, param1, param2, 1 = shortcut decoded], KEY_CLASS (DriverLib, mdb):
//   1 mouse button (01 left 02 right 04 middle 08 back 10 forward)
//   2 DPI (1 cycle, 2 +, 3 -)        5 shortcut        0 disabled

pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    Some(match f {
        Func::Click => [1, 0x01, 0, 0],
        Func::Menu => [1, 0x02, 0, 0],
        Func::Middle => [1, 0x04, 0, 0],
        Func::Back => [1, 0x08, 0, 0],
        Func::Forward => [1, 0x10, 0, 0],
        Func::Dpi(1) => [2, 1, 0, 0],
        Func::Dpi(2) => [2, 2, 0, 0],
        Func::Dpi(3) => [2, 3, 0, 0],
        Func::Key(k) => [5, 0, crate::device::key_usage(k)?, 1],
        Func::Combo(spec) => {
            let parts: Vec<&str> = spec.split('+').collect();
            let (key, mods) = parts.split_last()?;
            let mut mask = 0;
            for m in mods {
                mask |= crate::device::combo_mask(m)?;
            }
            [5, mask, crate::device::key_usage(key)?, 1]
        }
        Func::Disabled => [0, 0, 0, 0],
        Func::Raw(b) => *b,
        _ => return None,
    })
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    Some(match b {
        [1, 0x01, ..] => Func::Click,
        [1, 0x02, ..] => Func::Menu,
        [1, 0x04, ..] => Func::Middle,
        [1, 0x08, ..] => Func::Back,
        [1, 0x10, ..] => Func::Forward,
        [2, 1, ..] => Func::Dpi(1),
        [2, 2, ..] => Func::Dpi(2),
        [2, 3, ..] => Func::Dpi(3),
        [5, 0, k, 1] => Func::Key(crate::device::usage_key(k)),
        [5, mask, k, 1] => {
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
        [0, 0, 0, 0] => Func::Disabled,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {

    include!("compx_driver_macros.in");

    /// The light bar (a0..a8) and DPI light (4c..53) as ProtocolDataParser reads them and
    /// ProtocolDataUpdate writes them: each value with its check byte, nothing written when the
    /// window shows what the mouse holds.
    #[test]
    fn every_compx_light_key_is_a_compx_mouse() {
        for k in BAR_KEYS.iter().chain(DPI_LIGHT_KEYS) {
            let m = crate::models::by_key(k).unwrap_or_else(|| panic!("{k}"));
            assert_eq!(m.proto, crate::models::Proto::Compx, "{k}");
        }
    }

    /// FUN_0040acc0 of the old builds: the main, logo and DPI writes with their check bytes.
    #[test]
    fn old_builds_write_their_lights() {
        for k in OLD_MAIN_KEYS.iter().chain(OLD_LOGO_KEYS).chain(OLD_DPI_KEYS).chain(DEV_MAIN_KEYS).chain(DEV_DPI_KEYS) {
            let m = crate::models::by_key(k).unwrap_or_else(|| panic!("{k}"));
            assert_eq!(m.proto, crate::models::Proto::CompxFeature, "{k}");
        }
        let m = crate::models::by_key("m808-ks").unwrap();
        let mut p = crate::model::Profile::default();
        p.lights_known = true;
        p.light_mode = 1;
        p.lights = vec![crate::model::LightMode { color: 0x102030, brightness: 9, speed: 5 }; 4];
        p.dpi_light = (1, crate::model::LightMode { color: 0, brightness: 0, speed: 2 });
        let mut f = vec![0u8; FLASH];
        lights_from_profile(m, &p, &mut f);
        let main = [1, 0x10, 0x20, 0x30, 0x96, 0xff];
        assert_eq!(f[0xa0..0xa7], [&main[..], &[chk(&main)]].concat()[..]);
        assert_eq!(f[0x4c..0x52], [2, 0x53, 1, 0x54, 3, 0x52]);
        p.light_mode = 3;
        lights_from_profile(m, &p, &mut f);
        assert_eq!((f[0xa0], f[0xa1], f[0xa6]), (4, 0x10, chk(&[4, 0x10, 0x20, 0x30, 0x96, 0xff])));
        let m = crate::models::by_key("m913").unwrap();
        p.light_mode = 2;
        let mut f = vec![0u8; FLASH];
        lights_from_profile(m, &p, &mut f);
        assert_eq!(f[0x54..0x5e], [0x10, 0x20, 0x30, chk(&[0x10, 0x20, 0x30]), 3, 0x52, 0xff, 0x56, 5, 0x50]);
        assert_eq!(f[0x4c..0x52], [0; 6], "no DPI effect on the M913");
        // M801P-RGB: main at 0xa0, its logo from the second light (Respiration, colour 0x405060)
        let m = crate::models::by_key("m801p-rgb").unwrap();
        p.light_mode = 1;
        p.dpi_light = (1, crate::model::LightMode { color: 0x405060, brightness: 2, speed: 4 });
        let mut f = vec![0u8; FLASH];
        lights_from_profile(m, &p, &mut f);
        assert_eq!(f[0xa0], 1, "Respiration");
        assert_eq!(f[0x54..0x5e], [0x40, 0x50, 0x60, chk(&[0x40, 0x50, 0x60]), 2, chk(&[2]), 0x3c, chk(&[0x3c]), 5, chk(&[5])]);
        assert_eq!(f[0x4c..0x52], [0; 6], "no DPI effect on the M801P-RGB");
        // DEV_n: Streaming = hw 0 with its own tables, DPI brightness from 0x10
        let m = crate::models::by_key("m806rgb-pro").unwrap();
        p.light_mode = 2;
        p.dpi_light = (0, crate::model::LightMode { color: 0, brightness: 0, speed: 0 });
        let mut f = vec![0u8; FLASH];
        lights_from_profile(m, &p, &mut f);
        let main = [0, 0x10, 0x20, 0x30, 0x05, 0xfc];
        assert_eq!(f[0xa0..0xa7], [&main[..], &[chk(&main)]].concat()[..]);
        assert_eq!(f[0x4c..0x52], [1, 0x54, 0x10, 0x45, 1, 0x54]);
        assert_eq!(crate::models::by_key("m994").unwrap().mouse_lights().0.map(|l| l.modes.len()), None, "ShowMainEffect 0");
    }

    #[test]
    fn compx_lights_are_the_drivers_fields() {
        use crate::model::{LightMode, Profile};
        let m = crate::models::by_key("m991rgb-pro").unwrap();
        assert!(matches!(m.mouse_lights(), (Some(_), Some(_))));
        let mut f = vec![0u8; FLASH];
        let mut put = |at: usize, v: &[u8]| {
            f[at..at + v.len()].copy_from_slice(v);
            f[at + v.len()] = chk(v);
        };
        put(0xa0, &[2, 0x10, 0x20, 0x30, 4, 7]);
        put(0xa7, &[1]);
        for (k, v) in [1u8, 90, 3, 1].into_iter().enumerate() {
            put(0x4c + 2 * k, &[v]);
        }
        let mut p = Profile::default();
        let mut g = f.clone();
        lights_from_profile(m, &p, &mut g);
        assert_eq!(g, f, "a profile that never held these lights writes none");
        lights_to_profile(m, &f, &mut p);
        assert_eq!(p.light_mode, 2);
        assert_eq!(p.lights[2], LightMode { color: 0x102030, brightness: 7, speed: 4 });
        assert_eq!(p.dpi_light, (1, LightMode { color: 0, brightness: 3, speed: 2 }));
        lights_from_profile(m, &p, &mut g);
        assert_eq!(g, f, "nothing changed, nothing written");
        // Rainbow Fixed takes colour and brightness: the speed stays as the mouse has it
        p.light_mode = 3;
        p.lights[3] = LightMode { color: 0xff0000, brightness: 9, speed: 0 };
        p.dpi_light = (2, LightMode { color: 0, brightness: 0, speed: 4 });
        lights_from_profile(m, &p, &mut g);
        let want = [3, 0xff, 0, 0, 4, 9];
        assert_eq!(g[0xa0..0xa7], [&want[..], &[chk(&want)]].concat()[..]);
        assert_eq!(g[0xa7..0xa9], [1, chk(&[1])]);
        assert_eq!(g[0x4c..0x54], [2, chk(&[2]), 90, chk(&[90]), 5, chk(&[5]), 1, chk(&[1])]);
        // off: the bar's mode 0 and enable 0; the DPI light keeps its mode, enable 0
        p.light_mode = 0;
        p.dpi_light.0 = 0;
        lights_from_profile(m, &p, &mut g);
        assert_eq!((g[0xa0], g[0xa7], g[0x4c], g[0x52]), (0, 0, 2, 0));
        // a field whose check fails reads as the driver's default (LedBar 1, white, 8, 9)
        f[0xa6] ^= 1;
        lights_to_profile(m, &f, &mut p);
        assert_eq!((p.light_mode, p.lights[1].color, p.lights[1].brightness, p.lights[1].speed), (1, 0xffffff, 9, 8));
    }

    /// Every macro HIDUsb.dll's MacroKeyToBuffer made, made again here from the same input.
    #[test]
    fn the_macros_are_the_drivers_own() {
        for (i, &(name, acts, want)) in DRIVER_MACROS.iter().enumerate() {
            let acts: Vec<CxAct> = acts.iter().map(|&(state, kind, value, delay)| CxAct { state, kind, value, delay }).collect();
            assert_eq!(macro_buffer(name, &acts), want, "macro {i}");
            if acts.len() >= 2 {
                let (n, back) = macro_unbuffer(want).expect("a macro the driver made reads back");
                assert_eq!(n, name);
                // what the mouse keeps: the type's low nibble, 16 bits of delay
                let kept: Vec<CxAct> = acts
                    .iter()
                    .map(|a| CxAct { state: a.state.min(2), kind: a.kind & 0xf, delay: a.delay & 0xffff, ..*a })
                    .collect();
                assert_eq!(back.len(), kept.len());
                for (b, k) in back.iter().zip(&kept) {
                    assert_eq!((b.kind, b.value, b.delay), (k.kind, k.value, k.delay), "macro {i}");
                    assert_eq!(b.state, if k.state > 1 { 2 } else { k.state }, "macro {i}");
                }
            }
        }
        assert_eq!(DRIVER_MACROS.len(), 300);
    }

    /// A macro of the window goes to the mouse and comes back as the same steps, bound to its
    /// button with the cycle code the driver uses for its play mode.
    #[test]
    fn a_window_macro_survives_the_mouse() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Compx).unwrap();
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("Burst");
        m.steps = vec![
            st(Action::Down, "LCtrl", 0),
            st(Action::Down, "C", 0),
            st(Action::Delay, "", 20),
            st(Action::Up, "C", 0),
            st(Action::Up, "LCtrl", 0),
            st(Action::Delay, "", 70000),
            st(Action::Down, "Mouse Left", 0),
            st(Action::Up, "Mouse Left", 0),
        ];
        let acts = macro_acts(&m).unwrap();
        assert_eq!(acts[0], CxAct { state: 0, kind: 0, value: 1, delay: 0 });
        assert_eq!(acts[1].delay, 20, "a delay goes with the action before it");
        assert_eq!(acts[3].delay, 0xffff, "clamped as the driver's editor clamps it");
        let (at, b) = macro_block(model, 1, &m).unwrap();
        assert_eq!(at, MACRO_AT + MACRO_STRIDE * model.buttons[1].off);
        assert_eq!(&b[..6], &[5, b'B', b'u', b'r', b's', b't']);
        assert_eq!(b[6], 0xff, "the name area past the name is the driver's 0xff");
        assert_eq!(&b[0x20..0x25], &[0x80, 1, 0, 0, 0]);
        let (_, back) = macro_unbuffer(&b).unwrap();
        let mut want = m.steps.clone();
        want[5].ms = 0xffff;
        assert_eq!(macro_steps(&back), want);
        let k = model.buttons[1].off as u8;
        assert_eq!(macro_key(model, 1, &m), Some([6, k, 1, 0]));
        m.mode = PlayMode::WhileHeld;
        assert_eq!(macro_key(model, 1, &m), Some([6, k, 254, 0]));
        m.mode = PlayMode::Toggle;
        assert_eq!(macro_key(model, 1, &m), Some([6, k, 253, 0]));
        m.mode = PlayMode::Loop;
        m.loops = 999;
        assert_eq!(macro_key(model, 1, &m), Some([6, k, 250, 0]));
        m.steps.push(st(Action::Down, "Mouse Sideways", 0));
        assert_eq!(macro_key(model, 1, &m), None, "a macro the mouse cannot hold is not bound");
        let cfg = DeviceConfig {
            active: 0,
            profiles: vec![DeviceProfile { stage: 0, stages: [[0; 5]; 5], polling_ms: 1, buttons: vec![[6, k, 254, 0]], led: [0; 7], image: Vec::new() }],
            macros: Vec::new(),
            blocks: vec![(at, b)],
        };
        let held = macros_held(&cfg);
        assert_eq!(held.len(), 1);
        assert_eq!((held[0].0, held[0].1.name.as_str(), held[0].1.mode), (k, "Burst", PlayMode::WhileHeld));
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

    /// The two driver families do not agree on which command reads the settings and which
    /// writes them, and the registry tells them apart by whether the model carries a CID and
    /// MID. Getting this wrong is what kept the M656 of issue #9 silent: it was asked to read
    /// with 8, which is its neighbour family's read and nothing of its own.
    #[test]
    fn the_read_and_write_commands_follow_the_driver_family() {
        let dev_n = crate::models::by_key("m656").expect("m656 in the registry");
        assert_ne!(dev_n.bcd, (0, 0), "a DEV_n model carries its CID and MID");
        assert_eq!(eeprom(dev_n), (4, 3));

        let lowerdev = crate::models::by_key("m810rgb-pro").expect("m810rgb-pro in the registry");
        assert_eq!(lowerdev.bcd, (0, 0));
        assert_eq!(eeprom(lowerdev), (8, 7));

        // the write of a pair is never probed, so no pair's write may also be some pair's read
        for (_, w) in PAIRS {
            assert!(!PAIRS.iter().any(|p| p.0 == w), "a write code is never tried as a read");
        }
    }

    /// The M656 of issue #9 declares both reports of the exchange as fifteen bytes, so its
    /// command stops before the check byte and its answer carries nine data bytes, not ten.
    /// A mouse declaring the full length, and one whose descriptor cannot be read, keep the
    /// lengths every CompX mouse used before.
    #[test]
    fn the_packet_is_as_long_as_the_mouse_says_the_report_is() {
        // the M656 of issue #9 declares both reports as fifteen bytes: six of header, eight of
        // data, one check byte. Asking it for nine or ten was refused, which is what kept it
        // looking silent.
        let m656 = Sizes { out: 15, reply: 15 };
        assert_eq!(m656.data(), 8);

        // the full length every other CompX mouse uses, and what a mouse whose descriptor
        // cannot be read falls back to
        let full = Sizes { out: 17, reply: 17 };
        assert_eq!(full.data(), 10);
    }

    /// The two answers an M656 gave to `--compx-probe` (issue #9), byte for byte. Both carry
    /// the check byte the feature path was documented as going without, both echo the address
    /// and length asked for, and the second refuses a ten-byte read with 1 in the byte that is
    /// 0 on the one that worked.
    #[test]
    fn an_m656_answers_the_way_its_reports_are_laid_out() {
        let ok = [0x09, 0x01, 0x00, 0x00, 0x00, 0x08, 0x36, 0x79, 0xdd, 0x21, 0x03, 0x02, 0x00, 0x00, 0x91];
        let refused = [0x09, 0x08, 0x01, 0x00, 0x00, 0x0a, 0, 0, 0, 0, 0, 0, 0, 0, 0x39];

        for a in [&ok, &refused] {
            assert_eq!(a[14], chk(&a[..14]), "the answer closes with its own check byte");
        }
        assert_eq!(ok[2], 0, "the question it understood");
        assert_eq!(refused[2], 1, "ten data bytes asked of a report that holds eight");

        // CheckPsd carries the chip ids at data 4 and 5, and they name the M656 in the registry
        let (cid, mid) = (ok[6 + 4], ok[6 + 5]);
        assert_eq!((cid, mid), (3, 2));
        assert_eq!(crate::models::identify_psd(0x25a7, 0xfa68, cid, mid).map(|m| m.key), Some("m656"));
    }

    

    fn model() -> &'static Model {
        crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Compx).unwrap()
    }

    #[test]
    fn packets_match_hidusb() {
        // UsbServer_ReadFalshData(0, 10): 08 08 00 00 00 0a .. chk
        let p = packet(8, 0, &[], 10);
        assert_eq!(&p[..6], &[8, 8, 0, 0, 0, 10]);
        assert_eq!(p[16], 0x55u8.wrapping_sub(8 + 8 + 10));
        assert_eq!(chk(&[1]), 0x54);
    }

    #[test]
    fn flash_round_trips() {
        let m = model();
        let mut f = vec![0u8; FLASH];
        let mut put = |at: usize, v: &[u8]| {
            f[at..at + v.len()].copy_from_slice(v);
            f[at + v.len()] = chk(v);
        };
        put(0, &[2]);
        put(2, &[4]);
        put(4, &[1]);
        for i in 0..4 {
            put(0xc + 4 * i, &[15 + 16 * i as u8, 15 + 16 * i as u8, 0]);
        }
        put(0x60, &[1, 1, 0]);
        put(0x64, &[5, 0, 0]);
        let sc = shortcut_bytes(1, 0x04); // Ctrl+A
        let mut shortcuts = vec![Vec::new(); 16];
        shortcuts[1] = sc.clone();
        let p = decode(m, &f, &shortcuts);
        assert_eq!((p.stage, p.polling_ms), (1, 2));
        assert_eq!(p.stages[3], [1, 63, 0, 63, 0]);
        assert_eq!(p.stages[4][0], 0);
        assert_eq!(decode_func(p.buttons[0]), Some(Func::Click));
        assert_eq!(decode_func(p.buttons[1]), Some(Func::Combo("CTRL+A".into())));
        assert_eq!(sc, [4, 0x80, 1, 0, 0x81, 4, 0, 0x41, 4, 0, 0x40, 1, 0, chk(&sc[..13])]);
        // unchanged profile -> identical flash; disabling stage 1 moves the rest up
        assert_eq!(encode(m, &p).0, f);
        let mut q = p.clone();
        q.stages[0][0] = 0;
        let (g, _) = encode(m, &q);
        assert_eq!((g[2], g[4], g[0xc]), (3, 0, 31));
    }
}

/// Read-only: asks the mouse the same harmless question several different ways and prints every
/// input report that comes back, raw. Nothing here writes a setting; command 1 is the driver's
/// own CheckPsd challenge and command 8 reads the settings flash.
///
/// A mouse that answers none of the shapes the registry expects leaves nothing to go on but the
/// bytes themselves, and the reporter of an issue is the only one who can produce them (issue
/// #9: an M656 whose reports are both fifteen bytes long and which stays silent anyway).
pub fn probe(d: &Device) -> String {
    // these bytes only mean "ask" to a CompX mouse. On another family the same packet is some
    // other command of that family's protocol, which could write, so it is never sent to one.
    let proto = d.found.model.proto;
    if !matches!(proto, crate::models::Proto::Compx | crate::models::Proto::CompxFeature) {
        return format!("{} speaks {proto:?}, not CompX, and this probe is only for CompX mice\n", d.found.model.name);
    }
    let mut s = format!("node: {}\n", d.path.display());
    match std::fs::read(d.found.hidraw_sys().join("device/report_descriptor")) {
        Ok(rd) => s += &format!("declares: {}\n\n", crate::hid::Desc::of(&rd).summary()),
        Err(e) => s += &format!("declares: report descriptor unreadable ({e})\n\n"),
    }

    // (what it is called, send as a feature report, report id, how many bytes go out)
    let ways: [(&str, bool, u8, usize); 6] = [
        ("feature report 8, 15 bytes (what 1.1.8 sends)", true, 8, 15),
        ("feature report 8, 16 bytes", true, 8, 16),
        ("feature report 8, 17 bytes (what 1.0.6 sent)", true, 8, 17),
        ("feature report 7, 8 bytes", true, 7, 8),
        ("feature report 7, 15 bytes", true, 7, 15),
        ("output report 8, 17 bytes (the wired path)", false, 8, 17),
    ];
    // command 1 is CheckPsd with the driver's own challenge; command 8 reads ten bytes of the
    // settings flash at zero. Both only ask.
    let rd = negotiate(d).0;
    let asks: [(&str, [u8; 17]); 2] = [
        ("CheckPsd", packet(1, 0, &[0x11, 0x22, 0x33, 0x44], 8)),
        ("read flash at 0", packet(rd, 0, &[], 10)),
    ];

    for (what, feature, id, size) in ways {
        for (name, base) in &asks {
            let mut p = *base;
            p[0] = id;
            if size < p.len() {
                // the check byte closes the packet wherever it ends
                p[size - 1] = chk(&p[..size - 1]);
            }
            let sent = &p[..size.min(p.len())];
            s += &format!("{what}, {name}\n  out: {}\n", hex(sent));

            // anything still queued belongs to the previous attempt
            while matches!(d.read_report(0), Ok(Some(_))) {}
            let r = match feature {
                true => d.set_feature(sent, sent.len()).map(|_| ()),
                false => d.write_report(sent).map(|_| ()),
            };
            if let Err(e) = r {
                s += &format!("  send failed: {e}\n\n");
                continue;
            }

            let t = std::time::Instant::now();
            let mut seen: Vec<Vec<u8>> = Vec::new();
            while t.elapsed() < std::time::Duration::from_millis(700) && seen.len() < 24 {
                match d.read_report(100) {
                    Ok(Some(b)) => seen.push(b),
                    Ok(None) => continue,
                    Err(e) => {
                        s += &format!("  read failed: {e}\n");
                        break;
                    }
                }
            }
            if seen.is_empty() {
                s += "  in: nothing\n\n";
                continue;
            }
            // movement reports would bury the answer, so each report id is shown once with a count
            let mut ids: Vec<u8> = seen.iter().filter_map(|b| b.first().copied()).collect();
            ids.sort_unstable();
            ids.dedup();
            for want in ids {
                let of_id: Vec<&Vec<u8>> = seen.iter().filter(|b| b.first() == Some(&want)).collect();
                s += &format!("  in: report {want} x{}, first {}\n", of_id.len(), hex(of_id[0]));
            }
            s += "\n";
        }
    }
    // the first thing reading the settings does is a flash read, and the length it asks for is
    // the one thing the six ways above never varied: they all asked for ten. A mouse that
    // refuses ten may still answer a shorter one (issue #9).
    let z = Sizes::of(d, true);
    s += &format!(
        "\nflash reads of every length, command {rd} on feature report 8 at {} bytes (this mouse carries {} of data)\n",
        z.out,
        z.data()
    );
    for len in 1..=10u8 {
        let mut p = packet(rd, 0, &[], len);
        if z.out < p.len() {
            p[z.out - 1] = chk(&p[..z.out - 1]);
        }
        let sent = &p[..z.out.min(p.len())];
        while matches!(d.read_report(0), Ok(Some(_))) {}
        if let Err(e) = d.set_feature(sent, sent.len()) {
            s += &format!("  len {len:>2}: send failed: {e}\n");
            continue;
        }
        let t = std::time::Instant::now();
        let mut got = None;
        while t.elapsed() < std::time::Duration::from_millis(500) && got.is_none() {
            match d.read_report(100) {
                Ok(Some(b)) if b.first() == Some(&9) => got = Some(b),
                Ok(_) => continue,
                Err(e) => {
                    s += &format!("  len {len:>2}: read failed: {e}\n");
                    break;
                }
            }
        }
        match got {
            Some(r) => {
                let status = r.get(2).copied().unwrap_or(0xff);
                let verdict = match status {
                    0 => "answered",
                    1 => "refused",
                    _ => "unknown",
                };
                s += &format!("  len {len:>2}: {verdict} (byte 2 = {status}), {}\n", hex(&r));
            }
            None => s += &format!("  len {len:>2}: nothing\n"),
        }
    }

    s += "\nNothing above wrote a setting to the mouse.\n";
    s
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}
