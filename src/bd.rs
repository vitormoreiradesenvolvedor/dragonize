//! BYDUI mice (DeviceDriver.exe + BYDUI.dll with its .pdb, USB 372e:1060 wired / 372e:105f
//! 2.4 GHz: M998-ULT; tools/re/fleet/NOTES.md "BYDUI family"). Interface usage page 0xff00,
//! usage 1; 64-byte feature report 3 both ways (DriverComm::SendFeatureReport / GetFeatureReport):
//!   03 CHK 50 LEN TAG CMD AT DATA..   CHK = sum of bytes 2..63, TAG = any byte the mouse echoes
//! The answer (GET feature) has the status in byte 2 (0 done, 1 failed, 2 busy) and, for reads,
//! the 10 bytes asked for from byte 6. Commands (DeviceMainDlg::Set* / Get*):
//!   4f  read 10 bytes: AT = page, keys 0..3, configuration 0x40 + n
//!   31 / 32  key block (10 + 10 + 4 bytes at AT 0, 10, 20; 4 bytes per key)
//!   36 / 37  configuration block (10 bytes at AT 0, 10, 20, 30; then byte 50 alone)
//! Configuration (m_config_data): 0 chip, 1 rate wired | 2.4 GHz << 4 (0..6 = 125..8000 Hz),
//! 2 (stage + 1) << 4 | stages, 3 lift-off, 4 debounce, 5 sensor flags, 8 sleep,
//! 11 + 2 i stage i (LE, cpi / 50 - 1, 8 stages), 27 + 3 i its colour.
//! Keys (GetMouseData): 01 b n 00 mouse button b (1 left, 2 right, 3 middle, 4 forward, 5 back,
//! 6 / 7 wheel; n = clicks), 05 v DPI (1 +, 2 -, 4 cycle), 00 mods k2 k1 keyboard (HID usages),
//! 02 00 hi lo consumer usage, 03 mode count n macro n, 00 00 00 00 disabled.
//! Macros (SetMouseKeyMacroData -> SetMouseMacroData) go first, as one image over a second
//! framing of the same report, `03 CHK 65 3a TAG DEV CMD TAG' LEN DATA..` (DEV 0 cable, 1 dongle).

use crate::device::{Device, DeviceConfig, DeviceProfile, MACRO_SLOT, MACRO_SLOTS};
use crate::model::Func;

const ID: u8 = 3;
const LEN: usize = 64;
const CFG: usize = 60;
/// Keys the driver writes (its default table: 5 buttons + the DPI button).
const KEYS: usize = 6;
const STAGES: usize = 5;

/// The report for `cmd` (TAG, CMD, AT, DATA), with its checksum.
pub fn packet(tag: u8, cmd: u8, at: u8, data: &[u8]) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[0] = ID;
    p[2] = 0x50;
    p[3] = data.len() as u8;
    p[4] = tag;
    p[5] = cmd;
    p[6] = at;
    p[7..7 + data.len()].copy_from_slice(data);
    p[1] = p[2..].iter().fold(0u8, |s, &b| s.wrapping_add(b));
    p
}

/// Sends one command and waits for the mouse to answer it (the driver: 3 tries, 5 polls each).
fn exchange(d: &Device, p: &[u8; LEN]) -> std::io::Result<Vec<u8>> {
    for _ in 0..3 {
        d.set_feature(p, LEN)?;
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            let r = d.get_feature(ID, LEN)?;
            if r[4] != p[4] {
                continue;
            }
            match r[2] {
                0 => return Ok(r),
                2 => continue,
                _ => break,
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(std::io::Error::other(format!("no answer to command {:02x} {:02x}", p[5], p[6])))
}

fn read(d: &Device, tag: u8, page: u8) -> std::io::Result<[u8; 10]> {
    let r = exchange(d, &packet(tag, 0x4f, page, &[]))?;
    Ok(r[6..16].try_into().unwrap())
}

pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    Some(match f {
        Func::Click => [1, 1, 1, 0],
        Func::Menu => [1, 2, 1, 0],
        Func::Middle => [1, 3, 1, 0],
        Func::Forward => [1, 4, 1, 0],
        Func::Back => [1, 5, 1, 0],
        Func::ScrollUp => [1, 6, 1, 0],
        Func::ScrollDown => [1, 7, 1, 0],
        Func::Dpi(1) => [5, 4, 0, 0],
        Func::Dpi(2) => [5, 1, 0, 0],
        Func::Dpi(3) => [5, 2, 0, 0],
        Func::Key(k) => [0, 0, 0, crate::device::key_usage(k)?],
        Func::Combo(spec) => {
            let parts: Vec<&str> = spec.split('+').collect();
            let (key, mods) = parts.split_last()?;
            let mut mask = 0;
            for m in mods {
                mask |= crate::device::combo_mask(m)?;
            }
            [0, mask, 0, crate::device::key_usage(key)?]
        }
        Func::Media(i) => {
            let u = *crate::du::MEDIA.get((*i as usize).checked_sub(1)?)?;
            [2, 0, (u >> 8) as u8, u as u8]
        }
        Func::Disabled => [0, 0, 0, 0],
        Func::Raw(b) => *b,
        _ => return None,
    })
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    Some(match b {
        [1, 1, 1, _] => Func::Click,
        [1, 2, ..] => Func::Menu,
        [1, 3, ..] => Func::Middle,
        [1, 4, ..] => Func::Forward,
        [1, 5, ..] => Func::Back,
        [1, 6, ..] => Func::ScrollUp,
        [1, 7, ..] => Func::ScrollDown,
        [5, 4, ..] => Func::Dpi(1),
        [5, 1, ..] => Func::Dpi(2),
        [5, 2, ..] => Func::Dpi(3),
        [0, 0, 0, 0] => Func::Disabled,
        [0, 0, 0, k] => Func::Key(crate::device::usage_key(k)),
        [0, mask, 0, k] if mask & 0xf0 == 0 => {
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
        [2, 0, hi, lo] => Func::Media(crate::du::MEDIA.iter().position(|&m| m == (lo as u16 | (hi as u16) << 8))? as u8 + 1),
        _ => return None,
    })
}

fn rate_ms(r: u8) -> u8 {
    [8, 4, 2, 1].get(r as usize).copied().unwrap_or(1)
}

/// The UI profile of configuration `cfg` and key bytes `keys`.
pub fn decode(model: &crate::models::Model, cfg: &[u8], keys: &[u8]) -> DeviceProfile {
    let n = ((cfg[2] & 0xf) as usize).clamp(1, STAGES);
    let mut stages = [[0u8; 5]; 5];
    for (i, s) in stages.iter_mut().enumerate() {
        let (lo, hi) = (cfg[11 + 2 * i], cfg[12 + 2 * i]);
        *s = [(i < n) as u8, lo, hi, lo, hi];
    }
    let buttons = (0..model.slot_count())
        .map(|i| {
            let k = model.slot(i).off as usize * 4;
            keys.get(k..k + 4).map(|b| b.try_into().unwrap()).unwrap_or([0; 4])
        })
        .collect();
    DeviceProfile {
        stage: ((cfg[2] >> 4) as usize).saturating_sub(1).min(n - 1) as u8,
        stages,
        polling_ms: rate_ms(cfg[1] & 7),
        buttons,
        led: [0; 7],
        image: cfg.to_vec(),
    }
}

/// The configuration and key bytes for `p` (`p.image` = the configuration read).
pub fn encode(model: &crate::models::Model, p: &DeviceProfile, keys: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut c = p.image.clone();
    c.resize(CFG, 0);
    if rate_ms(c[1] & 7) != p.polling_ms {
        let r = [8, 4, 2, 1].iter().position(|&m| m == p.polling_ms).unwrap_or(3) as u8;
        c[1] = r << 4 | r;
    }
    // the mouse cycles through the first N stages: enabled ones go first
    let on: Vec<usize> = (0..STAGES).filter(|&i| p.stages[i][0] != 0).collect();
    let on = if on.is_empty() { vec![p.stage as usize] } else { on };
    let cur = on.iter().position(|&i| i == p.stage as usize).unwrap_or(0);
    c[2] = ((cur + 1) << 4 | on.len()) as u8;
    for (j, &i) in on.iter().enumerate() {
        c[11 + 2 * j] = p.stages[i][1];
        c[12 + 2 * j] = p.stages[i][2];
    }
    let mut k = keys.to_vec();
    k.resize(4 * KEYS, 0);
    for (i, b) in p.buttons.iter().enumerate() {
        let o = model.slot(i).off as usize * 4;
        if o + 4 <= k.len() {
            k[o..o + 4].copy_from_slice(b);
        }
    }
    (c, k)
}

fn read_all(d: &Device) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    let mut cfg = Vec::new();
    for i in 0..6 {
        cfg.extend(read(d, 10 + i, 0x40 + i)?);
    }
    let mut keys = Vec::new();
    for i in 0..4 {
        keys.extend(read(d, 5 + i, i)?);
    }
    Ok((cfg, keys))
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    let (cfg, keys) = read_all(d)?;
    let p = decode(d.found.model, &cfg, &keys);
    // one configuration on the mouse: the UI's other four profiles stay local
    Ok(DeviceConfig { active: 0, profiles: vec![p; 5], macros: vec![[0u8; MACRO_SLOT]; MACRO_SLOTS], blocks: Vec::new() })
}

/// The commands that turn the mouse's (`cfg`, `keys`) into (`nc`, `nk`), in the driver's order
/// (SetMouseProfile).
pub fn packets(cfg: &[u8], keys: &[u8], nc: &[u8], nk: &[u8]) -> Vec<[u8; LEN]> {
    let mut out = Vec::new();
    if nk[..4 * KEYS] != keys[..4 * KEYS] {
        out.push(packet(0x80, 0x31, 0, &nk[0..10]));
        out.push(packet(0x81, 0x31, 10, &nk[10..20]));
        out.push(packet(0x82, 0x32, 20, &nk[20..24]));
    }
    if nc[..40] != cfg[..40] || nc[50] != cfg[50] {
        for i in 0..4u8 {
            let o = 10 * i as usize;
            out.push(packet(0x90 + i, 0x36, o as u8, &nc[o..o + 10]));
        }
        out.push(packet(0x96, 0x37, 50, &nc[50..51]));
    }
    out
}

pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    let new = &number_macros(new)?;
    if let Some((_, image)) = new.blocks.first().filter(|b| !current.blocks.contains(b)) {
        let pid = std::fs::read_to_string(d.found.usb.join("idProduct")).ok().and_then(|s| u16::from_str_radix(s.trim(), 16).ok());
        let dongle = pid != Some(model.pid);
        // DriverComm's m_delay_time / m_delay_time2: the wait around each answer and between
        // the image's reports, on the cable and on the dongle
        let ms = std::time::Duration::from_millis(if dongle { 50 } else { 30 });
        std::thread::sleep(std::time::Duration::from_millis(200));
        if dongle {
            start_fast(d, image.len() as u16)?;
        }
        for (wait, p) in macro_packets(image, dongle) {
            if wait {
                ask(d, &p, ms)?;
            } else {
                d.set_feature(&p, LEN)?;
                std::thread::sleep(ms);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let (cfg, keys) = read_all(d)?;
    let mut n = new.profiles[0].clone();
    n.image = cfg.clone();
    let (nc, nk) = encode(model, &n, &keys);
    for p in packets(&cfg, &keys, &nc, &nk) {
        exchange(d, &p)?;
    }
    let back = read_config(d)?;
    let (a, want) = (&back.profiles[0], decode(model, &nc, &nk));
    if (a.stage, a.polling_ms, &a.buttons, a.stages) != (want.stage, want.polling_ms, &want.buttons, want.stages) {
        return Err(std::io::Error::other("read-back differs from what was written"));
    }
    let mut back = back;
    back.blocks = new.blocks.clone();
    Ok(back)
}

// ------------------------------------------------------------------ macros
//
// The image (SetMouseMacroData): a directory of 4 bytes a macro (offset, size = 1 + 4 events,
// LE), then each macro: `06 'ABCDEF'` (the driver's placeholder name) and its events, 4 bytes
// each: flags, delay after it (big-endian; delays add up onto the event before them, a trailing
// one is dropped and the last event keeps 00 01), code. Flags: 00 / 80 key down / up (| 10 for
// the modifiers it lists: VK a0..a7, 5b, 5d), 20 / a0 mouse button down / up (bit: 1 left,
// 2 right, 4 middle, 8 back, 10 forward). Key codes = ProtocolData::GetFlashKeyCode (VK -> HID).
// At most 4000 bytes in all; the window records up to 990 events a macro (m_record_limit).
// Key byte 1 (GetMouseData): 1 play `count` times, 4 until released, 2 until any key is pressed
// (the window's "until the trigger key is pressed again" has no code: the driver writes it as
// play once, so the app's Toggle takes "until any key", which the trigger key ends too).

const MACRO: u8 = 3;
const IMAGE_MAX: usize = 4000;
pub const MACRO_EVENTS: usize = 990;

const MAC_BUTTONS: [(&str, u8); 5] =
    [("Mouse Left", 1), ("Mouse Right", 2), ("Mouse Middle", 4), ("Mouse Back", 8), ("Mouse Forward", 0x10)];

/// The usages GetFlashKeyCode gives a key.
fn recordable(u: u8) -> bool {
    matches!(u, 0x04..=0x65 | 0x68..=0x73 | 0x88..=0x8b | 0xaf | 0xe0..=0xe7 | 0xeb | 0xec)
}

/// The window's macro as the driver's events, or nothing when the mouse cannot hold it.
pub fn macro_events(m: &crate::model::Macro) -> Option<Vec<[u8; 4]>> {
    use crate::model::Action;
    let (mut v, mut wait): (Vec<[u8; 4]>, u32) = (Vec::new(), 0);
    for s in &m.steps {
        let up = match s.action {
            Action::Delay => {
                wait = wait.saturating_add(s.ms);
                continue;
            }
            Action::Down => 0,
            Action::Up => 0x80,
        };
        let (flags, code) = match MAC_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, bit)) => (0x20, bit),
            None => match crate::device::key_usage(&s.key).filter(|&u| recordable(u))? {
                // RWin (VK 5c) is not among the driver's modifiers
                u @ (0xe0..=0xe6 | 0x65) => (0x10, u),
                u => (0, u),
            },
        };
        if let Some(last) = v.last_mut() {
            let w = wait.min(0xffff) as u16;
            last[1..3].copy_from_slice(&w.to_be_bytes());
            wait = 0;
        }
        v.push([flags | up, 0, 1, code]);
    }
    (!v.is_empty() && v.len() <= MACRO_EVENTS).then_some(v)
}

/// The image of `macros`, in the order the keys number them.
pub fn macro_image(macros: &[Vec<[u8; 4]>]) -> Vec<u8> {
    let mut v = vec![0u8; 4 * macros.len()];
    for (i, m) in macros.iter().enumerate() {
        let (at, size) = (v.len() as u16, (1 + 4 * m.len()) as u16);
        v[4 * i..4 * i + 4].copy_from_slice(&[at as u8, (at >> 8) as u8, size as u8, (size >> 8) as u8]);
        v.extend_from_slice(b"\x06ABCDEF");
        v.extend(m.iter().flatten());
    }
    v
}

/// The `65 3a` report: TAG, DEV (m_dev_cmd: 0 the cable, 1 the dongle), CMD, TAG again (or the
/// driver's other byte), then LEN and the data.
fn fast(tag: u8, dev: u8, cmd: u8, tag2: u8, data: &[u8]) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[..9].copy_from_slice(&[ID, 0, 0x65, 0x3a, tag, dev, cmd, tag2, data.len() as u8]);
    p[9..9 + data.len()].copy_from_slice(data);
    p[1] = p[2..].iter().fold(0u8, |s, &b| s.wrapping_add(b));
    p
}

fn sum(block: &[u8]) -> [u8; 2] {
    (block.iter().map(|&b| b as u32).sum::<u32>() as u16).to_le_bytes()
}

/// `57 03 LEN(LE16)`: the image's size, which the cable is told in SetMacroConfigData and the
/// dongle in Start24GRFFastData.
fn size_report(dev: u8, len: u16) -> [u8; LEN] {
    fast(1, dev, 0x57, 1, &[0x57, 3, len as u8, (len >> 8) as u8, 0, 0])
}

/// Start24GRFFastData's two reports: `44` (TAG 0), then the image's size.
pub fn fast_start(len: u16) -> [[u8; LEN]; 2] {
    [fast(0, 1, 0x44, 0, &[0x44, 0, 0, 0, 0, 0, 0, 0, 0]), size_report(1, len)]
}

/// DriverComm::Start24GRFFastData (0x452210), which puts the dongle in its fast mode before a
/// macro image: 50 ms, `44` unanswered, 50 ms, the size (sent again 100 ms later when the write
/// fails, three times in all), then thirty reads of the report 50 ms apart, 50 ms, and thirty
/// more. The reads only feed the driver's log.
fn start_fast(d: &Device, len: u16) -> std::io::Result<()> {
    let ms = std::time::Duration::from_millis(50);
    let [hello, size] = fast_start(len);
    std::thread::sleep(ms);
    d.set_feature(&hello, LEN)?;
    std::thread::sleep(ms);
    let mut sent = d.set_feature(&size, LEN);
    for _ in 0..2 {
        if sent.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        sent = d.set_feature(&size, LEN);
    }
    sent?;
    for round in 0..2 {
        if round == 1 {
            std::thread::sleep(ms);
        }
        for _ in 0..30 {
            let _ = d.get_feature(ID, LEN);
            std::thread::sleep(ms);
        }
    }
    Ok(())
}

/// DriverComm::SendFeatureReport (0x453710) waiting for the answer: the report once, then up to
/// five reads, each between two waits, until one repeats its TAG with status 0. The driver goes
/// on whatever the answer, and so does this.
fn ask(d: &Device, p: &[u8; LEN], ms: std::time::Duration) -> std::io::Result<()> {
    d.set_feature(p, LEN)?;
    for _ in 0..5 {
        std::thread::sleep(ms);
        let r = d.get_feature(ID, LEN)?;
        if r.len() > 4 && r[2] == 0 && r[4] == p[4] {
            break;
        }
        std::thread::sleep(ms);
    }
    Ok(())
}

/// The reports that write `image` (SetMacroConfigData, then SetMouseMacroData's loop), each with
/// whether the driver waits for its answer: 25 bytes a report, a sum of every 40 reports' 1000
/// bytes, the sum of the rest, then the end. On the dongle the size went in Start24GRFFastData,
/// and SetMacroConfigData opens with `52 02` (TAG 2) instead.
pub fn macro_packets(image: &[u8], dongle: bool) -> Vec<(bool, [u8; LEN])> {
    let dev = dongle as u8;
    let open = match dongle {
        true => fast(2, 1, 0x52, 2, &[0x52, 0]),
        false => size_report(0, image.len() as u16),
    };
    let mut out = vec![(true, open), (true, fast(3, dev, 0x55, 3, &[0x55, 0, 0, 0, 0, 0, 0x10, 0, 0]))];
    let mut block: Vec<u8> = Vec::new();
    for (i, c) in image.chunks(25).enumerate() {
        let mut data = [0u8; 25];
        data[..c.len()].copy_from_slice(c);
        let mut p = fast(0, dev, 0x50, 4, &data);
        p[8] = c.len() as u8;
        p[1] = p[2..].iter().fold(0u8, |s, &b| s.wrapping_add(b));
        out.push((false, p));
        block.extend_from_slice(&data);
        if block.len() == 1000 {
            let t = 0x50u8.wrapping_add(i as u8);
            let s = sum(&block);
            out.push((true, fast(t, dev, 0x51, t, &[0x51, s[0], s[1]])));
            block.clear();
        }
    }
    let s = sum(&block);
    out.push((true, fast(0x60, dev, 0x51, 0x60, &[0x51, s[0], s[1]])));
    out.push((true, fast(0x70, dev, 0x5e, 0x70, &[0x5e])));
    out
}

/// The key bytes of a macro before `number_macros` places it (0x80 + its place in the app's
/// list), or nothing when the mouse cannot hold it.
pub fn macro_key(n: usize, m: &crate::model::Macro) -> Option<[u8; 4]> {
    use crate::model::PlayMode;
    macro_events(m)?;
    let n = u8::try_from(n).ok().filter(|&n| n < 0x80)? | 0x80;
    Some(match m.mode {
        PlayMode::Loop => [MACRO, 1, m.loops.clamp(1, 255) as u8, n],
        PlayMode::WhileHeld => [MACRO, 4, 1, n],
        PlayMode::Toggle => [MACRO, 2, 1, n],
    })
}

/// One macro's events as `DeviceConfig::blocks` carries them before `number_macros`.
pub fn macro_block(n: usize, m: &crate::model::Macro) -> Option<(u16, Vec<u8>)> {
    let ev = macro_events(m)?;
    Some((0x80 + u16::try_from(n).ok().filter(|&n| n < 0x80)?, ev.concat()))
}

/// The keys' macros numbered by first appearance (the driver numbers them by key), and the image
/// in that order as the one block. With none of the app's bound, left as the mouse holds them.
fn number_macros(new: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let mut out = new.clone();
    if new.blocks.is_empty() {
        return Ok(out);
    }
    let mut order: Vec<u8> = Vec::new();
    for b in out.profiles[0].buttons.iter_mut().filter(|b| b[0] == MACRO) {
        if b[3] < 0x80 {
            return Err(std::io::Error::other("a key plays a macro the mouse got from elsewhere; bind it again"));
        }
        let i = order.iter().position(|&n| n == b[3]).unwrap_or_else(|| {
            order.push(b[3]);
            order.len() - 1
        });
        b[3] = i as u8;
    }
    let mut macros = Vec::new();
    for n in &order {
        let rec = new.blocks.iter().find(|b| b.0 == *n as u16).map(|b| b.1.clone())
            .ok_or_else(|| std::io::Error::other("a key plays a macro the app has no record of"))?;
        macros.push(rec.chunks(4).map(|e| e.try_into().unwrap()).collect());
    }
    let image = macro_image(&macros);
    if image.len() > IMAGE_MAX {
        return Err(std::io::Error::other(format!("the macros take {} bytes, the mouse holds {IMAGE_MAX}", image.len())));
    }
    out.blocks = if order.is_empty() { Vec::new() } else { vec![(0, image)] };
    Ok(out)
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

    #[test]
    fn packets_follow_the_driver() {
        // SetMouseReporteRateData: 03 CHK 50 01 31 35 01 rate
        let p = packet(0x31, 0x35, 1, &[0x33]);
        assert_eq!(&p[..8], &[3, 0xeb, 0x50, 1, 0x31, 0x35, 1, 0x33]);
        assert_eq!(encode_func(&Func::Back), Some([1, 5, 1, 0]));
        assert_eq!(decode_func([5, 4, 0, 0]), Some(Func::Dpi(1)));
        let m = Func::Media(7);
        assert_eq!(encode_func(&m), Some([2, 0, 0, 0xe2]));
        assert_eq!(decode_func([2, 0, 0, 0xe2]), Some(m));
        let c = Func::Combo("CTRL+A".into());
        assert_eq!(decode_func(encode_func(&c).unwrap()), Some(c));
    }

    #[test]
    fn config_round_trips() {
        let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Bydui).unwrap();
        let mut cfg = vec![0u8; CFG];
        cfg[1] = 0x33;
        cfg[2] = 0x24; // stage 2 of 4
        for i in 0..8 {
            cfg[11 + 2 * i] = (16 * (i + 1) - 1) as u8;
        }
        let mut keys = vec![0u8; 40];
        keys[..8].copy_from_slice(&[1, 1, 1, 0, 1, 2, 1, 0]);
        let p = decode(model, &cfg, &keys);
        assert_eq!((p.stage, p.polling_ms, p.stages[3][0], p.stages[4][0]), (1, 1, 1, 0));
        let (nc, nk) = encode(model, &p, &keys);
        assert_eq!((&nc[..], &nk[..]), (&cfg[..], &keys[..4 * KEYS]));
        assert!(packets(&cfg, &keys, &nc, &nk).is_empty());
        let mut q = p.clone();
        q.stages[0][0] = 0;
        q.polling_ms = 8;
        let (nc, nk) = encode(model, &q, &keys);
        assert_eq!((nc[1], nc[2], nc[11]), (0, 0x13, 31));
        let ps = packets(&cfg, &keys, &nc, &nk);
        assert_eq!(ps.len(), 5);
        assert_eq!(&ps[4][..8], &[3, ps[4][1], 0x50, 1, 0x96, 0x37, 50, 0]);
    }

    /// The events, image and reports SetMouseMacroData makes of a macro, byte for byte.
    #[test]
    fn a_macro_is_sent_as_the_driver_sends_it() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("x");
        m.steps = vec![st(Action::Delay, "", 7), st(Action::Down, "LShift", 0), st(Action::Down, "A", 0), st(Action::Delay, "", 300),
                       st(Action::Delay, "", 0x1_0000), st(Action::Up, "A", 0), st(Action::Up, "LShift", 0), st(Action::Down, "Mouse Back", 0),
                       st(Action::Up, "Mouse Back", 0), st(Action::Down, "RGui", 0), st(Action::Delay, "", 50)];
        let ev = macro_events(&m).unwrap();
        assert_eq!(ev, vec![[0x10, 0, 7, 0xe1], [0, 0xff, 0xff, 4], [0x80, 0, 0, 4], [0x90, 0, 0, 0xe1], [0x20, 0, 0, 8], [0xa0, 0, 0, 8], [0, 0, 1, 0xe7]]);
        m.mode = PlayMode::Toggle;
        assert_eq!(macro_key(5, &m), Some([3, 2, 1, 0x85]));
        let img = macro_image(&[ev.clone(), ev[..1].to_vec()]);
        assert_eq!(&img[..8], &[8, 0, 29, 0, 8 + 7 + 28, 0, 5, 0]);
        assert_eq!(&img[8..15], b"\x06ABCDEF");
        assert_eq!(&img[15..19], &ev[0]);
        // a 1200-byte image: 48 reports, the sum of the first 40 after the 40th
        let big: Vec<u8> = (0..1200u32).map(|i| (i * 7) as u8).collect();
        let ps = macro_packets(&big, false);
        assert_eq!(ps.len(), 2 + 48 + 1 + 2);
        assert_eq!(&ps[0].1[..13], &[3, ps[0].1[1], 0x65, 0x3a, 1, 0, 0x57, 1, 6, 0x57, 3, 0xb0, 4]);
        assert_eq!(&ps[1].1[..16], &[3, ps[1].1[1], 0x65, 0x3a, 3, 0, 0x55, 3, 9, 0x55, 0, 0, 0, 0, 0, 0x10]);
        assert_eq!(&ps[2].1[..9], &[3, ps[2].1[1], 0x65, 0x3a, 0, 0, 0x50, 4, 25]);
        assert_eq!(&ps[2].1[9..34], &big[..25]);
        let s: u32 = big[..1000].iter().map(|&b| b as u32).sum();
        assert_eq!(&ps[42].1[..12], &[3, ps[42].1[1], 0x65, 0x3a, 0x77, 0, 0x51, 0x77, 3, 0x51, s as u8, (s >> 8) as u8]);
        assert!(!ps[41].0 && ps[42].0);
        let s: u32 = big[1000..].iter().map(|&b| b as u32).sum();
        assert_eq!(&ps[51].1[..12], &[3, ps[51].1[1], 0x65, 0x3a, 0x60, 0, 0x51, 0x60, 3, 0x51, s as u8, (s >> 8) as u8]);
        assert_eq!(&ps[52].1[..10], &[3, ps[52].1[1], 0x65, 0x3a, 0x70, 0, 0x5e, 0x70, 1, 0x5e]);
        for (_, p) in &ps {
            assert_eq!(p[1], p[2..].iter().fold(0u8, |s, &b| s.wrapping_add(b)));
        }
        // the dongle (m_dev_cmd 1): Start24GRFFastData's 44 and size, then 52 02 for the size
        let [hello, size] = fast_start(1200);
        assert_eq!(&hello[..18], &[3, hello[1], 0x65, 0x3a, 0, 1, 0x44, 0, 9, 0x44, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&size[..13], &[3, size[1], 0x65, 0x3a, 1, 1, 0x57, 1, 6, 0x57, 3, 0xb0, 4]);
        let pd = macro_packets(&big, true);
        assert_eq!(pd.len(), ps.len());
        assert_eq!(&pd[0].1[..11], &[3, pd[0].1[1], 0x65, 0x3a, 2, 1, 0x52, 2, 2, 0x52, 0]);
        for ((w, a), (v, b)) in pd.iter().zip(&ps).skip(1) {
            assert_eq!((w, a[5], &a[2..5], &a[6..]), (v, 1, &b[2..5], &b[6..]));
        }
    }

    /// GetFlashKeyCode's whole table (VK -> HID), as parsed from the driver.
    #[test]
    fn recordable_keys_are_the_drivers() {
        let table: &[u8] = &[0x2a, 0x2b, 0x28, 0x48, 0x39, 0x29, 0x2c, 0x4b, 0x4e, 0x4d, 0x4a, 0x50, 0x52, 0x4f, 0x51, 0x46, 0x49, 0x4c, 0x27,
            0xe3, 0xe7, 0x65, 0x62, 0x59, 0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x5f, 0x60, 0x61, 0x55, 0x57, 0x58, 0x56, 0x63, 0x54, 0x3a, 0x3b,
            0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f, 0x70, 0x71, 0x72,
            0x73, 0x88, 0x89, 0x8a, 0x8b, 0x53, 0x47, 0xe1, 0xe5, 0xe0, 0xe4, 0xe2, 0xe6, 0x33, 0x2e, 0x36, 0x2d, 0x37, 0x38, 0x35, 0x2f,
            0x31, 0x30, 0x34, 0x64, 0xaf, 0xec, 0xeb, 0x32];
        for u in 0..=255u8 {
            let driver = (0x04..=0x26).contains(&u) || table.contains(&u);
            assert_eq!(recordable(u), driver, "usage {u:#x}");
        }
    }

    /// Keys are numbered by first appearance; one of the mouse's own with the app's is refused.
    #[test]
    fn macros_are_numbered_by_key() {
        let model = crate::models::MODELS.iter().find(|m| m.proto == crate::models::Proto::Bydui).unwrap();
        let mut p = super::decode(model, &[0u8; CFG], &[0u8; 24]);
        p.buttons[0] = [3, 1, 2, 0x84];
        p.buttons[2] = [3, 4, 1, 0x81];
        p.buttons[3] = [3, 1, 1, 0x84];
        let new = DeviceConfig { active: 0, profiles: vec![p.clone()], macros: Vec::new(), blocks: vec![(0x81, vec![0, 0, 1, 4]), (0x84, vec![0x20, 0, 1, 1])] };
        let out = number_macros(&new).unwrap();
        assert_eq!((out.profiles[0].buttons[0], out.profiles[0].buttons[2], out.profiles[0].buttons[3]), ([3, 1, 2, 0], [3, 4, 1, 1], [3, 1, 1, 0]));
        assert_eq!(out.blocks, vec![(0, macro_image(&[vec![[0x20, 0, 1, 1]], vec![[0, 0, 1, 4]]]))]);
        p.buttons[4] = [3, 1, 1, 2];
        assert!(number_macros(&DeviceConfig { profiles: vec![p], ..new }).is_err());
    }

}
