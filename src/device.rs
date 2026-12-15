//! Configuration of the Holtek-based mice over hidraw: the M801-RGB (04d9:fc58)
//! and the rest of the RDCfg family, which share this protocol (models.rs).
//!
//! Protocol recorded from the original driver (hid.exe -> HidDevice.dll), see
//! MECHANICS.md "Device protocol". Feature report 2 (16 bytes) / 3 (64 bytes):
//!   02 f5 00 / 02 f5 01                 open / close session
//!   ID f2 LO HI LEN + GET_FEATURE       read; reply ID 08 LO&~1 60+HI LEN 00 fa fa DATA
//!   ID f3 LO HI LEN 00 00 00 DATA       write
//!   02 f1 02 MASK                       commit (0x01 profile, 0x02 global, 0x04 buttons, 0x08, 0x10 dpi)
//!
//! Only fields whose encoding was verified on the device are written; every
//! other byte is left as the device holds it.

use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::PathBuf;

use crate::model::{Action, FireKey, Func, Macro, MacroStep, PlayMode, Profile};
use crate::models::{self, Model};
/// Start of each on-device profile block.
pub const PROFILE_BASE: [u16; 5] = [0x40, 0x100, 0x1b0, 0x260, 0x310];
const ACTIVE_PROFILE: u16 = 0x2c;
const POLLING: u16 = 0x32; // + 2 * profile, value = report interval in ms
// Button slots (offsets from a profile base) depend on the model: models.rs.

/// DPI register values for 100..6200 CPI (index = cpi/100 - 1), from hid.exe.
const DPI_TABLE: [u8; 62] = [
    0, 4, 6, 9, 11, 13, 15, 18, 20, 22, 24, 27, 29, 31, 33, 36, 38, 40, 43, 45, 47, 49, 52, 54, 56, 58, 61,
    63, 65, 67, 70, 72, 74, 77, 79, 81, 83, 86, 88, 90, 92, 95, 97, 99, 102, 104, 106, 108, 111, 113, 115,
    117, 120, 122, 124, 127, 129, 131, 133, 135, 138, 140,
];

/// CPI -> 16-bit register. Above 6200 the 0x100 bit selects double resolution
/// and the low byte encodes cpi/2 (8000 -> 0x15a, 11800 -> 0x185, seen on the device).
pub fn dpi_encode(cpi: u32) -> u16 {
    if cpi <= 6200 {
        DPI_TABLE[(cpi / 100).clamp(1, 62) as usize - 1] as u16
    } else {
        0x100 | DPI_TABLE[(cpi / 200).clamp(1, 62) as usize - 1] as u16
    }
}

pub fn dpi_decode(v: u16) -> u32 {
    let low = (v & 0xff) as u8;
    let i = DPI_TABLE.iter().position(|&t| t >= low).unwrap_or(61);
    let cpi = (i as u32 + 1) * 100;
    if v & 0x100 != 0 { cpi * 2 } else { cpi }
}

/// Polling index used by the UI (0 = 125 Hz .. 3 = 1000 Hz) <-> interval in ms.
pub fn polling_encode(idx: usize) -> u8 {
    [8, 4, 2, 1][idx.min(3)]
}
pub fn polling_decode(ms: u8) -> usize {
    match ms {
        1 => 3,
        2 => 2,
        4 => 1,
        _ => 0,
    }
}

/// HID keyboard usage for an egui key name (single keys; combos are not
/// encodable on this firmware as far as verified).
pub fn key_usage(name: &str) -> Option<u8> {
    let n = name;
    if n.len() == 1 {
        let c = n.chars().next()?;
        if c.is_ascii_uppercase() {
            return Some(0x04 + (c as u8 - b'A'));
        }
        if c.is_ascii_digit() {
            return Some(if c == '0' { 0x27 } else { 0x1e + (c as u8 - b'1') });
        }
    }
    if let Some(f) = n.strip_prefix('F').and_then(|d| d.parse::<u8>().ok()) {
        if (1..=12).contains(&f) {
            return Some(0x3a + f - 1);
        }
        if (13..=24).contains(&f) {
            return Some(0x68 + f - 13);
        }
    }
    Some(match n {
        "Enter" => 0x28,
        "Escape" => 0x29,
        "Backspace" => 0x2a,
        "Tab" => 0x2b,
        "Space" => 0x2c,
        "Minus" => 0x2d,
        "Equals" | "Plus" => 0x2e,
        "OpenBracket" => 0x2f,
        "CloseBracket" => 0x30,
        "Backslash" => 0x31,
        "Semicolon" => 0x33,
        "Quote" => 0x34,
        "Backtick" => 0x35,
        "Comma" => 0x36,
        "Period" => 0x37,
        "Slash" => 0x38,
        "Insert" => 0x49,
        "Home" => 0x4a,
        "PageUp" => 0x4b,
        "Delete" => 0x4c,
        "End" => 0x4d,
        "PageDown" => 0x4e,
        "ArrowRight" => 0x4f,
        "ArrowLeft" => 0x50,
        "ArrowDown" => 0x51,
        "ArrowUp" => 0x52,
        "LCtrl" | "Ctrl" => 0xe0,
        "LShift" | "Shift" => 0xe1,
        "LAlt" | "Alt" => 0xe2,
        "LGui" | "Win" => 0xe3,
        "RCtrl" => 0xe4,
        "RShift" => 0xe5,
        "RAlt" => 0xe6,
        "RGui" => 0xe7,
        _ => return None,
    })
}

pub fn usage_key(u: u8) -> String {
    match u {
        0x04..=0x1d => ((b'A' + u - 0x04) as char).to_string(),
        0x1e..=0x26 => ((b'1' + u - 0x1e) as char).to_string(),
        0x27 => "0".into(),
        0x3a..=0x45 => format!("F{}", u - 0x3a + 1),
        0x68..=0x73 => format!("F{}", u - 0x68 + 13),
        0xe0 => "LCtrl".into(),
        0xe1 => "LShift".into(),
        0xe2 => "LAlt".into(),
        0xe3 => "LGui".into(),
        0xe4 => "RCtrl".into(),
        0xe5 => "RShift".into(),
        0xe6 => "RAlt".into(),
        0xe7 => "RGui".into(),
        _ => {
            for n in ["Enter", "Escape", "Backspace", "Tab", "Space", "Minus", "Equals", "OpenBracket", "CloseBracket",
                "Backslash", "Semicolon", "Quote", "Backtick", "Comma", "Period", "Slash", "Insert", "Home", "PageUp",
                "Delete", "End", "PageDown", "ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"] {
                if key_usage(n) == Some(u) {
                    return n.into();
                }
            }
            // the rest of a full keyboard, which the mice never named because they have no
            // such keys: a key table printed with 0x39 in it says nothing to a reporter
            match u {
                0x39 => "CapsLock".into(),
                0x46 => "PrintScreen".into(),
                0x47 => "ScrollLock".into(),
                0x48 => "Pause".into(),
                0x49 => "Insert".into(),
                0x53 => "NumLock".into(),
                0x54..=0x57 => ["Num/", "Num*", "Num-", "Num+"][(u - 0x54) as usize].into(),
                0x58 => "NumEnter".into(),
                0x59..=0x61 => format!("Num{}", u - 0x59 + 1),
                0x62 => "Num0".into(),
                0x63 => "Num.".into(),
                0x64 => "IntlBackslash".into(),
                0x65 => "Menu".into(),
                0x87 => "IntlRo".into(),
                0x88 => "Kana".into(),
                0x89 => "IntlYen".into(),
                _ => format!("0x{u:02X}"),
            }
        }
    }
}

/// Consumer usages for MEDIA 1-7 (hid.exe table, ids 39-45); 8 "player" has no code.
const MEDIA_USAGE: [u8; 7] = [0xcd, 0xb7, 0xb6, 0xb5, 0xe9, 0xea, 0xe2];

/// The original driver writes Basic/Advanced as `8e 01 ff 10+n` / `8e 01 ff 18+n`:
/// the mouse then sends consumer usage 0x1fff, outside its descriptor's range
/// (0..0xfff), which only the vendor's hid.exe understands (it replays keystrokes
/// with keybd_event, hid.exe @0x411ae0). Linux drops that report, so the same
/// actions are written as what hid.exe would type (Ctrl+X ..., Alt+Tab, Alt+F4,
/// Win+E/D/L) or as the standard consumer usage (lo, hi) the OS handles itself.
/// Win+R becomes Alt+F2 (run dialog on KDE/GNOME), LockWorkStation Win+L.
const BASIC_CODES: [[u8; 4]; 8] = [
    [0x8f, 0x01, 0x1b, 0], // Ctrl+X
    [0x8f, 0x01, 0x06, 0], // Ctrl+C
    [0x8f, 0x01, 0x19, 0], // Ctrl+V
    [0x8f, 0x01, 0x04, 0], // Ctrl+A
    [0x8f, 0x01, 0x09, 0], // Ctrl+F
    [0x8f, 0x01, 0x11, 0], // Ctrl+N
    [0x8f, 0x01, 0x13, 0], // Ctrl+P
    [0x8f, 0x01, 0x16, 0], // Ctrl+S
];
const ADVANCED_CODES: [[u8; 4]; 14] = [
    [0x8f, 0x04, 0x2b, 0],    // Alt+Tab
    [0x8f, 0x04, 0x3d, 0],    // Alt+F4
    [0x8f, 0x08, 0x08, 0],    // Win+E
    [0x8f, 0x04, 0x3b, 0],    // Alt+F2
    [0x8f, 0x08, 0x07, 0],    // Win+D
    [0x8f, 0x08, 0x0f, 0],    // Win+L
    [0x8e, 0x01, 0x96, 0x01], // AL Internet Browser
    [0x8e, 0x01, 0x24, 0x02], // AC Back
    [0x8e, 0x01, 0x25, 0x02], // AC Forward
    [0x8e, 0x01, 0x26, 0x02], // AC Stop
    [0x8e, 0x01, 0x27, 0x02], // AC Refresh
    [0x90, 0x00, 0x3c, 0],    // F3 (hid.exe sends VK_F3)
    [0x8e, 0x01, 0x2a, 0x02], // AC Bookmarks
    [0x8e, 0x01, 0x8a, 0x01], // AL Email Reader
];

/// Modifier bits of the combo code `8f MASK KEY` (hid.exe FUN_00413990).
pub fn combo_mask(m: &str) -> Option<u8> {
    Some(match m {
        "CTRL" => 0x01,
        "SHIFT" => 0x02,
        "ALT" => 0x04,
        "WIN" => 0x08,
        _ => return None,
    })
}

/// Button function -> 4 device bytes, following the original driver's table
/// (hid.exe @0x47e3c0, pfd ButtonFunc id -> code) and its special cases for
/// keys, combos, fire key and macros. `None` = not encodable (device bytes kept).
pub fn encode_func(f: &Func) -> Option<[u8; 4]> {
    if models::current().is_sino() {
        return crate::sino::encode_func(f);
    }
    if models::current().is_compx() {
        return crate::compx::encode_func(f);
    }
    if models::current().is_du() {
        return crate::du::encode_func(f);
    }
    if models::current().is_xy() {
        return crate::xy::encode_func(f);
    }
    if models::current().is_bd() {
        return crate::bd::encode_func(f);
    }
    if models::current().is_mo() {
        return crate::mo::encode_func(f);
    }
    if models::current().is_dc() {
        return crate::dc::encode_func(f);
    }
    if models::current().is_px() {
        return crate::pxi::encode_func(f);
    }
    Some(match f {
        Func::Click => [0x81, 0, 0, 0],
        Func::Menu => [0x82, 0, 0, 0],
        Func::Middle => [0x83, 0, 0, 0],
        Func::Forward => [0x85, 0, 0, 0],
        Func::Back => [0x84, 0, 0, 0],
        Func::Key(k) => [0x90, 0, key_usage(k)?, 0],
        Func::Combo(spec) => {
            let parts: Vec<&str> = spec.split('+').collect();
            let (key, mods) = parts.split_last()?;
            let mut mask = 0;
            for m in mods {
                mask |= combo_mask(m)?;
            }
            [0x8f, mask, key_usage(key)?, 0]
        }
        Func::Basic(i) => *BASIC_CODES.get((*i as usize).checked_sub(1)?)?,
        Func::Advanced(i) => *ADVANCED_CODES.get((*i as usize).checked_sub(1)?)?,
        Func::Media(i) => [0x8e, 0x01, *MEDIA_USAGE.get((*i as usize).checked_sub(1)?)?, 0],
        Func::Dpi(1) => [0x88, 0, 0, 0],
        Func::Dpi(2) => [0x8a, 0, 0, 0],
        Func::Dpi(3) => [0x89, 0, 0, 0],
        Func::ProfileSwitch => [0x8d, 0, 0, 0],
        Func::Rate(1) => [0x97, 0, 0, 0],
        Func::Rate(2) => [0x98, 0, 0, 0],
        Func::ScrollUp => [0x8b, 0, 0, 0],
        Func::ScrollDown => [0x8c, 0, 0, 0],
        Func::LightSwitch => [0x9b, 0x04, 0, 0],
        Func::FireKey(fk) if fk.target < 3 => {
            [0x99, [0x81, 0x82, 0x84][fk.target as usize], fk.times.clamp(1, 255) as u8, (fk.delay_ms / 10).clamp(1, 255) as u8]
        }
        Func::Disabled => [0, 0, 0, 0],
        Func::Raw(b) => *b,
        _ => return None,
    })
}

pub fn decode_func(b: [u8; 4]) -> Option<Func> {
    if models::current().is_sino() {
        return crate::sino::decode_func(b);
    }
    if models::current().is_compx() {
        return crate::compx::decode_func(b);
    }
    if models::current().is_du() {
        return crate::du::decode_func(b);
    }
    if models::current().is_xy() {
        return crate::xy::decode_func(b);
    }
    if models::current().is_bd() {
        return crate::bd::decode_func(b);
    }
    if models::current().is_mo() {
        return crate::mo::decode_func(b);
    }
    if models::current().is_dc() {
        return crate::dc::decode_func(b);
    }
    if models::current().is_px() {
        return crate::pxi::decode_func(b);
    }
    if let Some(i) = BASIC_CODES.iter().position(|&c| c == b) {
        return Some(Func::Basic(i as u8 + 1));
    }
    if let Some(i) = ADVANCED_CODES.iter().position(|&c| c == b) {
        return Some(Func::Advanced(i as u8 + 1));
    }
    Some(match b {
        [0x81, ..] => Func::Click,
        [0x82, ..] => Func::Menu,
        [0x83, ..] => Func::Middle,
        [0x85, ..] => Func::Forward,
        [0x84, ..] => Func::Back,
        [0x88, ..] => Func::Dpi(1),
        [0x8a, ..] => Func::Dpi(2),
        [0x89, ..] => Func::Dpi(3),
        [0x8b, ..] => Func::ScrollUp,
        [0x8c, ..] => Func::ScrollDown,
        [0x8d, ..] => Func::ProfileSwitch,
        [0x97, ..] => Func::Rate(1),
        [0x98, ..] => Func::Rate(2),
        [0x9b, 0x04, ..] => Func::LightSwitch,
        [0x90, _, k, _] => Func::Key(usage_key(k)),
        [0x8f, mask, k, _] => {
            let mut spec = String::new();
            for (bit, name) in [(1, "CTRL"), (2, "SHIFT"), (4, "ALT"), (8, "WIN")] {
                if mask & bit != 0 {
                    spec.push_str(name);
                    spec.push('+');
                }
            }
            spec.push_str(&usage_key(k));
            Func::Combo(spec)
        }
        [0x8e, _, 0xff, c] if (0x11..=0x18).contains(&c) => Func::Basic(c - 0x10),
        [0x8e, _, 0xff, c] if (0x19..=0x26).contains(&c) => Func::Advanced(c - 0x18),
        [0x8e, _, u, 0] => Func::Media(MEDIA_USAGE.iter().position(|&m| m == u)? as u8 + 1),
        [0x99, t @ (0x81 | 0x82 | 0x84), times, delay] => Func::FireKey(FireKey {
            target: match t { 0x81 => 0, 0x82 => 1, _ => 2 },
            key: String::new(),
            times: times as u32,
            delay_ms: delay as u32 * 10,
        }),
        [0, 0, 0, 0] => Func::Disabled,
        _ => return None,
    })
}

// ------------------------------------------------------------------ access
//
// /dev/hidraw* and the usbfs node are root-only on most distributions. That is
// host policy no AppImage can bypass, so the app installs (once, through the
// desktop's polkit password prompt) a udev rule that grants the logged-in user
// access to this mouse only.

pub const UDEV_PATH: &str = "/etc/udev/rules.d/70-dragonize.rules";

/// One hidraw + usb line per supported vendor/product id (only those: 04d9 is
/// Holtek's id and is shared by unrelated keyboards and mice).
pub fn udev_rule() -> String {
    let mut r = String::from("# Dragonize: let the logged-in user configure the supported gaming mice\n");
    for (vid, pid) in models::product_ids() {
        r += &format!("SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"{vid:04x}\", ATTRS{{idProduct}}==\"{pid:04x}\", TAG+=\"uaccess\"\n");
        r += &format!("SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"{vid:04x}\", ATTR{{idProduct}}==\"{pid:04x}\", TAG+=\"uaccess\"\n");
    }
    r
}

#[derive(Debug, PartialEq)]
pub enum Access {
    Ok,
    NotConnected,
    NoPermission(PathBuf),
}

/// Access to every plugged supported mouse: Ok only when all can be opened.
pub fn access() -> Access {
    let found = scan();
    if found.is_empty() {
        return Access::NotConnected;
    }
    for f in &found {
        match OpenOptions::new().read(true).write(true).open(&f.hidraw) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return Access::NoPermission(f.hidraw.clone()),
            Err(_) => return Access::NotConnected,
        }
    }
    Access::Ok
}

/// Installs the udev rule through pkexec and re-applies it to the plugged mouse.
pub fn install_udev_rule() -> Result<(), String> {
    let tmp = std::env::temp_dir().join(format!("m801-rgb-{}.rules", std::process::id()));
    std::fs::write(&tmp, udev_rule()).map_err(|e| e.to_string())?;
    let script = format!(
        "install -m 0644 \"$0\" {UDEV_PATH} && udevadm control --reload-rules && \
         udevadm trigger --action=change --subsystem-match=usb && \
         udevadm trigger --action=change --subsystem-match=hidraw && udevadm settle"
    );
    let r = std::process::Command::new("pkexec").arg("/bin/sh").arg("-c").arg(&script).arg(&tmp).status();
    let _ = std::fs::remove_file(&tmp);
    match r {
        Ok(st) if st.success() => {
            // the ACL is applied asynchronously after the trigger
            for _ in 0..30 {
                if !matches!(access(), Access::NoPermission(_)) {
                    return Ok(());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err("udev rule installed, but access is still denied (no systemd-logind seat?)".into())
        }
        Ok(st) => Err(format!("pkexec exited with {st}")),
        Err(e) => Err(format!("pkexec not available: {e}")),
    }
}

/// What a device sharing its usb id with other products answers when asked who it is: the
/// CID / MID of the CompX mice (compx.rs `psd_via`) or the password of the Sinowealth
/// keyboards (kbd.rs `psd`). The registry cannot always tell them apart from this yet, so
/// `--diagnose` prints it for device reports.
fn device_id(f: &Found) -> String {
    let password = f.model.kb.is_some_and(|k| !k.byk && !k.xy && k.via.is_none() && k.hs.is_none() && k.jl.is_none() && !k.du && !k.mk && !k.mg);
    let compx = matches!(f.model.proto, models::Proto::Compx | models::Proto::CompxFeature);
    // these keyboards answer no name, or one too many models share it, but the key table they
    // hold is their layout's: CDevG5KB keeps it in a block of its own (g5.rs, issue #2)
    // Reading the key table only tells products apart when there is a key table. g5() asks
    // the device's report descriptor, not the registry, and the fifteen CompxFeature mice
    // answer it: ten of them share one of two usb ids, which is the very case that brings
    // this function in, so an M914 or an M913 on --diagnose used to panic on the expect
    // below rather than print a line.
    let layout = f.model.kb.is_some_and(|k| k.hs.is_some() || f.g5().is_some());
    if !password && !compx && !layout {
        return "nothing it reports tells these apart".into();
    }
    let Ok(d) = Device::open(f) else { return "cannot be opened".into() };
    if layout {
        let Some(kb) = f.model.kb else { return "it reports no key table".into() };
        let Ok(c) = crate::kbd::read_config(&d, kb) else {
            return "the key table could not be read".into();
        };
        let mut v: Vec<(usize, usize, &str)> = models::MODELS
            .iter()
            .filter(|m| m.vid == f.model.vid && m.pid == f.model.pid)
            .filter_map(|m| m.kb.map(|kb| (kb, m.name)))
            .map(|(kb, name)| {
                let (hit, of) = crate::kbd::layout_score(kb, &c.matrix);
                (hit, of, name)
            })
            .collect();
        v.sort_by_key(|&(hit, of, _)| (std::cmp::Reverse(hit), of));
        let top: Vec<String> = v.iter().take(6).map(|(h, o, n)| format!("{n} {h}/{o}")).collect();
        // a CDevG5KB keyboard answers a password too, which the registry names some products by
        let pw = f.g5().and_then(|_| crate::g5::psd(&d)).map(|p| {
            format!("password {}, ", p.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "))
        });
        return format!("{}key table matches: {}", pw.unwrap_or_default(), top.join(", "));
    }
    if password {
        // on the dongle and on the CDevG5KB cable the password is another transport, so asking
        // for it the way kbd.rs does answers nothing (issue #2)
        let pw = match (f.dongle(), f.g5()) {
            (Some(k), _) => crate::dg::psd(&d, k, false),
            (None, Some(_)) => crate::g5::psd(&d),
            _ => crate::kbd::psd(&d),
        };
        return match pw {
            Some(p) => format!("password {}", p.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")),
            None => "no password answer".into(),
        };
    }

    match crate::compx::psd_via(&d, f.model.proto == models::Proto::CompxFeature) {
        Some((cid, mid)) => format!("CID {cid:02x}, MID {mid:02x}"),
        None => "no CID / MID answer".into(),
    }
}

/// Human-readable report of everything that decides whether the mouse can be used.
pub fn diagnose() -> String {
    use std::fmt::Write;
    let mut o = String::new();
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
    let _ = writeln!(o, "kernel: {}", read("/proc/sys/kernel/osrelease"));
    let _ = writeln!(o, "os: {}", read("/etc/os-release").lines().find(|l| l.starts_with("PRETTY_NAME")).unwrap_or(""));
    let found = scan();
    // one usb device is listed once per candidate model: report it once, with the candidates
    // and whatever the device itself says about which of them it is
    let mut seen: Vec<&PathBuf> = Vec::new();
    for f in &found {
        if seen.contains(&&f.hidraw) {
            continue;
        }
        seen.push(&f.hidraw);
        let rw = OpenOptions::new().read(true).write(true).open(&f.hidraw).map(|_| "read/write OK".to_string()).unwrap_or_else(|e| e.to_string());
        // the ids of this interface, which on a dongle are not the ones of the registry entry
        // the product is named by (issue #2)
        let (vid, pid) = node_id(&f.hidraw_sys()).unwrap_or((f.model.vid, f.model.pid));
        let how = match (f.dongle(), f.g5()) {
            (Some(k), _) => format!(", 2.4 GHz dongle {:#04x}", k as u8),
            (None, Some(_)) => ", CDevG5KB".to_string(),
            _ => String::new(),
        };
        let _ = writeln!(o, "{}: {} ({vid:04x}:{pid:04x} rev {:04x}, usb {}{how}): {}", f.hidraw.display(), f.model.name, f.bcd, f.usb_name(), rw);
        let same: Vec<&str> = found.iter().filter(|g| g.hidraw == f.hidraw).map(|g| g.model.name).collect();
        if same.len() > 1 {
            let _ = writeln!(o, "  {} candidates share this id: {}", same.len(), same.join(", "));
            let _ = writeln!(o, "  the device says: {}", device_id(f));
        }
    }
    if found.is_empty() {
        let _ = writeln!(o, "no supported mouse ({}) found on USB",
            models::product_ids().iter().map(|(v, p)| format!("{v:04x}:{p:04x}")).collect::<Vec<_>>().join(" "));
    }
    // every interface of a supported id, the ones not used included: which one carries the
    // configuration reports is what tells a wrong guess from a device that answers nothing
    for (node, vid, pid, known, desc) in interfaces() {
        let kin = models::vendor_kin(vid);
        let how = match (known, seen.iter().any(|h| h.file_name() == node.file_name())) {
            (_, true) => "used".to_string(),
            (true, false) => "not used".to_string(),
            // naming the vendor this does know beats guessing at a dongle: issue #43 is a
            // keyboard whose vendor is here and whose id is not
            (false, false) if !kin.is_empty() => format!(
                "this pid is not in the registry, but vid {vid:04x} is: {} ({})",
                kin.len(),
                kin.iter().take(3).copied().collect::<Vec<_>>().join(", ")
            ),
            (false, false) => "id not in the registry (a dongle or a Bluetooth link?)".to_string(),
        };
        let _ = writeln!(o, "{}: {vid:04x}:{pid:04x} {how}, {desc}", node.display());
    }
    // a release that adds a usb id (a dongle, a new product) leaves the installed rule short of
    // it, and the device is then found but cannot be opened
    let rule = std::fs::read_to_string(UDEV_PATH).ok();
    let _ = writeln!(o, "udev rule {}: {}", UDEV_PATH, match rule {
        None => "missing (dragonize --install-udev-rule)".to_string(),
        Some(r) if r != udev_rule() => "installed, older than this version (dragonize --install-udev-rule)".to_string(),
        Some(_) => "installed".to_string(),
    });
    let _ = writeln!(o, "access: {:?}", access());
    o
}

/// Every hidraw interface of a usb id the registry knows, and of any other product of those
/// vendors: a 2.4 GHz dongle or a Bluetooth link gives the keyboard or mouse an id of its own
/// (the K686AK-RGB-PRO is 258a:010c wired and 3554:fa09 on its dongle, `KB.ini` VID_Wireless /
/// PID_Wireless), so a device "not detected" is often one of those ids, not a missing node.
pub fn interfaces() -> Vec<(PathBuf, u16, u16, bool, String)> {
    let pids = models::product_ids();
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir("/sys/class/hidraw") else { return out };
    let mut nodes: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    nodes.sort();
    for n in nodes {
        let uevent = std::fs::read_to_string(n.join("device/uevent")).unwrap_or_default();
        let Some(id) = uevent.lines().find_map(|l| l.strip_prefix("HID_ID=")) else { continue };
        let mut it = id.split(':').skip(1).map(|h| u16::from_str_radix(h, 16).unwrap_or(0));
        let (vid, pid) = (it.next().unwrap_or(0), it.next().unwrap_or(0));
        let known = pids.contains(&(vid, pid));
        if !known && !pids.iter().any(|(v, _)| *v == vid) {
            continue;
        }
        let desc = std::fs::read(n.join("device/report_descriptor")).unwrap_or_default();
        out.push((PathBuf::from("/dev").join(n.file_name().unwrap_or_default()), vid, pid, known, crate::hid::Desc::of(&desc).summary()));
    }
    out
}

/// The vendor and product id of a hidraw node, as the kernel reports them. On a dongle they are
/// not the ids of the registry entry the product is named by (`models_wl.rs`).
pub fn node_id(sys: &std::path::Path) -> Option<(u16, u16)> {
    let uevent = std::fs::read_to_string(sys.join("device/uevent")).ok()?;
    let id = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let mut it = id.split(':').skip(1).map(|h| u16::from_str_radix(h, 16).unwrap_or(0));
    Some((it.next()?, it.next()?))
}

/// What a mouse on its dongle cannot do yet: the dongle keeps the settings in the layout of
/// `CDevG5KB`, not the one the cable answers, and for a mouse that layout is not decoded. A
/// keyboard's blocks of that layout are decoded, so a keyboard on its dongle is read and
/// written like one on the cable.
pub const DONGLE_NOT_DECODED: &str =
    "on its 2.4 GHz dongle the settings are in a layout that is not decoded yet, so use the cable (--dongle-dump)";

/// A plugged supported mouse: its configuration interface and USB device.
#[derive(Clone, Debug)]
pub struct Found {
    pub hidraw: PathBuf,
    /// sysfs directory of the USB device (holds busnum/devnum/bcdDevice)
    pub usb: PathBuf,
    pub bcd: u16,
    pub model: &'static Model,
}

impl Found {
    /// Stable name of the USB port (e.g. "1-4"), survives a re-enumeration.
    pub fn usb_name(&self) -> String {
        self.usb.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// sysfs node of the hidraw interface (/sys/class/hidraw/hidrawN)
    pub fn hidraw_sys(&self) -> PathBuf {
        PathBuf::from("/sys/class/hidraw").join(self.hidraw.file_name().unwrap_or_default())
    }

    /// The keyboard is one of the CDevG5KB ones, whose cable protocol is `g5.rs` and not the
    /// one of `kbd.rs` (the report id of its command report).
    pub fn g5(&self) -> Option<u8> {
        crate::g5::of(self)
    }

    /// The device is on its 2.4 GHz dongle, which speaks the protocol of `dg.rs` and not the
    /// one of the cable.
    pub fn dongle(&self) -> Option<crate::dg::Dongle> {
        let rd = std::fs::read(self.hidraw_sys().join("device/report_descriptor")).ok()?;
        crate::dg::kind(&crate::hid::Desc::of(&rd))
    }
}

/// Every plugged supported mouse, by its vendor-page (0xffa0) hidraw interface.
pub fn scan() -> Vec<Found> {
    let pids = models::product_ids();
    let mut out = Vec::new();
    // UI tests must not see (or open) a mouse that happens to be plugged in
    if cfg!(test) {
        return out;
    }
    let Ok(rd) = std::fs::read_dir("/sys/class/hidraw") else { return out };
    let mut nodes: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    nodes.sort();
    for n in nodes {
        let uevent = std::fs::read_to_string(n.join("device/uevent")).unwrap_or_default();
        let Some(id) = uevent.lines().find_map(|l| l.strip_prefix("HID_ID=")) else { continue };
        // HID_ID=0003:000004D9:0000FC58
        let mut it = id.split(':').skip(1).map(|h| u32::from_str_radix(h, 16).unwrap_or(0));
        let (vid, pid) = (it.next().unwrap_or(0), it.next().unwrap_or(0));
        if !pids.contains(&(vid as u16, pid as u16)) {
            continue;
        }
        let rd = std::fs::read(n.join("device/report_descriptor")).unwrap_or_default();
        let d = crate::hid::Desc::of(&rd);
        // a keyboard on its 2.4 GHz dongle: another usb id (models_wl.rs) on another protocol
        // (dg.rs), but the same product, and the dongle answers the password of the cable
        let wl = models::wireless_models(vid as u16, pid as u16);
        if !wl.is_empty() {
            let Some(kind) = crate::dg::kind(&d) else { continue };
            let Ok(dev) = std::fs::canonicalize(n.join("device")) else { continue };
            let Some(usb) = dev.ancestors().find(|a| a.join("bcdDevice").exists()).map(PathBuf::from) else { continue };
            let Some(name) = n.file_name() else { continue };
            let found = Found { hidraw: PathBuf::from("/dev").join(name), usb, bcd: 0, model: wl[0] };
            // asked more than once, so that no answer means no device rather than one missed
            // packet: this is what decides whether the dongle is offered at all
            let psd = Device::open(&found).ok().and_then(|dev| {
                (0..3).find_map(|_| crate::dg::psd(&dev, kind, false))
            });
            // a dongle that answers nothing has nothing on it. Its keyboard is on the cable, or
            // off, and offering every product of the id then fills the selector with guesses
            // about a keyboard that is not there: a reporter with his keyboard on the cable was
            // asked to choose between nineteen, seventeen of them from the idle dongle beside
            // it (issue #2). `--diagnose` still lists the dongle either way
            let Some(p) = psd else { continue };
            let named = models::identify_wireless(vid as u16, pid as u16, p);
            // the password answered but no entry carries it: the registry is what is missing,
            // not the keyboard, so every product of the id is a candidate again
            for m in match named.is_empty() {
                true => wl,
                false => named,
            } {
                out.push(Found { model: m, ..found.clone() });
            }
            continue;
        }
        let mut proto = models::identify(vid as u16, pid as u16, 0).map(|m| m.proto);
        // 258a:1007 is an OemDrv mouse (S101-4-DE: command report 5), the CDrv8832 M712 (no
        // report 5) and the Lavawolf M701 (0x9a-byte general report 4): the descriptor tells which
        if matches!(proto, Some(models::Proto::Sino | models::Proto::Sino8832 | models::Proto::Sino8801)) {
            let want = if d.has(5) {
                models::Proto::Sino
            } else if d.len_of(4, crate::hid::Kind::Feat) == Some(0x9a) {
                models::Proto::Sino8801
            } else {
                models::Proto::Sino8832
            };
            if models::MODELS.iter().any(|m| m.vid == vid as u16 && m.pid == pid as u16 && m.proto == want) {
                proto = Some(want);
            }
        }
        let ok = match proto {
            // Sinowealth: the interface with feature reports 4 (config) and 5 (command)
            Some(models::Proto::Sino) => d.has(4) && d.has(5),
            Some(models::Proto::SinoBy24g) => d.has(5) && d.has(8),
            Some(models::Proto::Sino8832) => d.has(4) && d.has(6) && d.has(8),
            Some(models::Proto::Sino8801) => d.has(4) && d.has(6),
            // CompX: the one with the 17-byte report 8 (HIDUsb.dll's mi_01&col05)
            Some(models::Proto::Compx | models::Proto::CompxFeature) => d.has(8),
            // keyboards: the command interface CDev916KB::FindHIDDevice keeps, which declares
            // both the command feature report 5 and the 1032-byte data feature report 6
            // (BYK901 builds: the interface with feature report 9, the key matrix)
            Some(models::Proto::SinoKbd) if models::identify(vid as u16, pid as u16, 0).and_then(|m| m.kb).is_some_and(|k| k.byk) => d.has(9),
            // QMK/VIA: the raw HID interface (usage page 0xff60)
            Some(models::Proto::SinoKbd) if models::identify(vid as u16, pid as u16, 0).and_then(|m| m.kb).is_some_and(|k| k.via.is_some()) => d.page(0xff60),
            // xyui: the 8-byte feature report 7
            Some(models::Proto::SinoKbd) if models::identify(vid as u16, pid as u16, 0).and_then(|m| m.kb).is_some_and(|k| k.xy) => d.has(7),
            // Jieli: USB interface 2 (witmodSdk GetHidInfoList "mi_02")
            Some(models::Proto::SinoKbd) if models::identify(vid as u16, pid as u16, 0).and_then(|m| m.kb).is_some_and(|k| k.jl.is_some()) => {
                std::fs::canonicalize(n.join("device")).ok().and_then(|p| p.parent().and_then(|i| i.file_name()).map(|f| f.to_string_lossy().ends_with(".2"))).unwrap_or(false)
            }
            // magnetic K729RGB-M: usage page 0xff00, usage 1 (FUN_0046a0b0)
            Some(models::Proto::SinoKbd) if models::identify(vid as u16, pid as u16, 0).and_then(|m| m.kb).is_some_and(|k| k.mg) => d.decl(0xff00, 1),
            // MosArt (K598-KNS / K599): the interface with report 8 and feature reports 0x14 / 0x15
            Some(models::Proto::SinoKbd) if models::identify(vid as u16, pid as u16, 0).and_then(|m| m.kb).is_some_and(|k| k.mk) => d.has(0x14),
            // HidServ: the 64-byte report interface on usage page 0xff1c, usage 0x92
            Some(models::Proto::SinoKbd) if models::identify(vid as u16, pid as u16, 0).and_then(|m| m.kb).is_some_and(|k| k.hs.is_some() || k.du) => {
                d.decl(0xff1c, 0x92)
            }
            // two families share the password and the registry entry but not the transport:
            // CDev916KB keeps the interface with the 0x408-byte feature report 6 (kbd.rs) and
            // CDevG5KB the one with the 0x208-byte report of g5.rs (issue #2)
            Some(models::Proto::SinoKbd) => {
                (d.has_kind(5, crate::hid::Kind::Feat) && d.len_of(6, crate::hid::Kind::Feat) == Some(crate::kbd::DATA_LEN))
                    || crate::g5::report(&d).is_some()
            }
            // duilib mice: the HidServ interface (usage page 0xff1c, usage 0x92)
            Some(models::Proto::Duilib) => d.decl(0xff1c, 0x92),
            // xyui mice: usage page 0xff00, usage 1 (DeviceDriver.exe FUN_00440e20)
            Some(models::Proto::Xyui | models::Proto::Bydui) => d.decl(0xff00, 1),
            // MosArt: the interface with output report 5
            Some(models::Proto::Mosart) => d.has(5),
            // libdc: the interface with feature reports 2..6 (16..2048 bytes)
            Some(models::Proto::Libdc) => d.has(6),
            // PixArt: the interface with feature report 5 (PXICtrl3169 HidD_SetFeature id 5)
            Some(models::Proto::Pixart) => d.has(5),
            _ => d.page(0xffa0),
        };
        if !ok {
            continue;
        }
        let Ok(dev) = std::fs::canonicalize(n.join("device")) else { continue };
        let Some(usb) = dev.ancestors().find(|a| a.join("bcdDevice").exists()).map(PathBuf::from) else { continue };
        let bcd = std::fs::read_to_string(usb.join("bcdDevice")).ok().and_then(|s| u16::from_str_radix(s.trim(), 16).ok()).unwrap_or(0);
        let Some(mut model) = models::identify(vid as u16, pid as u16, bcd) else { continue };
        if let Some(p) = proto.filter(|&p| p != model.proto && model.is_sino()) {
            model = models::MODELS.iter().find(|m| m.vid == vid as u16 && m.pid == pid as u16 && m.proto == p).unwrap_or(model);
        }
        let Some(name) = n.file_name() else { continue };
        let mut found = Found { hidraw: PathBuf::from("/dev").join(name), usb, bcd, model };
        // one dongle id, several mice: ask the mouse its CID / MID (OemDrv CheckPsd)
        if models::needs_psd(vid as u16, pid as u16) {
            if let Some((cid, mid)) = Device::open(&found).ok().and_then(|d| crate::compx::psd(&d)) {
                model = models::identify_psd(vid as u16, pid as u16, cid, mid).unwrap_or(model);
            }
            found.model = model;
        }
        // one id, dozens of CompX mice: the firmware's CID / MID names one of them, as the
        // "Mouse Drive Beta" driver does it (command 1, FormHomePage::GetDeviceInfo)
        if models::needs_compx_id(vid as u16, pid as u16) {
            let named = Device::open(&found).ok().and_then(|d| crate::compx::psd_via(&d, false))
                .map(|(cid, mid)| models::identify_compx(vid as u16, pid as u16, cid, mid))
                .unwrap_or_default();
            if !named.is_empty() {
                // the shells sharing a pair are offered together, the rest of the id dropped
                for m in named {
                    out.push(Found { model: m, ..found.clone() });
                }
                continue;
            }
        }
        // one id, dozens of keyboards: their password (KeyboardDrv / OemDrv GetPassword). The
        // password names one of them only when it answers and no other entry of the id shares it;
        // otherwise every candidate is listed and the selection dialog names the keyboard
        let pw_family = |m: &&models::Model| {
            m.vid == vid as u16 && m.pid == pid as u16
                && m.kb.is_some_and(|k| !k.byk && !k.xy && k.via.is_none() && k.hs.is_none() && k.jl.is_none() && !k.du && !k.mk && !k.mg)
        };
        if pw_family(&model) && models::MODELS.iter().filter(pw_family).count() > 1 {
            let pw = Device::open(&found).ok().and_then(|d| crate::kbd::psd(&d));
            let mut named = pw.map(|p| models::identify_kbds(vid as u16, pid as u16, p)).unwrap_or_default();
            if named.is_empty() {
                // no answer, or a password no entry carries: every keyboard of the id is a candidate
                named = models::MODELS.iter().filter(pw_family).collect();
            }
            // more than one interface of the keyboard can declare both reports; the one that
            // answered the password is the command interface, so it replaces one that only guessed
            let prev: Vec<usize> =
                out.iter().enumerate().filter(|(_, g)| g.usb == found.usb && pw_family(&&g.model)).map(|(i, _)| i).collect();
            if !prev.is_empty() {
                if prev.len() <= named.len() {
                    continue;
                }
                for i in prev.into_iter().rev() {
                    out.remove(i);
                }
            }
            for m in named {
                out.push(Found { model: m, ..found.clone() });
            }
            continue;
        }
        // HidServ: dozens of keyboards answer as 0c45:5004 and nothing tells them apart; one
        // entry per candidate, the device selection dialog lets the user name theirs. Jieli: the
        // candidates whose firmware name the keyboard answers (all of them without an answer)
        // duilib mice: a handful of ids for 15 mice; the selection dialog names the mouse
        // (xyui mice: one 2.4 GHz dongle id for all of them)
        // CDrvBY24G mice: M602-KS, M910-KS, M811-RGB-PRO and M690-PRO share 258a:002e / 002f
        // (old OemDrv mice without a CID / MID: M913, M915RGB-WL, M808-KS, M901P-KS on 25a7:fa08)
        // CompX mice: 3554:f55d / f55e / f5d5 serve dozens of products (M916-PRO-1K, M814W-WL,
        // M913-WL ...) and only their CID / MID tells them apart, which the registry does not
        // carry yet, so they are all listed too (issue #1)
        let same = |m: &&models::Model| m.proto == model.proto && m.bcd == model.bcd && m.vid == vid as u16 && (m.pid == pid as u16 || m.alt_pids.contains(&(pid as u16)));
        let shared = matches!(model.proto, models::Proto::Compx | models::Proto::CompxFeature)
            && model.bcd == (0, 0) && models::MODELS.iter().filter(same).count() > 1;
        if model.is_du() || model.is_xy() || model.is_mo() || model.is_dc() || model.proto == models::Proto::SinoBy24g || shared {
            for m in models::MODELS.iter().filter(same) {
                out.push(Found { model: m, ..found.clone() });
            }
            continue;
        }
        if model.kb.is_some_and(|k| k.hs.is_some() || k.jl.is_some() || k.du) {
            let same = |m: &&models::Model| m.vid == vid as u16 && (m.pid == pid as u16 || m.alt_pids.contains(&(pid as u16)));
            let name = if model.kb.is_some_and(|k| k.jl.is_some()) { Device::open(&found).ok().and_then(|d| crate::kbd::jl_identify(&d)) } else { None };
            let named = |m: &&models::Model| name.as_ref().is_none_or(|n| m.kb.and_then(|k| k.jl).is_some_and(|l| l.contains(&n.as_str())));
            let mut cands: Vec<&models::Model> =
                models::MODELS.iter().filter(|m| same(m) && m.kb.is_some_and(|k| k.hs.is_some() || k.jl.is_some() || k.du) && named(m)).collect();
            if cands.is_empty() {
                cands = models::MODELS.iter().filter(|m| same(m) && m.kb.is_some_and(|k| k.jl.is_some())).collect();
            }
            for m in cands {
                out.push(Found { model: m, ..found.clone() });
            }
            continue;
        }
        out.push(found);
    }
    out
}

/// The device to open without asking, out of everything `scan` found: the one on the USB port
/// already in use (its entry for the current model first), the only one plugged, or the model
/// picked last time if it is still the only entry carrying that key. None of those and the
/// selection window asks, which is what one USB id serving several products needs.
/// Which of the plugged devices the window is to work on.
///
/// `picked` is what the user chose before, by USB id, because one id is served by dozens of
/// registry entries and a mouse and a keyboard plugged together have their own answers: one key
/// for both of them had each device's choice undo the other's.
pub fn pick<'a>(
    found: &'a [Found],
    target: Option<&str>,
    cur: &models::Model,
    picked: &std::collections::HashMap<(u16, u16), String>,
) -> Option<&'a Found> {
    let chosen = |f: &Found| picked.get(&(f.model.vid, f.model.pid)).is_some_and(|k| k == f.model.key);
    if let Some(t) = target {
        let on = || found.iter().filter(|f| f.usb_name() == t);
        // the model in hand, else the one chosen for that id, else the first entry answering it
        if let Some(f) = on().find(|f| std::ptr::eq(f.model, cur)).or_else(|| on().find(|f| chosen(f))).or_else(|| on().next()) {
            return Some(f);
        }
    }
    if found.len() == 1 {
        return found.first();
    }
    let mut on = found.iter().filter(|f| chosen(f));
    let first = on.next()?;
    on.next().is_none().then_some(first)
}

pub struct Device {
    f: File,
    pub path: PathBuf,
    pub found: Found,
}

fn ioc(nr: u64, size: usize) -> u64 {
    (3u64 << 30) | ((size as u64) << 16) | ((b'H' as u64) << 8) | nr
}

impl Device {
    pub fn open(found: &Found) -> std::io::Result<Device> {
        let f = OpenOptions::new().read(true).write(true).open(&found.hidraw)?;
        Ok(Device { f, path: found.hidraw.clone(), found: found.clone() })
    }

    /// The single plugged mouse, or the one on `usb` (port name) when given.
    pub fn open_first(usb: Option<&str>) -> std::io::Result<Device> {
        Self::open_where(usb, |_| true)
    }

    /// The plugged device on that USB port, or, with none named, the first one `want` accepts
    /// and otherwise the first one at all. `--dongle-dump` asked for the mouse on the cable
    /// while the keyboard it was meant for was on its dongle (issue #2).
    pub fn open_where(usb: Option<&str>, want: impl Fn(&Found) -> bool) -> std::io::Result<Device> {
        let all = scan();
        // one id is served by dozens of entries: among those a port answers with, take the one
        // the user chose in the window, so the command line reports the same model it does
        let picked = crate::model::picked(&crate::model::config_dir());
        let chosen = |f: &Found| picked.get(&(f.model.vid, f.model.pid)).is_some_and(|k| k == f.model.key);
        let f = match usb {
            Some(u) => {
                let on = || all.iter().filter(|f| f.usb_name() == u);
                on().find(|f| chosen(f) && want(f)).or_else(|| on().find(|f| want(f))).or_else(|| on().next())
            }
            None => all
                .iter()
                .find(|f| chosen(f) && want(f))
                .or_else(|| all.iter().find(|f| want(f)))
                .or_else(|| all.first()),
        };
        // keyboards come through here too, so this does not say mouse
        Self::open(f.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no supported device connected"))?)
    }

    pub(crate) fn set_feature(&self, data: &[u8], size: usize) -> std::io::Result<()> {
        let mut buf = vec![0u8; size];
        buf[..data.len()].copy_from_slice(data);
        let r = unsafe { libc::ioctl(self.f.as_raw_fd(), ioc(0x06, size) as _, buf.as_mut_ptr()) };
        if r < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
    }

    pub(crate) fn get_feature(&self, id: u8, size: usize) -> std::io::Result<Vec<u8>> {
        let mut buf = vec![0u8; size];
        buf[0] = id;
        let r = unsafe { libc::ioctl(self.f.as_raw_fd(), ioc(0x07, size) as _, buf.as_mut_ptr()) };
        if r < 0 { Err(std::io::Error::last_os_error()) } else { Ok(buf) }
    }

    /// An output report through write(2) (CompX mice, compx.rs).
    pub(crate) fn write_report(&self, data: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        (&self.f).write_all(data)
    }

    /// The next input report, or None after `ms` milliseconds without one.
    pub(crate) fn read_report(&self, ms: i32) -> std::io::Result<Option<Vec<u8>>> {
        use std::io::Read;
        let mut fds = libc::pollfd { fd: self.f.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        if unsafe { libc::poll(&mut fds, 1, ms) } <= 0 {
            return Ok(None);
        }
        let mut buf = vec![0u8; 64];
        let n = (&self.f).read(&mut buf)?;
        buf.truncate(n);
        Ok(Some(buf))
    }

    /// The later builds' write: feature report 4 (256 bytes) carrying up to 248
    /// bytes, [04][f3][addr lo][addr hi][len][0 0 0][data] (RDCfg build 9b650769
    /// FUN_00450550 for a profile block, FUN_0044bab0 for a macro slot).
    pub fn write_bulk(&self, addr: u16, data: &[u8]) -> std::io::Result<()> {
        let mut pkt = vec![4, 0xf3, addr as u8, (addr >> 8) as u8, data.len() as u8, 0, 0, 0];
        pkt.extend_from_slice(&data[..data.len().min(248)]);
        self.set_feature(&pkt, 256)?;
        std::thread::sleep(std::time::Duration::from_millis(50));
        Ok(())
    }

    fn report(n: usize) -> (u8, usize) {
        if n <= 8 { (2, 16) } else { (3, 64) }
    }

    pub fn session(&self, open: bool) -> std::io::Result<()> {
        self.set_feature(&[2, 0xf5, if open { 0 } else { 1 }], 16)
    }

    pub fn commit(&self, mask: u8) -> std::io::Result<()> {
        self.set_feature(&[2, 0xf1, 2, mask], 16)
    }

    pub fn read(&self, mut addr: u16, mut n: usize) -> std::io::Result<Vec<u8>> {
        let mut out = Vec::with_capacity(n);
        while n > 0 {
            let k = n.min(56);
            let (id, size) = Self::report(k);
            let mut ok = None;
            for attempt in 1..=20u64 {
                self.set_feature(&[id, 0xf2, addr as u8, (addr >> 8) as u8, k as u8], size)?;
                std::thread::sleep(std::time::Duration::from_millis(4 * attempt));
                let r = self.get_feature(id, size)?;
                // the reply echoes the even start address; data begins at `addr`
                if r[1] == 0x08 && r[2] == (addr as u8 & 0xfe) && r[3].wrapping_sub(0x60) == (addr >> 8) as u8 {
                    ok = Some(r);
                    break;
                }
            }
            let r = ok.ok_or_else(|| std::io::Error::other(format!("no reply reading {addr:#06x}")))?;
            out.extend_from_slice(&r[8..8 + k]);
            addr += k as u16;
            n -= k;
        }
        Ok(out)
    }

    pub fn write(&self, mut addr: u16, mut data: &[u8]) -> std::io::Result<()> {
        while !data.is_empty() {
            let k = data.len().min(56);
            let (id, size) = Self::report(k);
            let mut pkt = vec![id, 0xf3, addr as u8, (addr >> 8) as u8, k as u8, 0, 0, 0];
            pkt.extend_from_slice(&data[..k]);
            self.set_feature(&pkt, size)?;
            std::thread::sleep(std::time::Duration::from_millis(8));
            addr += k as u16;
            data = &data[k..];
        }
        Ok(())
    }
}

/// Re-enumerates the mouse (USBDEVFS_RESET on its usbfs node, no root needed
/// when the desktop grants seat access). The firmware only adopts a new report
/// rate after re-enumeration, verified with 125/500/1000 Hz on the device.
pub fn usb_reset(found: &Found) -> std::io::Result<()> {
    let p = &found.usb;
    let id = |f: &str| std::fs::read_to_string(p.join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
    let (bus, dev): (u32, u32) = (id("busnum").parse().unwrap_or(0), id("devnum").parse().unwrap_or(0));
    let f = OpenOptions::new().read(true).write(true).open(format!("/dev/bus/usb/{bus:03}/{dev:03}"))?;
    const USBDEVFS_RESET: u64 = 0x5514;
    let r = unsafe { libc::ioctl(f.as_raw_fd(), USBDEVFS_RESET as _, 0) };
    if r < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

// ------------------------------------------------------------------ lighting
//
// Per profile at 0x449 + 8p: [R][G][B][mode][b4][b5][brightness 1-3]
// (verified visually on the device). b4/b5 are kept as the device holds them.

const LED: u16 = 0x449;
/// (mode, variant) the original driver writes for each UI tab: breathing,
/// neon, static, wave, trail, reactive, flash, off (hid.exe FUN_0040f7f0;
/// RDCfg FUN_00456d90 writes the same for its lighting variant 3).
const LED_MODE: [(u8, u8); 8] = [(1, 4), (1, 8), (1, 2), (2, 0), (6, 0), (7, 0), (1, 0x10), (0, 0)];
/// RDCfg FUN_00456d90, lighting variants 0-2 (no trail / reactive).
const LED_MODE_SIX: [(u8, u8); 8] = [(2, 1), (3, 1), (1, 1), (5, 1), (0xff, 0xff), (0xff, 0xff), (4, 1), (0, 0)];
/// Speed byte for low / mid / high (smaller = faster, verified on breathing).
const LED_SPEED: [u8; 3] = [8, 5, 2];

fn led_modes() -> &'static [(u8, u8); 8] {
    if models::current().led == 3 { &LED_MODE } else { &LED_MODE_SIX }
}

fn led_decode(led: &[u8; 7]) -> Option<(usize, u32, u8, u8)> {
    if models::current().led == 10 {
        // these bytes are fixed slots of the light block (`light10_block`)
        return None;
    }
    let six = models::current().led != 3;
    let mode = led_modes().iter().position(|&(m, v)| m == led[3] && (if six { m == 0 || v == led[5] } else { m != 1 || v == led[5] }))?;
    let color = (led[0] as u32) << 16 | (led[1] as u32) << 8 | led[2] as u32;
    let speed = match led[4] { 7.. => 0, 4..=6 => 1, _ => 2 };
    Some((mode, color, led[6].clamp(1, 3) - 1, speed))
}

// Lighting variant 10 (M728-AIR, RDCfg build 5194b908 FUN_00449730): one effect for the whole
// mouse, the driver's profile 1 settings, written as 0x32 bytes at 0x446 and committed with
// 02 f1 02 04. Byte 0 picks the effect: breathing 1, static 2, off 3 (the only three the
// driver's menu offers, FUN_0042c3b0). Then come fixed slots in the layout of `LED` that only
// take the effect's speed (first slot) and brightness (second slot); no colour.

const LIGHT10: u16 = 0x446;
const LIGHT10_LEN: usize = 0x32;
/// UI tab of effect byte 1, 2, 3.
const LIGHT10_MODES: [usize; 3] = [0, 2, 7];

/// The light block a variant-10 mouse gets for `p`'s lighting.
pub fn light10_block(p: &Profile) -> Vec<u8> {
    let mode = p.light_mode.min(7);
    let l = &p.lights[mode];
    let mut b = vec![0u8; LIGHT10_LEN];
    b[0] = LIGHT10_MODES.iter().position(|&m| m == mode).map_or(1, |i| i as u8 + 1);
    b[2..10].copy_from_slice(&[0x80, 0xff, 0, 0, 2, LED_SPEED[l.speed.min(2) as usize], 1, 3]);
    b[10..18].copy_from_slice(&[0x80, 0, 0, 0xff, 1, 5, 1, l.brightness.min(2) + 1]);
    b[18] = 0x80;
    b
}

/// Sets the lighting of `p` from the light block a variant-10 mouse holds.
pub fn apply_light10(cfg: &DeviceConfig, p: &mut Profile) {
    if models::current().led != 10 {
        return;
    }
    let Some((_, b)) = cfg.blocks.iter().find(|b| b.0 == LIGHT10 && b.1.len() == LIGHT10_LEN) else { return };
    let Some(&mode) = (b[0] as usize).checked_sub(1).and_then(|i| LIGHT10_MODES.get(i)) else { return };
    p.light_mode = mode;
    let l = &mut p.lights[mode];
    l.speed = match b[7] { 7.. => 0, 4..=6 => 1, _ => 2 };
    l.brightness = b[17].clamp(1, 3) - 1;
}

// ------------------------------------------------------------------ macros
//
// 0x478 + 200 * slot: 3-byte events [type][code][hi], zero terminated.
// type 0x84/0x04 key down/up (HID usage), 0x81/0x01 mouse button down/up,
// 0x06 delay in 10 ms units (16-bit LE). Bound with `91 SLOT|FLAGS LOOPS(u16)`:
// FLAGS 0x80 = repeat while held, 0x40 = repeat until pressed again (both with
// LOOPS 0xffff), otherwise play LOOPS times (hid.exe FUN_00413990; verified).

pub const MACRO_BASE: u16 = 0x478;
/// Bytes of a profile block the bulk models write at once (RDCfg's 0xaf).
pub const PROFILE_IMAGE: usize = 0xaf;
pub const MACRO_SLOT: usize = 200;
pub const MACRO_SLOTS: usize = 15;

fn mouse_code(name: &str) -> Option<u8> {
    match name {
        "Mouse Left" => Some(0x01),
        "Mouse Right" => Some(0x02),
        "Mouse Middle" => Some(0x04),
        _ => None,
    }
}

pub fn encode_macro(m: &Macro) -> Option<[u8; MACRO_SLOT]> {
    let mut out = [0u8; MACRO_SLOT];
    let mut n = 0;
    for st in &m.steps {
        let ev = match st.action {
            Action::Delay => {
                let u = ((st.ms + 5) / 10).clamp(1, 65535) as u16;
                [0x06, u as u8, (u >> 8) as u8]
            }
            Action::Down | Action::Up => {
                let down = if st.action == Action::Down { 0x80 } else { 0 };
                match mouse_code(&st.key) {
                    Some(b) => [0x01 | down, b, 0],
                    None => [0x04 | down, key_usage(&st.key)?, 0],
                }
            }
        };
        if n + 3 > MACRO_SLOT {
            return None;
        }
        out[n..n + 3].copy_from_slice(&ev);
        n += 3;
    }
    Some(out)
}

pub fn decode_macro(b: &[u8]) -> Vec<MacroStep> {
    let mut v = Vec::new();
    for e in b.chunks_exact(3) {
        let step = match e[0] {
            0x06 => MacroStep { action: Action::Delay, key: String::new(), ms: (e[1] as u32 | (e[2] as u32) << 8) * 10 },
            0x84 | 0x04 => MacroStep {
                action: if e[0] & 0x80 != 0 { Action::Down } else { Action::Up },
                key: usage_key(e[1]),
                ms: 0,
            },
            0x81 | 0x01 => MacroStep {
                action: if e[0] & 0x80 != 0 { Action::Down } else { Action::Up },
                key: match e[1] { 0x02 => "Mouse Right", 0x04 => "Mouse Middle", _ => "Mouse Left" }.into(),
                ms: 0,
            },
            _ => break,
        };
        v.push(step);
    }
    v
}

/// What the device holds for one profile (raw where the meaning is unknown).
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceProfile {
    pub stage: u8,
    pub stages: [[u8; 5]; 5],
    pub polling_ms: u8,
    /// one per model slot (models.rs), wheel up/down last
    pub buttons: Vec<[u8; 4]>,
    pub led: [u8; 7],
    /// bulk models: the whole profile block as read (`PROFILE_IMAGE` bytes from its
    /// base), rewritten in one piece; empty for the others
    pub image: Vec<u8>,
}

impl DeviceProfile {
    /// `image` with this profile's stage, DPI stages and buttons put in place.
    fn bulk_image(&self, model: &Model) -> Vec<u8> {
        let mut img = self.image.clone();
        img.resize(PROFILE_IMAGE, 0);
        img[2] = self.stage;
        for i in 0..5 {
            img[4 + 6 * i..9 + 6 * i].copy_from_slice(&self.stages[i]);
        }
        for (i, b) in self.buttons.iter().enumerate() {
            let o = model.slot(i).off as usize;
            if o + 4 <= PROFILE_IMAGE {
                img[o..o + 4].copy_from_slice(b);
            }
        }
        img
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceConfig {
    pub active: u8,
    pub profiles: Vec<DeviceProfile>,
    pub macros: Vec<[u8; MACRO_SLOT]>,
    /// Flash a protocol keeps outside the blocks above, as (address, bytes) to write: the CompX
    /// mice's macros, one per button at `compx::MACRO_AT + compx::MACRO_STRIDE * button`.
    pub blocks: Vec<(u16, Vec<u8>)>,
}

/// The two things a mouse changes behind the window's back, read on their own: the profile its
/// switch button selects and the DPI stage its DPI button steps through. Everything else in the
/// mouse only changes when this app writes it.
///
/// Reading the whole configuration once a second would be rude to the mouse and would fight
/// whatever is being edited, so this is the two bytes and nothing more.
pub fn read_live(d: &Device) -> std::io::Result<(u8, u8)> {
    if !matches!(d.found.model.proto, models::Proto::Holtek | models::Proto::HoltekBulk) {
        return Err(std::io::Error::other("this protocol is not read live yet"));
    }
    d.session(true)?;
    let r = (|| {
        let active = d.read(ACTIVE_PROFILE, 1)?[0].min(4);
        let stage = d.read(PROFILE_BASE[active as usize] + 2, 1)?[0];
        Ok((active, stage))
    })();
    let _ = d.session(false);
    r
}

pub fn read_config(d: &Device) -> std::io::Result<DeviceConfig> {
    if d.found.dongle().is_some() {
        return Err(std::io::Error::other(DONGLE_NOT_DECODED));
    }
    let model = d.found.model;
    if model.is_sino() {
        return crate::sino::read_config(d);
    }
    if model.is_compx() {
        return crate::compx::read_config(d);
    }
    if model.is_du() {
        return crate::du::read_config(d);
    }
    if model.is_xy() {
        return crate::xy::read_config(d);
    }
    if model.is_bd() {
        return crate::bd::read_config(d);
    }
    if model.is_mo() {
        return crate::mo::read_config(d);
    }
    if model.is_dc() {
        return crate::dc::read_config(d);
    }
    if model.is_px() {
        return crate::pxi::read_config(d);
    }
    d.session(true)?;
    let r = (|| {
        let active = d.read(ACTIVE_PROFILE, 1)?[0];
        let mut profiles = Vec::new();
        for (p, &base) in PROFILE_BASE.iter().enumerate() {
            let stage = d.read(base + 2, 1)?[0];
            let raw = d.read(base + 4, 30)?;
            let mut stages = [[0u8; 5]; 5];
            for i in 0..5 {
                stages[i].copy_from_slice(&raw[i * 6..i * 6 + 5]);
            }
            let polling_ms = d.read(POLLING + 2 * p as u16, 1)?[0];
            let mut buttons = Vec::new();
            for i in 0..model.slot_count() {
                let mut b = [0u8; 4];
                b.copy_from_slice(&d.read(base + model.slot(i).off, 4)?);
                buttons.push(b);
            }
            let mut led = [0u8; 7];
            led.copy_from_slice(&d.read(LED + 8 * p as u16, 7)?);
            let image = if model.is_bulk() { d.read(base, PROFILE_IMAGE)? } else { Vec::new() };
            profiles.push(DeviceProfile { stage, stages, polling_ms, buttons, led, image });
        }
        let mut macros = Vec::new();
        for s in 0..MACRO_SLOTS {
            let mut m = [0u8; MACRO_SLOT];
            m.copy_from_slice(&d.read(MACRO_BASE + (MACRO_SLOT * s) as u16, MACRO_SLOT)?);
            macros.push(m);
        }
        let blocks = if model.led == 10 { vec![(LIGHT10, d.read(LIGHT10, LIGHT10_LEN)?)] } else { Vec::new() };
        Ok(DeviceConfig { active, profiles, macros, blocks })
    })();
    d.session(false)?;
    r
}

/// Updates the UI profile from what the device holds. Macro buttons resolve
/// to the name of the macro stored in that slot (see `macros_from_device`).
pub fn apply_to_profile_with(dp: &DeviceProfile, p: &mut Profile, macros: &[Macro]) {
    let before = p.buttons.clone();
    apply_to_profile(dp, p);
    for (i, b) in dp.buttons.iter().enumerate() {
        // Sinowealth, duilib: the mouse is not asked which macro a key plays, the window knows
        let m = models::current();
        if b[0] == 0x70 && matches!(m.proto, models::Proto::Sino | models::Proto::SinoBy24g | models::Proto::Sino8832 | models::Proto::Sino8801) || matches!(b[0], 0x70 | 0x71) && m.is_du() || b[0] == 3 && m.is_bd() || m.is_px() && b[0] != 0xff && b[2] != 0 {
            if let (Some(f), Some(Func::Macro(name))) = (p.buttons.get_mut(i), before.get(i)) {
                *f = Func::Macro(name.clone());
            }
            continue;
        }
        if b[0] == 0x91 {
            let slot = b[1] & 0x3f;
            let name = macros.iter().find(|m| m.slot == Some(slot)).map(|m| m.name.clone());
            if let Some(b) = p.buttons.get_mut(i) {
                *b = Func::Macro(name.unwrap_or_else(|| format!("M801 #{}", slot as u32 + 1)));
            }
        }
    }
    if let Some((mode, color, bright, speed)) = led_decode(&dp.led) {
        p.light_mode = mode;
        let l = &mut p.lights[mode];
        l.color = color;
        l.brightness = bright;
        l.speed = speed;
    }
}

/// Names the buttons of a CompX mouse that play a macro after the macro it holds for them,
/// which the bytes of the button alone (`06 k cycles`) cannot say.
pub fn name_held_macros(cfg: &DeviceConfig, p: &mut Profile) {
    if !models::current().is_compx() {
        return;
    }
    let held = crate::compx::macros_held(cfg);
    for (i, b) in models::current().buttons.iter().enumerate() {
        if let (Some(f), Some((_, m))) = (p.buttons.get_mut(i), held.iter().find(|h| h.0 as u16 == b.off)) {
            if matches!(f, Func::Raw([6, ..])) {
                *f = Func::Macro(m.name.clone());
            }
        }
    }
}

/// Macros found on the mouse, merged with the app's list (names/options kept
/// for slots the app already knows).
pub fn macros_from_device(cfg: &DeviceConfig, known: &[Macro]) -> Vec<Macro> {
    let mut out: Vec<Macro> = known.iter().filter(|m| m.slot.is_none()).cloned().collect();
    for (s, raw) in cfg.macros.iter().enumerate() {
        let steps = decode_macro(raw);
        if steps.is_empty() {
            continue;
        }
        let mut m = known.iter().find(|m| m.slot == Some(s as u8)).cloned()
            .unwrap_or_else(|| Macro::new(&format!("M801 #{}", s + 1)));
        m.slot = Some(s as u8);
        m.steps = steps;
        // play mode/loops live in the button binding that points at the slot
        if let Some(b) = cfg.profiles.iter().flat_map(|p| p.buttons.iter()).find(|b| b[0] == 0x91 && b[1] & 0x3f == s as u8) {
            let loops = b[2] as u32 | (b[3] as u32) << 8;
            m.mode = if b[1] & 0x80 != 0 { PlayMode::WhileHeld } else if b[1] & 0x40 != 0 { PlayMode::Toggle } else { PlayMode::Loop };
            if m.mode == PlayMode::Loop {
                m.loops = loops.clamp(1, 255);
            }
        }
        out.push(m);
    }
    out.sort_by_key(|m| m.slot.unwrap_or(u8::MAX));
    // CompX: one macro per button, named on the mouse; the app's copy keeps its options
    for (_, held) in crate::compx::macros_held(cfg) {
        match out.iter_mut().find(|m| m.name == held.name) {
            Some(m) => (m.steps, m.mode, m.loops) = (held.steps, held.mode, held.loops),
            None => out.push(held),
        }
    }
    out
}

/// Updates the UI profile from what the device holds.
pub fn apply_to_profile(dp: &DeviceProfile, p: &mut Profile) {
    let m = models::current();
    p.dpi_stage = (dp.stage as usize).min(4);
    for i in 0..5 {
        let s = dp.stages[i];
        p.dpi_enabled[i] = s[0] != 0;
        p.dpi[i] = m.snap_dpi(m.dpi_decode(s[1] as u16 | (s[2] as u16) << 8) as i64);
    }
    p.polling = polling_decode(dp.polling_ms);
    p.buttons.resize(dp.buttons.len(), Func::Disabled);
    for (i, b) in dp.buttons.iter().enumerate() {
        p.buttons[i] = decode_func(*b).unwrap_or(Func::Raw(*b));
    }
    if m.is_compx() {
        crate::compx::lights_to_profile(m, &dp.image, p);
    }
    if m.is_du() {
        crate::du::lights_to_profile(m, &dp.image, p);
    }
    if matches!(m.proto, crate::models::Proto::Sino | crate::models::Proto::SinoBy24g) {
        crate::sino::lights_to_profile(m, &dp.image, p);
    }
    if m.proto == crate::models::Proto::Pixart {
        crate::pxi::lights_to_profile(&dp.led, p);
    }
    if m.proto == crate::models::Proto::Sino8832 {
        crate::sino::lights8832_to_profile(&dp.image, p);
    }
    if m.proto == crate::models::Proto::Sino8801 {
        crate::sino::lights8801_to_profile(&dp.image, p);
    }
}

/// Like `profile_to_device`, also encoding macro buttons and lighting.
pub fn profile_to_device_with(p: &Profile, current: &DeviceProfile, macros: &[Macro]) -> DeviceProfile {
    let mut d = profile_to_device(p, current);
    let model = models::current();
    if model.is_xy() {
        for (i, f) in p.buttons.iter().enumerate().take(d.buttons.len()) {
            if let Func::Macro(name) = f {
                if let Some((b, _)) = macros.iter().find(|m| &m.name == name).and_then(|m| crate::xy::macro_block(model, i, m)) {
                    d.buttons[i] = b;
                }
            }
        }
    }
    if model.is_dc() {
        for (i, f) in p.buttons.iter().enumerate().take(d.buttons.len()) {
            if let Func::Macro(name) = f {
                if let Some((b, _)) = macros.iter().position(|m| &m.name == name).and_then(|n| crate::dc::macro_key(n, &macros[n])) {
                    d.buttons[i] = b;
                }
            }
        }
    }
    if model.is_compx() || model.is_du() || model.is_bd() || model.is_px() || model.is_mo() || matches!(model.proto, models::Proto::Sino | models::Proto::SinoBy24g | models::Proto::Sino8832 | models::Proto::Sino8801) {
        for (i, f) in p.buttons.iter().enumerate().take(d.buttons.len()) {
            if let Func::Macro(name) = f {
                let Some(n) = macros.iter().position(|m| &m.name == name) else { continue };
                let b = if model.is_compx() {
                    crate::compx::macro_key(model, i, &macros[n])
                } else if model.is_du() {
                    crate::du::macro_key(n, &macros[n])
                } else if model.is_bd() {
                    crate::bd::macro_key(n, &macros[n])
                } else if model.is_px() {
                    crate::pxi::macro_key(n, &macros[n])
                } else if model.is_mo() {
                    crate::mo::macro_key(n, &macros[n])
                } else if matches!(model.proto, models::Proto::Sino8832 | models::Proto::Sino8801) {
                    crate::sino::macro80_key(model, n, &macros[n])
                } else {
                    crate::sino::macro_key(model, n, &macros[n])
                };
                if let Some(b) = b {
                    d.buttons[i] = b;
                }
            }
        }
    }
    // Sinowealth macros are not supported here
    let n = if models::current().has_wheel_rows() { d.buttons.len().min(p.buttons.len()) } else { 0 };
    for i in 0..n {
        if let Func::Macro(name) = &p.buttons[i] {
            if let Some(m) = macros.iter().find(|m| &m.name == name) {
                if let Some(slot) = m.slot {
                    d.buttons[i] = match m.mode {
                        PlayMode::WhileHeld => [0x91, slot | 0x80, 0xff, 0xff],
                        PlayMode::Toggle => [0x91, slot | 0x40, 0xff, 0xff],
                        PlayMode::Loop => {
                            let n = m.loops.clamp(1, 255) as u16;
                            [0x91, slot, n as u8, (n >> 8) as u8]
                        }
                    };
                }
            }
        }
    }
    let mode = p.light_mode.min(7);
    let l = &p.lights[mode];
    let want = (mode, l.color, l.brightness.min(2), l.speed.min(2));
    // variant 10 keeps its lighting in a block of its own (`light10_block`)
    let supported = models::current().led != 10 && models::current().light_modes().is_some_and(|ms| ms.contains(&mode));
    // keep the device bytes when the UI shows exactly what they mean
    if supported && led_decode(&current.led) != Some(want) {
        let (m, v) = led_modes()[mode];
        d.led = [(l.color >> 16) as u8, (l.color >> 8) as u8, l.color as u8, m, LED_SPEED[want.3 as usize], v, want.2 + 1];
    }
    d
}

/// What a protocol writes for the macros of `p` outside its settings (`DeviceConfig::blocks`),
/// and the light block of a lighting-variant-10 mouse.
pub fn macro_blocks(profiles: &[Profile], macros: &[Macro]) -> Vec<(u16, Vec<u8>)> {
    let model = models::current();
    if matches!(model.proto, models::Proto::Sino | models::Proto::SinoBy24g | models::Proto::Sino8832 | models::Proto::Sino8801) {
        // every macro a mode's key plays, by 0x80 + its place in the app's list (sino::macro_key,
        // sino::macro80_key)
        let mut v: Vec<(u16, Vec<u8>)> = Vec::new();
        for p in profiles.iter().take(model.modes.max(1) as usize) {
            for f in &p.buttons {
                let Func::Macro(name) = f else { continue };
                let Some(n) = macros.iter().position(|m| &m.name == name) else { continue };
                if n < 0x80 && v.iter().all(|b| b.0 != 0x80 + n as u16) {
                    let rec = if matches!(model.proto, models::Proto::Sino8832 | models::Proto::Sino8801) {
                        crate::sino::macro80(model, &macros[n]).map(|r| r.0.to_vec())
                    } else {
                        crate::sino::macro_acts(model, &macros[n]).map(|a| crate::sino::macro_record(&a))
                    };
                    if let Some(rec) = rec {
                        v.push((0x80 + n as u16, rec));
                    }
                }
            }
        }
        return v;
    }
    if model.is_dc() {
        // the record of every macro a profile's button plays, by 0x80 + its place in the list
        let mut v: Vec<(u16, Vec<u8>)> = Vec::new();
        for f in profiles.iter().flat_map(|p| &p.buttons) {
            let Func::Macro(name) = f else { continue };
            let Some(n) = macros.iter().position(|m| &m.name == name) else { continue };
            if let Some((_, b)) = crate::dc::macro_key(n, &macros[n]) {
                if v.iter().all(|x| x.0 != b.0) {
                    v.push(b);
                }
            }
        }
        return v;
    }
    if model.is_mo() {
        // the events of every macro a key plays, by 0x80 + its place in the list (mo::macro_key)
        let mut v: Vec<(u16, Vec<u8>)> = Vec::new();
        for f in profiles.iter().flat_map(|p| &p.buttons) {
            let Func::Macro(name) = f else { continue };
            let Some(n) = macros.iter().position(|m| &m.name == name).filter(|&n| n < 0x80) else { continue };
            if let Some(e) = crate::mo::macro_events(&macros[n]).filter(|_| v.iter().all(|b| b.0 != 0x80 + n as u16)) {
                v.push((0x80 + n as u16, e));
            }
        }
        return v;
    }
    if model.led == 10 {
        // not a macro: the light block, from profile 1 as the driver keeps it
        return profiles.first().map_or(Vec::new(), |p| vec![(LIGHT10, light10_block(p))]);
    }
    if model.is_xy() {
        // one block a macro key, sent for the UI's current profile (xy::write_config)
        return profiles.first().map_or(Vec::new(), |p| {
            p.buttons.iter().enumerate().filter_map(|(i, f)| match f {
                Func::Macro(name) => macros.iter().find(|m| &m.name == name).and_then(|m| crate::xy::macro_block(model, i, m)).map(|b| b.1),
                _ => None,
            }).collect()
        });
    }
    if model.is_px() {
        // one macro area for the three profiles
        let mut v: Vec<(u16, Vec<u8>)> = Vec::new();
        for f in profiles.iter().take(3).flat_map(|p| &p.buttons) {
            let Func::Macro(name) = f else { continue };
            let Some(n) = macros.iter().position(|m| &m.name == name) else { continue };
            if v.iter().all(|b| b.0 != 0x80 + n as u16) {
                v.extend(crate::pxi::macro_block(n, &macros[n]));
            }
        }
        return v;
    }
    if model.is_du() || model.is_bd() {
        // the mouse holds the active profile's keys (du::read_config, bd::read_config)
        let mut v: Vec<(u16, Vec<u8>)> = Vec::new();
        for f in profiles.first().map_or(&[][..], |p| &p.buttons[..]) {
            let Func::Macro(name) = f else { continue };
            let Some(n) = macros.iter().position(|m| &m.name == name) else { continue };
            if v.iter().all(|b| b.0 != 0x80 + n as u16) {
                v.extend(if model.is_du() { crate::du::macro_block(n, &macros[n]) } else { crate::bd::macro_block(n, &macros[n]) });
            }
        }
        return v;
    }
    if !model.is_compx() {
        return Vec::new();
    }
    let Some(p) = profiles.first() else { return Vec::new() };
    p.buttons
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match f {
            Func::Macro(name) => macros.iter().find(|m| &m.name == name).and_then(|m| crate::compx::macro_block(model, i, m)),
            _ => None,
        })
        .collect()
}

/// Assigns free slots to macros that have none and returns the slot images.
pub fn macros_to_device(macros: &mut [Macro], current: &[[u8; MACRO_SLOT]]) -> Vec<[u8; MACRO_SLOT]> {
    let mut out = current.to_vec();
    let mut used: Vec<u8> = macros.iter().filter_map(|m| m.slot).collect();
    for m in macros.iter_mut() {
        if m.slot.is_none() {
            if let Some(free) = (0..MACRO_SLOTS as u8).find(|s| !used.contains(s) && decode_macro(&current[*s as usize]).is_empty()) {
                m.slot = Some(free);
                used.push(free);
            }
        }
        if let Some(s) = m.slot {
            // unchanged macros keep their exact bytes (incl. anything past the terminator)
            if decode_macro(&current[s as usize]) == m.steps {
                continue;
            }
            if let Some(img) = encode_macro(m) {
                out[s as usize] = img;
            }
        }
    }
    out
}

/// Device bytes for a UI profile; functions the firmware encoding is unknown for
/// keep the bytes currently on the device.
pub fn profile_to_device(p: &Profile, current: &DeviceProfile) -> DeviceProfile {
    let model = models::current();
    let mut d = current.clone();
    d.stage = p.dpi_stage as u8;
    for i in 0..5 {
        let v = model.dpi_encode(p.dpi[i]);
        d.stages[i] = [p.dpi_enabled[i] as u8, v as u8, (v >> 8) as u8, v as u8, (v >> 8) as u8];
    }
    d.polling_ms = polling_encode(p.polling);
    for i in 0..d.buttons.len().min(p.buttons.len()) {
        if let Some(b) = encode_func(&p.buttons[i]) {
            d.buttons[i] = b;
        }
    }
    if model.is_compx() {
        crate::compx::lights_from_profile(model, p, &mut d.image);
    }
    if model.is_du() {
        crate::du::lights_from_profile(model, p, &mut d.image);
    }
    if matches!(model.proto, crate::models::Proto::Sino | crate::models::Proto::SinoBy24g) {
        crate::sino::lights_from_profile(model, p, &mut d.image);
    }
    if model.is_xy() {
        crate::xy::lights_from_profile(model, p, &mut d.image);
    }
    if model.is_dc() {
        crate::dc::lights_from_profile(p, &mut d.image);
    }
    if model.is_mo() {
        crate::mo::lights_from_profile(model, p, &mut d.image);
    }
    if model.proto == crate::models::Proto::Pixart {
        crate::pxi::lights_from_profile(p, &mut d.led);
    }
    if model.proto == crate::models::Proto::Sino8832 {
        crate::sino::lights8832_from_profile(p, &mut d.image);
    }
    if model.proto == crate::models::Proto::Sino8801 {
        crate::sino::lights8801_from_profile(p, &mut d.image);
    }
    d
}

/// Waits for, then holds while the returned file stays open, the right to talk to
/// the devices: the window and the background mode must not interleave their
/// request/reply feature reports. None when the lock file can not be created.
pub fn exclusive() -> Option<File> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let f = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("dragonize-device.lock")).ok()?;
    unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) };
    Some(f)
}

/// Touched by the background mode after it wrote a profile: an open window reads
/// the mouse again (the re-enumeration keeps the same hidraw node).
pub fn applied_mark() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("dragonize-applied")
}

/// What the device holds after `new` is written: on single-live-profile firmware
/// block 1 carries a copy of the selected profile.
pub fn live_image(model: &Model, new: &DeviceConfig) -> DeviceConfig {
    let mut new = new.clone();
    if model.single_live_profile() && new.active != 0 {
        new.profiles[0] = new.profiles[new.active as usize].clone();
    }
    if model.led == 10 {
        // the light block covers the lighting bytes of all five profiles
        if let Some((_, b)) = new.blocks.iter().find(|b| b.0 == LIGHT10 && b.1.len() == LIGHT10_LEN) {
            let b = b.clone();
            for (p, dp) in new.profiles.iter_mut().enumerate() {
                let o = (LED + 8 * p as u16 - LIGHT10) as usize;
                dp.led.copy_from_slice(&b[o..o + 7]);
            }
        }
    }
    new
}

/// The Apply path, also run by the background mode when the mouse's profile
/// button is pressed: (re)open + read, write only the changed fields (verified),
/// re-enumerate the mouse, reopen it. `phase` reports progress (0 open, 1 write,
/// 2 reconnect). With `skip_same` nothing is written or reset when the mouse
/// already holds this configuration.
pub fn apply_profiles(
    usb: Option<&str>,
    profiles: &[Profile],
    macros: &mut Vec<Macro>,
    active: u8,
    skip_same: bool,
    phase: &dyn Fn(u8),
) -> Result<(Device, DeviceConfig), String> {
    let reopen = || -> Result<(Device, DeviceConfig), String> {
        let mut last = String::from("mouse not connected");
        for _ in 0..60 {
            match Device::open_first(usb).and_then(|d| read_config(&d).map(|c| (d, c))) {
                Ok(dc) => return Ok(dc),
                Err(e) => last = e.to_string(),
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err(last)
    };
    let _excl = exclusive();
    phase(0);
    let (d, current) = reopen()?;
    phase(1);
    let images = macros_to_device(macros, &current.macros);
    let new = DeviceConfig {
        active,
        profiles: (0..5).map(|i| profile_to_device_with(&profiles[i], &current.profiles[i], macros)).collect(),
        macros: images,
        blocks: macro_blocks(profiles, macros),
    };
    if skip_same && !d.found.model.write_only() && live_image(d.found.model, &new) == current {
        return Ok((d, current));
    }
    write_config(&d, &new, &current).map_err(|e| e.to_string())?;
    phase(2);
    let found = d.found.clone();
    drop(d);
    if found.model.write_only() {
        return Ok((Device::open(&found).map_err(|e| e.to_string())?, current));
    }
    // BYDUI mice answer every command: no re-enumeration needed
    if !found.model.is_bd() {
        usb_reset(&found).map_err(|e| e.to_string())?;
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    reopen()
}

/// Writes only what differs from `current`, then commits and reads back.
pub fn write_config(d: &Device, new: &DeviceConfig, current: &DeviceConfig) -> std::io::Result<DeviceConfig> {
    let model = d.found.model;
    if model.is_sino() {
        return crate::sino::write_config(d, new, current);
    }
    if model.is_compx() {
        return crate::compx::write_config(d, new, current);
    }
    if model.is_du() {
        return crate::du::write_config(d, new, current);
    }
    if model.is_xy() {
        return crate::xy::write_config(d, new, current);
    }
    if model.is_bd() {
        return crate::bd::write_config(d, new, current);
    }
    if model.is_mo() {
        return crate::mo::write_config(d, new, current);
    }
    if model.is_dc() {
        return crate::dc::write_config(d, new, current);
    }
    if model.is_px() {
        return crate::pxi::write_config(d, new, current);
    }
    let mut new = new.clone();
    // blocks left out are kept as the device holds them
    for b in &current.blocks {
        if new.blocks.iter().all(|n| n.0 != b.0) {
            new.blocks.push(b.clone());
        }
    }
    let mut new = live_image(model, &new);
    if model.is_bulk() {
        for n in new.profiles.iter_mut() {
            n.image = n.bulk_image(model);
        }
    }
    let new = &new;
    d.session(true)?;
    let r = (|| -> std::io::Result<()> {
        let mut mask = 0u8;
        for (p, &base) in PROFILE_BASE.iter().enumerate() {
            let (n, c) = (&new.profiles[p], &current.profiles[p]);
            if model.is_bulk() {
                // these firmwares take a profile block only whole, as RDCfg sends it
                if n.image != c.image {
                    d.write_bulk(base, &n.image)?;
                    mask |= 0x10 | 0x04;
                }
            } else if n.stage != c.stage {
                d.write(base + 2, &[n.stage])?;
                mask |= 0x10;
            }
            for i in 0..5 {
                if !model.is_bulk() && n.stages[i] != c.stages[i] {
                    d.write(base + 4 + 6 * i as u16, &n.stages[i])?;
                    mask |= 0x10;
                }
            }
            if n.polling_ms != c.polling_ms {
                d.write(POLLING + 2 * p as u16, &[n.polling_ms])?;
                mask |= 0x02;
            }
            for i in 0..n.buttons.len().min(c.buttons.len()) {
                if !model.is_bulk() && n.buttons[i] != c.buttons[i] {
                    d.write(base + model.slot(i).off, &n.buttons[i])?;
                    mask |= 0x04;
                }
            }
            // variant 10 writes these bytes with its light block
            if model.led != 10 && n.led != c.led {
                d.write(LED + 8 * p as u16, &n.led)?;
                mask |= 0x04 | 0x02;
            }
        }
        for (s, img) in new.macros.iter().enumerate() {
            if img != &current.macros[s] {
                if model.is_bulk() {
                    d.write_bulk(MACRO_BASE + (MACRO_SLOT * s) as u16, img)?;
                } else {
                    d.write(MACRO_BASE + (MACRO_SLOT * s) as u16, img)?;
                }
                mask |= 0x08;
            }
        }
        for b in &new.blocks {
            if !current.blocks.contains(b) {
                d.write(b.0, &b.1)?;
                mask |= 0x04;
            }
        }
        if new.active != current.active {
            d.write(ACTIVE_PROFILE, &[new.active, 0])?;
            mask |= 0x01;
        }
        for bit in [0x02, 0x10, 0x01, 0x04, 0x08] {
            if mask & bit != 0 {
                d.commit(bit)?;
            }
        }
        Ok(())
    })();
    d.session(false)?;
    r?;
    let back = read_config(d)?;
    if &back != new {
        return Err(std::io::Error::other("read-back differs from what was written"));
    }
    Ok(back)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_registers_match_device_captures() {
        assert_eq!(dpi_encode(500), 0x0b);
        assert_eq!(dpi_encode(800), 0x12);
        assert_eq!(dpi_encode(1000), 0x16);
        assert_eq!(dpi_encode(1300), 0x1d);
        assert_eq!(dpi_encode(2000), 0x2d);
        assert_eq!(dpi_encode(3000), 0x43);
        assert_eq!(dpi_encode(6200), 0x8c);
        assert_eq!(dpi_encode(8000), 0x15a);
        assert_eq!(dpi_encode(11800), 0x185);
        for cpi in [500, 800, 1000, 1300, 2000, 3000, 6200, 8000, 11800, 12400] {
            assert_eq!(dpi_decode(dpi_encode(cpi)), cpi, "{cpi}");
        }
    }

        /// Every key this protocol can name, not the three the older test spot-checks.
    ///
    /// 59 products speak Holtek, more than any other mouse protocol here, and a key that
    /// encodes to the wrong usage puts the wrong key on the mouse: it obeys, and what it was
    /// told is wrong. The usages are swept rather than sampled because a single bad row in
    /// the table is exactly what sampling walks past.
    #[test]
    fn every_key_this_protocol_names_reads_back_as_itself() {
        let mut n = 0;
        for u in 1..=0xffu8 {
            let name = usage_key(u);
            // usage_key answers for everything; only the ones it gives a real name to are
            // offered in the menu, and only those have to survive the trip
            let Some(back) = key_usage(&name) else { continue };
            if back != u {
                // two usages can share a name (the keypad's digits); the trip still has to
                // land on a key that means the same thing
                assert_eq!(usage_key(back), name, "usage {u:#x} and {back:#x} disagree on {name}");
                continue;
            }
            let f = Func::Key(name.clone());
            let b = encode_func(&f).unwrap_or_else(|| panic!("{name} ({u:#x}) does not encode"));
            // The one ambiguity in the whole space, and it is the vendor's, not a fault here.
            // Advanced item 12 is the driver's Search shortcut and hid.exe implements it as
            // VK_F3, so its code IS the plain F3 code. The same bytes reach the mouse either
            // way and it sends F3 either way; only the label the app reads back differs.
            // Nothing to repair on the wire, so it is named here rather than papered over.
            if u == 0x3c {
                assert_eq!(b, ADVANCED_CODES[11], "F3 no longer shares Advanced 12's code");
                continue;
            }
            assert_eq!(decode_func(b), Some(f), "{name} ({u:#x}) wrote {b:?}");
            n += 1;
        }
        assert!(n >= 80, "only {n} keys round-tripped, the table must have shrunk");
    }

    /// Every media key the menu offers, for the same reason.
    #[test]
    fn every_media_key_reads_back_as_itself() {
        let mut n = 0;
        for i in 1..=crate::du::MEDIA.len() as u8 {
            let f = Func::Media(i);
            if let Some(b) = encode_func(&f) {
                assert_eq!(decode_func(b), Some(f), "media {i} wrote {b:?}");
                n += 1;
            }
        }
        assert_eq!(n, crate::du::MEDIA.len(), "a media key stopped encoding");
    }

#[test]
    fn button_codes_round_trip() {
        for f in [Func::Click, Func::Menu, Func::Middle, Func::Back, Func::Forward, Func::Key("J".into()),
            Func::Key("7".into()), Func::Media(5), Func::Dpi(1), Func::Dpi(2), Func::Dpi(3), Func::ProfileSwitch,
            Func::ScrollUp, Func::ScrollDown, Func::Disabled] {
            assert_eq!(decode_func(encode_func(&f).unwrap()).unwrap(), f);
        }
        // values read from the user's mouse
        assert_eq!(decode_func([0x90, 0, 0x24, 0]), Some(Func::Key("7".into())));
        assert_eq!(decode_func([0x90, 0, 0x0d, 0]), Some(Func::Key("J".into())));
        assert_eq!(decode_func([0x90, 0, 0xe2, 0]), Some(Func::Key("LAlt".into())));
        assert_eq!(decode_func([0x91, 0, 1, 0]), None); // macro: resolved by apply_to_profile_with
    }

    #[test]
    fn original_table_codes() {
        assert_eq!(encode_func(&Func::Combo("CTRL+SHIFT+Escape".into())), Some([0x8f, 0x03, 0x29, 0]));
        assert_eq!(encode_func(&Func::Basic(2)), Some([0x8f, 0x01, 0x06, 0]));
        assert_eq!(encode_func(&Func::Advanced(1)), Some([0x8f, 0x04, 0x2b, 0]));
        assert_eq!(encode_func(&Func::Advanced(7)), Some([0x8e, 0x01, 0x96, 0x01]));
        assert_eq!(encode_func(&Func::Advanced(14)), Some([0x8e, 0x01, 0x8a, 0x01]));
        // the original driver's software-only codes still read back
        assert_eq!(decode_func([0x8e, 0x01, 0xff, 0x12]), Some(Func::Basic(2)));
        assert_eq!(decode_func([0x8e, 0x01, 0xff, 0x1f]), Some(Func::Advanced(7)));
        assert_eq!(encode_func(&Func::Media(1)), Some([0x8e, 0x01, 0xcd, 0]));
        assert_eq!(encode_func(&Func::Rate(2)), Some([0x98, 0, 0, 0]));
        assert_eq!(encode_func(&Func::LightSwitch), Some([0x9b, 0x04, 0, 0]));
        let mid = FireKey { target: 2, key: String::new(), times: 3, delay_ms: 10 };
        assert_eq!(encode_func(&Func::FireKey(mid)), Some([0x99, 0x84, 3, 1]));
        for f in [Func::Combo("CTRL+SHIFT+C".into()), Func::Basic(8), Func::Advanced(7), Func::Media(7), Func::Rate(1), Func::LightSwitch] {
            assert_eq!(decode_func(encode_func(&f).unwrap()), Some(f));
        }
        // the user's profile 4 button 4 (`99 01 90 00`) stays raw
        assert_eq!(decode_func([0x99, 0x01, 0x90, 0]), None);
    }

    /// The M728-AIR's light block is the 0x32 bytes RDCfg build 5194b908 sends at 0x446
    /// (FUN_00449730), and reads back into the same effect.
    #[test]
    fn light10_follows_the_driver() {
        models::set_current(models::by_key("m728-air").unwrap());
        let mut p = Profile::default();
        p.light_mode = 2; // static
        p.lights[2].speed = 1;
        p.lights[2].brightness = 1;
        let b = light10_block(&p);
        let mut want = vec![0u8; 0x32];
        want[..19].copy_from_slice(&[2, 0, 0x80, 0xff, 0, 0, 2, 5, 1, 3, 0x80, 0, 0, 0xff, 1, 5, 1, 2, 0x80]);
        assert_eq!(b, want);
        p.light_mode = 7;
        assert_eq!(light10_block(&p)[0], 3);
        p.light_mode = 0;
        assert_eq!(light10_block(&p)[0], 1);
        p.light_mode = 2;
        // read back
        let cur = DeviceProfile { stage: 0, stages: [[0; 5]; 5], polling_ms: 1, buttons: vec![[0; 4]; 9], led: [0; 7], image: Vec::new() };
        let cfg = DeviceConfig { active: 0, profiles: vec![cur.clone(); 5], macros: Vec::new(), blocks: macro_blocks(std::slice::from_ref(&p), &[]) };
        let mut q = Profile::default();
        apply_light10(&cfg, &mut q);
        assert_eq!((q.light_mode, q.lights[2].speed, q.lights[2].brightness), (2, 1, 1));
        // the profiles' lighting bytes are slots of the block, and the profile path leaves them
        let live = live_image(models::current(), &cfg);
        assert_eq!(live.profiles[0].led, [0xff, 0, 0, 2, 5, 1, 3]);
        assert_eq!(live.profiles[1].led, [0, 0, 0xff, 1, 5, 1, 2]);
        assert_eq!(live.profiles[2].led, [0; 7]);
        assert_eq!(profile_to_device_with(&p, &cur, &[]).led, [0; 7]);
    }

    #[test]
    fn lighting_and_macro_flags() {
        let mut p = Profile::default();
        p.light_mode = 2; // static
        p.lights[2].color = 0xff0000;
        p.lights[2].brightness = 2;
        let cur = DeviceProfile { stage: 0, stages: [[0; 5]; 5], polling_ms: 1, buttons: vec![[0; 4]; 11], led: [0, 0xff, 0xff, 2, 8, 0, 3], image: Vec::new() };
        assert_eq!(profile_to_device_with(&p, &cur, &[]).led, [0xff, 0, 0, 1, 8, 2, 3]);
        let mut m = Macro::new("m");
        m.slot = Some(5);
        m.mode = PlayMode::WhileHeld;
        p.buttons[8] = Func::Macro("m".into());
        assert_eq!(profile_to_device_with(&p, &cur, &[m.clone()]).buttons[8], [0x91, 0x85, 0xff, 0xff]);
        m.mode = PlayMode::Toggle;
        assert_eq!(profile_to_device_with(&p, &cur, &[m.clone()]).buttons[8], [0x91, 0x45, 0xff, 0xff]);
        m.mode = PlayMode::Loop;
        m.loops = 3;
        assert_eq!(profile_to_device_with(&p, &cur, &[m]).buttons[8], [0x91, 0x05, 3, 0]);
    }

    #[test]
    fn bulk_profile_image_matches_rdcfg_packet() {
        // M718-AIR build (9b650769) FUN_00450550, run in EmuCall: stage 2 selected,
        // stage 0 = [7, 0x11, 0, 0x22, 0], buttons from +0x42, wheel at +0x9a
        let m = models::by_key("m718-air").unwrap();
        assert!(m.is_bulk());
        let mut img = vec![0u8; PROFILE_IMAGE];
        img[0] = 5;
        let p = DeviceProfile {
            stage: 2,
            stages: [[7, 0x11, 0, 0x22, 0], [1, 0x33, 0, 0x44, 0], [1, 0x55, 0, 0x66, 0], [1, 0x77, 0, 0x48, 1], [1, 0x59, 1, 0x6a, 1]],
            polling_ms: 1,
            buttons: (0..m.slot_count() as u8).map(|i| [1, i, 0, 0]).collect(),
            led: [0; 7],
            image: img,
        };
        let out = p.bulk_image(m);
        assert_eq!(&out[..34], &[5, 0, 2, 0, 7, 0x11, 0, 0x22, 0, 0, 1, 0x33, 0, 0x44, 0, 0, 1, 0x55, 0, 0x66, 0, 0,
            1, 0x77, 0, 0x48, 1, 0, 1, 0x59, 1, 0x6a, 1, 0]);
        assert_eq!(&out[0x42..0x4a], &[1, 0, 0, 0, 1, 1, 0, 0]);
        assert_eq!(&out[0x9a..0xa2], &[1, 7, 0, 0, 1, 8, 0, 0]);
    }

    #[test]
    fn macro_slot_round_trip_matches_device_bytes() {
        // the user's macro in slot 1 (B down, 10 ms, B up, ...), as read from the mouse
        let raw = [0x84, 0x05, 0x00, 0x06, 0x01, 0x00, 0x04, 0x05, 0x00, 0x06, 0x01, 0x00, 0x84, 0x29, 0x00];
        let steps = decode_macro(&raw);
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0], MacroStep { action: Action::Down, key: "B".into(), ms: 0 });
        assert_eq!(steps[1].ms, 10);
        assert_eq!(steps[4].key, "Escape");
        let mut m = Macro::new("x");
        m.steps = steps;
        let enc = encode_macro(&m).unwrap();
        assert_eq!(&enc[..raw.len()], &raw[..]);
        assert!(enc[raw.len()..].iter().all(|b| *b == 0));
        // F13 + 500 ms, verified on the device (held 512 ms)
        m.steps = vec![
            MacroStep { action: Action::Down, key: "F13".into(), ms: 0 },
            MacroStep { action: Action::Delay, key: String::new(), ms: 500 },
            MacroStep { action: Action::Up, key: "F13".into(), ms: 0 },
        ];
        assert_eq!(&encode_macro(&m).unwrap()[..9], &[0x84, 0x68, 0, 0x06, 50, 0, 0x04, 0x68, 0]);
    }

    #[test]
    fn pick_takes_the_remembered_model_of_a_shared_id() {
        let m = |k: &str| crate::models::by_key(k).expect("entry");
        let f = |model: &'static crate::models::Model| Found {
            hidraw: PathBuf::from("/dev/hidraw0"),
            usb: PathBuf::from("/sys/bus/usb/devices/3-2"),
            bcd: 0,
            model,
        };
        let chose = |k: &str| {
            let e = m(k);
            std::collections::HashMap::from([((e.vid, e.pid), k.to_string())])
        };
        let none = std::collections::HashMap::new();
        // 3554:f55e lists 24 CompX mice: without a hint the selection window has to ask
        let found = vec![f(m("m814w-wl")), f(m("m916-pro-1k")), f(m("m913-wl"))];
        let cur = m("m912-rgb");
        assert!(pick(&found, None, cur, &none).is_none());
        // the one picked last time wins, and an unknown or absent key still asks
        assert_eq!(pick(&found, None, cur, &chose("m916-pro-1k")).map(|g| g.model.key), Some("m916-pro-1k"));
        assert!(pick(&found, None, cur, &chose("m998-std-1k")).is_none());
        // the port already in use wins over it, with the current model's entry first
        assert_eq!(pick(&found, Some("3-2"), m("m913-wl"), &chose("m814w-wl")).map(|g| g.model.key), Some("m913-wl"));
        // a model the user did choose beats the first entry answering that id
        assert_eq!(pick(&found, Some("3-2"), cur, &chose("m913-wl")).map(|g| g.model.key), Some("m913-wl"));
        assert_eq!(pick(&found, Some("3-2"), cur, &none).map(|g| g.model.key), Some("m814w-wl"));
        // the choice made for a keyboard says nothing about the mouse plugged beside it
        let two = vec![f(m("m814w-wl")), f(m("m916-pro-1k"))];
        assert!(pick(&two, None, cur, &chose("k552-rgb-1")).is_none());
        // one device plugged needs no hint at all
        assert_eq!(pick(&found[..1], None, cur, &none).map(|g| g.model.key), Some("m814w-wl"));
    }
}
