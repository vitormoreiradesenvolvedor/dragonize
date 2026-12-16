//! The wired protocol of the `Fw=24` keyboards (OemDrv.exe `CDevG5KB`, decompile of the
//! K686AK-RGB-PRO build de7646c7; tools/re/fleet/NOTES.md "CDevG5KB").
//!
//! Not every Sinowealth keyboard on the cable speaks the protocol of `kbd.rs`. That one is
//! `CDev916KB`, whose `FindHIDDevice` (FUN_00486600) keeps the interface declaring the
//! **0x408-byte** feature report 6. `CDevG5KB::FindHIDDevice` (FUN_0048a1d0) keeps another
//! one: usage page **0xff00** usage **1** with a feature report of **0x208 bytes**, and the
//! keyboard's `KB.ini [OPT] Fw` says which of the two the product is (24 = this one). On the
//! same firmware the 2.4 GHz dongle is `dg.rs`, a third transport over the same blocks.
//!
//! Everything goes through one 0x208-byte feature report (`AccessData` FUN_0048a580):
//!
//! ```text
//!   0      report id: 6 when Fw is 24, 9 otherwise
//!   1      command, a read being the write plus 0x80
//!   2      the command's argument (the layer, for instance)
//!   3      0
//!   4      number of packets, ceil(len / 512)
//!   5      index of this packet, 0 based
//!   6..8   bytes of payload in this packet, at most 512, little endian
//!   8..520 payload
//! ```
//!
//! A write is one `HidD_SetFeature` per packet; a read is the same packet followed by a
//! `HidD_GetFeature` of the same 0x208 bytes, the payload again at byte 8. The commands are
//! the virtuals of the class: 3 Matrix (the argument is the layer), 4 Led, 5 Macro, 6 Game,
//! 0x0a LedRgbTab, 0x0b ScreenParam, and 0x82 with argument 1 is `GetPassword` (FUN_0048b5a0),
//! the same six bytes the registry names the product by.
//!
//! Writing is not here. What a block holds is **not** decoded: `CDevG5KB::ApplySetting`
//! (FUN_0048cb20, filling the 0x80-byte Led block in FUN_0048c760) serialises the app's own
//! model, which is not the ProAddr / KeyAddr window `kbd.rs` writes on the cable. `dump` reads
//! the blocks as they are, so they can be decoded against a keyboard whose settings are known,
//! and until then one of these keyboards is named but not configured.
use crate::device::{Device, Found};

/// Bytes of one feature report, the report id included.
pub const PACKET: usize = 0x208;
/// Payload of one packet.
pub const CHUNK: usize = 0x200;
const HEAD: usize = 8;

/// The blocks of the class, by the command that writes one. A read is the write plus 0x80.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
/// Confirmed against the driver of the keyboard in issue #2 (`OemDrv.exe` build de7646c7), whose
/// senders each call its AccessData with the number below and a 20 ms settle: `SetLedRgbTab` with
/// 10, `SetMacro` with 5, `SetGame` with 6 and the block's index as the argument,
/// `SetScreenParam` with 0x0b. Reading is the same number past 0x80.
pub enum Cmd {
    /// key matrix of one layer, the argument being the layer
    Matrix = 3,
    /// the 0x80-byte configuration block, which is the lighting among the rest
    Led = 4,
    Macro = 5,
    /// the "game" block, the argument being its index
    Game = 6,
    /// the colour table
    RgbTab = 0x0a,
    ScreenParam = 0x0b,
}

/// Report id of this interface's command report, which is also whether it is one: the id the
/// driver computes from `Fw` (6 or 9) carrying a 0x208-byte feature report, on usage page
/// 0xff00 usage 1 (FUN_0048a1d0).
pub fn report(d: &crate::hid::Desc) -> Option<u8> {
    if !d.decl(0xff00, 1) {
        return None;
    }
    [6u8, 9].into_iter().find(|&id| d.len_of(id, crate::hid::Kind::Feat) == Some(PACKET))
}

/// The report id of a plugged keyboard's interface, when it is one of these.
pub fn of(f: &Found) -> Option<u8> {
    let rd = std::fs::read(f.hidraw_sys().join("device/report_descriptor")).ok()?;
    report(&crate::hid::Desc::of(&rd))
}

/// What the driver leaves the keyboard between one thing on the wire and the next.
///
/// `AccessData` (FUN_0048a580) waits this long before it sends a packet and again before it
/// reads the answer, and every block of this protocol is asked for with 20 (commands 8 and 0x0e
/// are asked for with 7, and this app sends neither). The wait before sending is the one that
/// matters: without it a request lands while the keyboard is still finishing the exchange
/// before it, and the answer that comes back belongs to neither.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(20);
pub(crate) fn settle() {
    std::thread::sleep(SETTLE);
}

pub(crate) fn packet(id: u8, cmd: u8, arg: u8, packets: u8, index: u8, data: &[u8]) -> Vec<u8> {
    let mut p = vec![0u8; PACKET];
    p[0] = id;
    p[1] = cmd;
    p[2] = arg;
    p[4] = packets;
    p[5] = index;
    p[6] = data.len() as u8;
    p[7] = (data.len() >> 8) as u8;
    p[HEAD..HEAD + data.len()].copy_from_slice(data);
    p
}

/// Reads `n` bytes of a block: one packet out per 512 bytes, each followed by the answer to the
/// same feature report (AccessData with the direction the driver calls 2).
/// Whether an answer's header is the one this request asked for, rather than the one still
/// sitting in the keyboard's buffer from the request before it.
///
/// The answer repeats the header it was asked with, and the command byte may or may not keep
/// the 0x80 that marks a read, so both are accepted.
fn echoes(r: &[u8], cmd: u8, arg: u8, index: u8) -> bool {
    r.len() > HEAD && (r[1] == cmd || r[1] == cmd & 0x7f) && r[2] == arg && r[5] == index
}

/// A block, or nothing.
///
/// `read_seen` hands back whatever the keyboard said even when it never answered the request
/// that was put to it, because `dump` is there to show exactly that. Everything else must not
/// have it: an answer that belongs to another request is not this block, and a caller that
/// cannot tell the difference will show it as settings, or write it back as them.
pub fn read(d: &Device, id: u8, cmd: u8, arg: u8, n: usize) -> std::io::Result<Vec<u8>> {
    let (b, heads) = read_seen(d, id, cmd, arg, n)?;
    match heads.iter().position(|(_, ok)| !ok) {
        Some(i) => Err(std::io::Error::other(format!(
            "the keyboard never answered this request: packet {i} came back as the answer to \
             another one"
        ))),
        None => Ok(b),
    }
}

/// `read`, also saying what each answer's header was and whether it was the right one.
///
/// The keyboard answers a feature request by leaving the answer in the report for the next
/// get, and it is not always ready twenty milliseconds later. Asking again rather than taking
/// whatever is there is what stops one block's answer being read as the next block's: in the
/// dump of issue #2 the password's answer came back as both the Led and the Game block.
///
/// If no answer ever echoes the request, the last one is used anyway, so a keyboard that does
/// not repeat its header reads exactly as it did before.
pub fn read_seen(d: &Device, id: u8, cmd: u8, arg: u8, n: usize) -> std::io::Result<(Vec<u8>, Vec<(Vec<u8>, bool)>)> {
    let packets = n.div_ceil(CHUNK).max(1) as u8;
    let mut out = Vec::with_capacity(n);
    let mut heads = Vec::new();
    for index in 0..packets {
        let len = (n - out.len()).min(CHUNK);
        settle();
        d.set_feature(&packet(id, cmd, arg, packets, index, &vec![0u8; len]), PACKET)?;
        let mut r = Vec::new();
        let mut ok = false;
        for _ in 0..5 {
            settle();
            r = d.get_feature(id, PACKET)?;
            ok = echoes(&r, cmd, arg, index);
            if ok {
                break;
            }
        }
        heads.push((r[..HEAD.min(r.len())].to_vec(), ok));
        out.extend_from_slice(&r[HEAD..HEAD + len]);
    }
    Ok((out, heads))
}

pub fn read_block(d: &Device, id: u8, c: Cmd, arg: u8, n: usize) -> std::io::Result<Vec<u8>> {
    read(d, id, c as u8 | 0x80, arg, n)
}

/// Write a block: one `SetFeature` a packet, with the command a read adds its 0x80 to, and no
/// answer to wait for (`AccessData` FUN_0048a580).
pub fn write_block(d: &Device, id: u8, c: Cmd, arg: u8, data: &[u8]) -> std::io::Result<()> {
    if data.is_empty() {
        return Err(std::io::Error::other("nothing to write"));
    }
    let packets = data.len().div_ceil(CHUNK) as u8;
    for (index, chunk) in data.chunks(CHUNK).enumerate() {
        settle();
        d.set_feature(&packet(id, c as u8, arg, packets, index as u8, chunk), PACKET)?;
    }
    Ok(())
}

/// The six-byte password of the keyboard (`GetPassword` FUN_0048b5a0: command 0x82, argument 1),
/// which is the one the registry names the product by, as `kbd::psd` reads it on the other
/// protocol and `dg::psd` on the dongle.
pub fn psd(d: &Device) -> Option<[u8; 6]> {
    let id = of(&d.found)?;
    let r = read(d, id, 0x82, 1, 6).ok()?;
    let mut p = [0u8; 6];
    p.copy_from_slice(&r);
    (p != [0; 6]).then_some(p)
}

/// Every block the keyboard will part with, as it sends them. The layout inside is not decoded,
/// so this is what `--kbd-dump` prints for a keyboard whose settings are known.
/// One entry of a Matrix block as the registry writes the same key (`KFunc::decode`).
///
/// The block holds four bytes a key, `[kind, modifier bits, 0, usage]`, and the registry holds
/// the same key as a little-endian u32 of `[kind, 0, modifiers, usage]`. A plain key is already
/// the same number in both. The two that are not:
///
/// * a modifier pressed on its own is a bit here (`00 02 00 00` for left shift) and the usage
///   0xe0 + that bit's place there (`06 00 00 e1`), which is what cost ten of the ninety-nine
///   keys when the dump in issue #2 was first scored against the registry;
/// * a media key is kind 2 here and kind 4 there, its 16-bit usage in the same two bytes
///   (`02 00 01 83` / `04 00 01 83`, the 0x183 of the media player);
/// * a mouse button is `01 n 01 00` here, n from 1, and `07 00 00 f0+n-1` there;
/// * the Fn key is kind 0x0d here and the bare 0x20 there.
///
/// Every one of these was checked against the driver itself rather than read off it: both of its
/// `keyinfo_to_hardware_code` (CDev916KB's FUN_004872f0, which is the registry's format, and
/// CDevG5KB's FUN_0048b7c0, which is this block's) were run under emulation over 67636 key
/// bindings (tools/re/emu/k2h.py), and the test against `g5_driver_keys.in` holds the result.
/// That run is what found the mouse buttons going out in the registry's own shape and the
/// two-byte media keys read back as the wrong key.
///
/// Anything else, which is the kinds 7 and 8 that only the Fn layer uses, is left as it is and
/// reads back as `KFunc::Raw`, since nothing here knows what it means yet.
/// The four bytes a keyboard holds for a key the registry holds as `v`, when they can be known.
///
/// `entry` is deliberately lossy: it folds a modifier held as a bit in byte 1 onto the usage
/// 0xe0 + its position, and a media key held as kind 2 onto kind 4, so that both come out as the
/// registry writes them. Folding cannot be undone in general, and a block entry whose kind is
/// itself 4 or 6 would come back through here as the wrong shape.
///
/// So this answers only where the block's own bytes can be reproduced, and `None` otherwise. A
/// key whose bytes cannot be reproduced is not written: the alternative is writing a guess into
/// a keyboard, and the one block of these that is understood was understood by checking it
/// against the keyboards of two reporters.
pub fn unentry(v: u32) -> Option<[u8; 4]> {
    let [a, b, c, d] = v.to_le_bytes();
    Some(match (a, b, c, d) {
        (0, 0, 0, 0) => [0, 0, 0, 0],
        // the bare `KFunc::Fn`
        (0x20, 0, 0, 0) => [0x0d, 0, 0, 0],
        (6, 0, 0, u) if (0xe0..=0xe7).contains(&u) => [0, 1 << (u - 0xe0), 0, 0],
        (0, 0, m, u) => [0, m, 0, u],
        (4, 0, hi, lo) => [2, 0, hi, lo],
        // left, right, middle, back, forward: `07 00 00 f0` is the registry's left button, and
        // passing it through as it is would put a kind 7 here, which is a Fn-layer function
        (7, 0, 0, u) if (0xf0..=0xf4).contains(&u) => [1, u - 0xef, 1, 0],
        (k, m, x, u) if !matches!(k, 0 | 2 | 4 | 6 | 0x0d | 0x20) => [k, m, x, u],
        _ => return None,
    })
}

/// A short slice is not an entry. `matrix` reads a block with `chunks(4)`, and a device that
/// answers a length that is not a multiple of four hands the last chunk in short: a keyboard
/// answering something unexpected is what issue #2 is about, and it must not take the window
/// down. Treated as the empty entry, which is what an unwritten slot holds anyway.
pub fn entry(e: &[u8]) -> u32 {
    let [Some(&kind), Some(&mods), Some(&x), Some(&usage)] = [e.first(), e.get(1), e.get(2), e.get(3)] else {
        return 0;
    };
    match (kind, mods, usage) {
        (0, 0, 0) => 0,
        // the Fn key, which the registry holds as the bare 0x20 `KFunc::Fn`
        (0x0d, 0, 0) => 0x20,
        (0, m, 0) if m.count_ones() == 1 => u32::from_le_bytes([6, 0, 0, 0xe0 + m.trailing_zeros() as u8]),
        (0, m, u) => u32::from_le_bytes([0, 0, m, u]),
        // the high byte of the usage is `x`: dropping it read the media player's 0x183 as 0x83
        (2, 0, u) => u32::from_le_bytes([4, 0, x, u]),
        (1, n @ 1..=5, 0) if x == 1 => u32::from_le_bytes([7, 0, 0, 0xef + n]),
        _ => u32::from_le_bytes([kind, mods, x, usage]),
    }
}

/// Byte of the Led block holding the mode the lighting is in.
const LIGHT_MODE: usize = 10;
/// Where that block's per-mode settings start: `ff ff` for the off mode, then two bytes a mode.
const LIGHT_TABLE: usize = 56;
/// Bytes of the Led block, which is the one the lighting lives in.
pub const LED_BLOCK: usize = 0x80;
/// The mode that is the lighting off, which keeps nothing of its own.
const OFF_MODE: u8 = 0;
/// What the colour nibble reads as on a mode set to a random colour (registry `Kbd::random`).
const RANDOM_COLOUR: u8 = 7;

/// What the registry calls each lighting mode of this keyboard.
///
/// A password does not always name one product: the K686-RGB-PRO and the K688-RGB-PRO both
/// answer `03 00 00 00 01 20`. So a mode is named only where every model the password could
/// name calls it the same thing, and the rest are left as numbers.
pub fn mode_names(models: &[&'static crate::models::Model]) -> Vec<(u8, &'static str)> {
    let tables: Vec<_> = models.iter().filter_map(|m| m.kb.map(|k| k.leds)).collect();
    let Some(first) = tables.first() else { return Vec::new() };
    first
        .iter()
        .filter(|o| tables.iter().all(|t| t.iter().any(|x| x.hw == o.hw && x.name == o.name)))
        .map(|o| (o.hw, o.name))
        .collect()
}

/// A setting as the block holds it. A value past the four steps the keyboard offers is printed
/// as it stands rather than dressed up as one of them.
fn step(v: u8) -> String {
    match v {
        0..=4 => format!("{v} of 4"),
        _ => format!("{v}, which is past the four steps"),
    }
}

/// Where a mode keeps its settings in the block.
///
/// The off mode has none: `FUN_0048c760` of the K686AK-RGB-PRO build de7646c7 writes `ff ff`
/// into bytes 56 and 57 and then fills one two-byte record from byte 58 for each mode of the
/// product's own list, in that list's order. So a mode is found by its place in the list and
/// not by its number. The two agree while the numbers run 1, 2, 3 with no gap, and part company
/// at the first one missing: on a keyboard whose list ends 18, 21, the entry of 21 is at byte
/// 94 and not at 98.
fn entry_of(names: &[(u8, &'static str)], mode: u8) -> Option<usize> {
    if mode == OFF_MODE {
        return None;
    }
    let k = names.iter().filter(|(hw, _)| *hw != OFF_MODE).position(|(hw, _)| *hw == mode)?;
    Some(LIGHT_TABLE + 2 + 2 * k)
}

/// What the Led block says about the lighting: which mode is on, and what each mode keeps for
/// itself.
///
/// Byte 10 is the mode, and from byte 58 each mode of the product's list has two bytes of its
/// own, `[brightness, speed << 4 | colour]`.
///
/// Worked out from a K686-PRO-SE in issue #2, one keystroke at a time. Its reporter stepped the
/// brightness down four times and dumped after each, and byte 62 of a keyboard on the third
/// mode of its list went 4, 3, 2, 1, 0 with the lights off at 0, matching what the keyboard
/// showed. Stepping the speed down moved only the high nibble of byte 63, through 0x47, 0x37,
/// 0x27, 0x17, 0x07. The registry holds `light` and `speed` as 0 to 4 for this product, which
/// is the range both moved through, and `random` as 7, which is what the low nibble reads as
/// on every mode set to a random colour.
///
/// He then named six modes off the keyboard and all six were the numbers the registry already
/// held, off 0, fixed on 1, respire 2, rainbow 3, flash away 4, ripples shining 7, so the modes
/// are named from the registry rather than guessed.
pub fn light(b: &[u8], names: &[(u8, &'static str)]) -> String {
    use std::fmt::Write;
    let Some(&mode) = b.get(LIGHT_MODE) else {
        return String::new();
    };
    let named = |m: u8| names.iter().find(|(hw, _)| *hw == m).map(|(_, n)| *n);
    let read = |m: u8| {
        let at = entry_of(names, m)?;
        match (b.get(at), b.get(at + 1)) {
            (Some(&bright), Some(&speed)) => Some((bright, speed)),
            _ => None,
        }
    };
    let colour = |c: u8| match c {
        RANDOM_COLOUR => "random".to_string(),
        _ => format!("{c}"),
    };

    let mut o = format!("  lighting: mode {mode}");
    if let Some(n) = named(mode) {
        let _ = write!(o, " ({n})");
    }
    match (mode == OFF_MODE, read(mode)) {
        (true, _) => {
            let _ = writeln!(o, ", which keeps no brightness or speed of its own");
        }
        (false, Some((bright, speed))) => {
            let _ = writeln!(
                o,
                ", brightness {}, speed {}, colour {}",
                step(bright),
                step(speed >> 4),
                colour(speed & 0xf)
            );
        }
        (false, None) => {
            let _ = writeln!(o, ", which this keyboard's list has no entry for");
            return o;
        }
    }

    if names.is_empty() {
        let _ = writeln!(o, "  the rest of the table cannot be read without the product's mode list");
        return o;
    }
    let _ = writeln!(o, "  every mode's own settings:");
    for &(hw, name) in names {
        let here = if hw == mode { " <- on" } else { "" };
        match read(hw) {
            None => {
                let _ = writeln!(o, "    mode {hw:2} {name}: no settings of its own{here}");
            }
            Some((bright, speed)) => {
                let _ = writeln!(
                    o,
                    "    mode {hw:2} {name}: brightness {}, speed {}, colour {}{here}",
                    step(bright),
                    step(speed >> 4),
                    colour(speed & 0xf)
                );
            }
        }
    }
    o
}

/// What a change to the lighting asks for. The mode is always set; the three settings are the
/// mode's own, and the ones left out are kept as the keyboard has them.
#[derive(Clone, Copy, Default, Debug)]
pub struct Light {
    pub mode: u8,
    pub brightness: Option<u8>,
    pub speed: Option<u8>,
    pub colour: Option<u8>,
}

/// Where a mode's entry is under every product the password could name.
///
/// One password does not always name one product, and two products do not always list their
/// modes the same way. Since an entry is found by its place in that list, the same mode number
/// can be a different byte on one product than on the other. Reading the wrong byte prints
/// something untrue; writing it changes a setting nobody asked for, so a write needs them all
/// to agree.
fn entry_agreed(models: &[&'static crate::models::Model], mode: u8) -> Option<usize> {
    let mut found = None;
    for m in models {
        let names: Vec<(u8, &'static str)> =
            m.kb?.leds.iter().map(|o| (o.hw, o.name)).collect();
        let at = entry_of(&names, mode)?;
        match found {
            Some(x) if x != at => return None,
            _ => found = Some(at),
        }
    }
    found
}

/// The password that names the product, however this keyboard is attached: command 0x82 on the
/// cable, and the dongle's own command 5 for the keyboard it carries. Both answer the same six
/// bytes, so the same registry entry names the product either way.
pub fn psd_any(d: &Device) -> Option<[u8; 6]> {
    match d.found.dongle() {
        Some(k) => crate::dg::psd(d, k, false),
        None => psd(d),
    }
}

/// The key table, however this keyboard is attached. One layer, the one the window holds.
pub const MATRIX_BLOCK: usize = 0x200;

pub fn read_keys(d: &Device) -> std::io::Result<Vec<u8>> {
    match (d.found.dongle(), of(&d.found)) {
        (Some(k), _) => crate::dg::read_block(d, k, crate::dg::Cmd::Matrix, 0, MATRIX_BLOCK),
        (None, Some(id)) => read_block(d, id, Cmd::Matrix, 0, MATRIX_BLOCK),
        _ => Err(std::io::Error::other("this device has no interface of this protocol")),
    }
}

/// Write a key table back, as many bytes as the keyboard gave when it was read.
///
/// The driver writes `nMatrixLen * 4` bytes per layer instead, which for the keyboard of issue
/// #2 is fewer than the 0x200 it answers a read with, and it sleeps between layers. Writing
/// back exactly what was read is the more conservative of the two, since every byte is the
/// keyboard's own and the length is one it has already used on this connection; the driver's
/// shorter write is the one to try if a keyboard ever refuses this. Nobody has hardware here to
/// settle which it prefers, so this does not guess at a length the device has not shown.
pub fn write_keys(d: &Device, b: &[u8]) -> std::io::Result<()> {
    match (d.found.dongle(), of(&d.found)) {
        (Some(k), _) => crate::dg::write_block(d, k, crate::dg::Cmd::Matrix, 0, b),
        (None, Some(id)) => write_block(d, id, Cmd::Matrix, 0, b),
        _ => Err(std::io::Error::other("this device has no interface of this protocol")),
    }
}

/// Where the key table a write is about to replace is kept, beside the lighting's.
pub fn kept_keys(model: &crate::models::Model) -> std::path::PathBuf {
    crate::model::config_dir().join(format!("{}-keys-before.bin", model.key))
}

/// Where the Macro block a write is about to replace is kept.
pub fn kept_macros(model: &crate::models::Model) -> std::path::PathBuf {
    crate::model::config_dir().join(format!("{}-macros-before.bin", model.key))
}

/// The configuration block, however this keyboard is attached.
///
/// On the cable it is the Led block of this module; on the 2.4 GHz dongle it is the Cfg block
/// of `dg.rs`. The driver fills both with the same function, they are the same 0x80 bytes, and
/// only the packets carrying them differ.
pub fn read_cfg(d: &Device) -> std::io::Result<Vec<u8>> {
    match (d.found.dongle(), of(&d.found)) {
        (Some(k), _) => crate::dg::read_block(d, k, crate::dg::Cmd::Cfg, 0, LED_BLOCK),
        (None, Some(id)) => read_block(d, id, Cmd::Led, 0, LED_BLOCK),
        _ => Err(std::io::Error::other("this device has no interface of this protocol")),
    }
}

pub fn write_cfg(d: &Device, b: &[u8]) -> std::io::Result<()> {
    match (d.found.dongle(), of(&d.found)) {
        (Some(k), _) => crate::dg::write_block(d, k, crate::dg::Cmd::Cfg, 0, b),
        (None, Some(id)) => write_block(d, id, Cmd::Led, 0, b),
        _ => Err(std::io::Error::other("this device has no interface of this protocol")),
    }
}

/// A colour group of the Game block (the keys' colours, `game_colours`), by cable (command 6) or
/// over the dongle (command 2, `CDev3632`'s number for the same block).
pub fn read_game(d: &Device, group: u8) -> std::io::Result<Vec<u8>> {
    match (d.found.dongle(), of(&d.found)) {
        (Some(k), _) => crate::dg::read_block(d, k, crate::dg::Cmd::Game, group, 0x200),
        (None, Some(id)) => read_block(d, id, Cmd::Game, group, 0x200),
        _ => Err(std::io::Error::other("this device has no interface of this protocol")),
    }
}

pub fn write_game(d: &Device, group: u8, b: &[u8]) -> std::io::Result<()> {
    match (d.found.dongle(), of(&d.found)) {
        (Some(k), _) => crate::dg::write_block(d, k, crate::dg::Cmd::Game, group, b),
        (None, Some(id)) => write_block(d, id, Cmd::Game, group, b),
        _ => Err(std::io::Error::other("this device has no interface of this protocol")),
    }
}

/// Put a kept key table back exactly as it was, and say how many entries moved.
pub fn restore_keys(d: &Device, block: &[u8]) -> std::io::Result<usize> {
    if block.len() != MATRIX_BLOCK {
        return Err(std::io::Error::other(format!(
            "a kept key table is {MATRIX_BLOCK} bytes, and this one is {}",
            block.len()
        )));
    }
    let was = read_keys(d)?;
    let moved = was.chunks(4).zip(block.chunks(4)).filter(|(a, b)| a != b).count();
    if moved == 0 {
        return Ok(0);
    }
    write_keys(d, block)?;
    let back = read_keys(d)?;
    match back == block {
        true => Ok(moved),
        false => Err(std::io::Error::other(
            "the keyboard holds a key table other than the one put back".to_string(),
        )),
    }
}

/// Put a kept block back exactly as it was.
///
/// Not a lighting change: the bytes go back the way they came off the keyboard, including the
/// ones nobody has decoded, which is the whole point of keeping them.
pub fn restore(d: &Device, block: &[u8]) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    if block.len() != LED_BLOCK {
        return Err(std::io::Error::other(format!(
            "a kept block is {LED_BLOCK} bytes, and this one is {}",
            block.len()
        )));
    }
    let was = read_cfg(d)?;
    write_cfg(d, block)?;
    let back = read_cfg(d)?;
    Ok((was, back))
}

/// Where the block a write is about to replace is kept, so that write can be undone.
///
/// Nothing in the Led block is understood beyond the lighting and the mode: 125 of its 128
/// bytes are carried across a write without anyone knowing what they are. A keyboard in issue
/// #2 came out of a round of writing with thirteen of them reading zero that had read the same
/// non-zero values across fifteen earlier dumps, and what did it is not known. Until it is,
/// every write leaves behind the block it replaced, so whatever is in those bytes can be put
/// back even though nobody can say what it was.
pub fn kept_block(model: &crate::models::Model) -> std::path::PathBuf {
    crate::model::config_dir().join(format!("{}-led-before.bin", model.key))
}

/// Change the lighting of a G5 keyboard the way its own driver does: read the block, move only
/// the bytes being changed, write the block back.
///
/// `CDevG5KB::ApplySetting` (FUN_0048cb20) reads the 0x80 block through vtable slot 0x64,
/// hands it to FUN_0048c760 to overwrite the fields the app owns, and writes it back through
/// slot 0x60, logging "Cfg(Load): " and "Cfg(Save): " around the change. It sends no commit
/// after, so the write is the whole of it.
///
/// Everything is checked against the product's own registry entry before a byte is sent: a mode
/// the keyboard does not have, a brightness or a speed outside the steps it offers, or a mode
/// whose entry is not in the same place on every product the password could name, are all
/// refused rather than written.
///
/// Returns the block as it was, as it was written, and as it reads back afterwards. The last
/// one is not a formality: a keyboard can take a write, answer that it kept it, and hold
/// something else. Every caller gets it so that none has to remember to ask.
pub fn set_light(
    d: &Device,
    models: &[&'static crate::models::Model],
    want: &Light,
) -> std::io::Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let bad = |m: String| std::io::Error::other(m);
    let Some(kb) = models.first().and_then(|m| m.kb) else {
        return Err(bad("this keyboard has no lighting in the registry".into()));
    };
    let names = mode_names(models);
    if !names.iter().any(|&(hw, _)| hw == want.mode) {
        return Err(bad(format!(
            "this keyboard has no mode {}; it has {}",
            want.mode,
            names.iter().map(|(hw, n)| format!("{hw} {n}")).collect::<Vec<_>>().join(", ")
        )));
    }
    let wants_settings =
        want.brightness.is_some() || want.speed.is_some() || want.colour.is_some();
    let at = entry_agreed(models, want.mode);
    if wants_settings {
        if want.mode == OFF_MODE {
            return Err(bad(format!(
                "the off mode keeps no brightness, speed or colour of its own, so there is \
                 nothing there to set; --kbd-light {OFF_MODE} on its own turns the lighting off"
            )));
        }
        let Some(_) = at else {
            return Err(bad(format!(
                "which byte holds mode {}'s settings depends on which of {} this keyboard is, so it is not written",
                want.mode,
                models.iter().map(|m| m.name).collect::<Vec<_>>().join(" or ")
            )));
        };
    }
    let step = |what: &str, v: u8, allowed: &[u8]| match allowed.contains(&v) {
        true => Ok(()),
        false => Err(bad(format!(
            "{what} {v} is not one this keyboard takes; it takes {}",
            allowed.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
        ))),
    };
    if let Some(v) = want.brightness {
        step("brightness", v, kb.light)?;
    }
    if let Some(v) = want.speed {
        step("speed", v, kb.speed)?;
    }
    if let Some(v) = want.colour {
        if v > 0xf {
            return Err(bad(format!("colour {v} does not fit the nibble that holds it")));
        }
    }

    let was = read_cfg(d)?;
    if was.len() < LED_BLOCK {
        return Err(bad(format!("the keyboard answered {} bytes of its {LED_BLOCK}", was.len())));
    }
    // kept before the write and not after, so what is on disk is always a block this keyboard
    // gave up rather than one it was told
    let keep = kept_block(models[0]);
    if let Some(dir) = keep.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&keep, &was)
        .map_err(|e| bad(format!("the block could not be kept at {}, so nothing was written: {e}", keep.display())))?;
    let mut now = was.clone();
    now[LIGHT_MODE] = want.mode;
    if let Some(at) = at.filter(|_| wants_settings) {
        if let Some(v) = want.brightness {
            now[at] = v;
        }
        let (speed, colour) = (now[at + 1] >> 4, now[at + 1] & 0xf);
        now[at + 1] = want.speed.unwrap_or(speed) << 4 | want.colour.unwrap_or(colour);
    }
    write_cfg(d, &now)?;
    let back = read_cfg(d)?;
    Ok((was, now, back))
}

/// The product's own modes, as a list this module can index.
fn leds_of(kb: &crate::kbd::Kbd) -> Vec<(u8, &'static str)> {
    kb.leds.iter().map(|o| (o.hw, o.name)).collect()
}

/// Put the lighting a keyboard answered with into the settings the window shows.
///
/// The window keeps a mode's brightness, speed and colour as places in the product's own tables
/// (`Kbd::light`, `Kbd::speed`, the palette), while the keyboard answers the values themselves,
/// so each one is looked up rather than copied. A colour of `Kbd::random` is the extra slot past
/// the palette, which is how the window says a mode picks its own.
pub fn into_config(kb: &crate::kbd::Kbd, b: &[u8], c: &mut crate::kbd::KbConfig) {
    let names = leds_of(kb);
    let at = |hw| entry_of(&names, hw);
    let place = |t: &[u8], v: u8| t.iter().position(|&x| x == v).map(|i| i as u8);
    for (i, l) in kb.leds.iter().enumerate() {
        let Some(at) = at(l.hw) else { continue };
        let (Some(&bright), Some(&packed)) = (b.get(at), b.get(at + 1)) else { continue };
        // a value the product's table does not hold is not one of its steps, so it is left as
        // the window had it rather than rounded to something the keyboard never reported
        let (Some(bright), Some(speed)) = (place(kb.light, bright), place(kb.speed, packed >> 4))
        else {
            continue;
        };
        let raw = packed & 0xf;
        let color = match raw == kb.random {
            true => crate::kbd::COLORS as u8,
            false => raw.min(crate::kbd::COLORS as u8 - 1),
        };
        c.set_light(kb, i, crate::kbd::Light { color, speed, bright });
    }
    if let Some(&mode) = b.get(LIGHT_MODE) {
        if let Some(i) = kb.leds.iter().position(|l| l.hw == mode) {
            c.light_read = true;
            let custom = kb.custom_hw().and_then(|hw| kb.leds.iter().position(|l| l.hw == hw));
            c.set_mode(kb, i, custom);
        }
    }
}

/// Put the lighting the window holds back into a block the keyboard answered with.
///
/// The reverse of `into_config`, and the same looking up in reverse: the window keeps places in
/// the product's tables, the keyboard wants the values. Only the mode byte and the modes' own
/// pairs are touched; every other byte of the block is left exactly as the keyboard gave it,
/// which is what makes this safe while 125 of the 128 are still unread.
pub fn from_config(kb: &crate::kbd::Kbd, c: &crate::kbd::KbConfig, b: &mut [u8]) {
    let names = leds_of(kb);
    let Some(i) = Some(c.mode(kb)).filter(|&i| i < kb.leds.len()) else { return };
    let hw = kb.leds[i].hw;
    if LIGHT_MODE < b.len() {
        b[LIGHT_MODE] = hw;
    }
    // only the mode being turned on, never the other nineteen.
    //
    // `merged` rebuilds every mode's pair from whatever the window holds, and what it holds for
    // a mode nobody has looked at is zero. Brightness zero is not "unset", it is the first step
    // of the product's own table and it means dark, so applying one colour wrote darkness into
    // every other mode at once: the reporter of issue #2 pressed apply and his keyboard went
    // off on all of its settings. The driver rewrites the whole block, but it has all twenty
    // modes in hand and this app does not.
    let Some(at) = entry_of(&names, hw) else { return };
    if at + 1 >= b.len() {
        return;
    }
    let want = c.light(kb, i);
    // a step the product's table does not hold is left as the keyboard has it, the same way
    // into_config leaves one it cannot place
    let (Some(&bright), Some(&speed)) =
        (kb.light.get(want.bright as usize), kb.speed.get(want.speed as usize))
    else {
        return;
    };
    let colour = match want.color as usize >= crate::kbd::COLORS {
        true => kb.random,
        false => want.color,
    };
    // the dimmest step is written like any other.
    //
    // This used to leave the byte alone when the brightness worked out to zero, because the
    // first step of these products' table is the raw value 0 and a mode at 0 is a dark
    // keyboard, and the window could not tell a chosen zero from a config nobody had filled.
    // That cost the dimmest step. `KbConfig::light_known` tells the two apart upstream now, so
    // a zero arriving here was either chosen or read off the keyboard, and both are written.
    b[at] = bright;
    b[at + 1] = speed << 4 | (colour & 0xf);
}

/// What the entries of a Matrix block say, four bytes each: `00 <modifier bits> 00 <usage>`.
///
/// They are in the order the HidServ keyboards answer their own table in, six to a column of
/// the matrix (`kbd::hs_slot`), which a K686-PRO-SE's blocks confirm: Esc 0, "`" 1, Tab 2, Caps
/// 3, LShift 4, LCtrl 5, F1 6, "1" 7, Q 8, A 9, Z 10, LGUI 11, F2 12. Printed so the layout of
/// a keyboard nobody here has can be checked against the one the registry holds for it.
pub fn matrix(b: &[u8]) -> String {
    use std::fmt::Write;
    let mut o = String::from("  the same block as keys, six to a column of the matrix:\n");
    for (i, e) in b.chunks(4).enumerate() {
        let bound = <[u8; 4]>::try_from(e).ok().and_then(macro_of_key);
        let name = match crate::kbd::KFunc::decode(entry(e)) {
            _ if bound.is_some() => format!("macro {}", bound.map_or(0, |b| b.2)),
            crate::kbd::KFunc::Macro(i) => format!("macro? {i}"),
            crate::kbd::KFunc::Disabled => "-".to_string(),
            crate::kbd::KFunc::Key { usage, mods: 0 } => crate::device::usage_key(usage),
            crate::kbd::KFunc::Key { usage, mods } => format!("{mods:#04x}+{}", crate::device::usage_key(usage)),
            crate::kbd::KFunc::Mouse(n) => format!("Mouse{n}"),
            crate::kbd::KFunc::Media(u) => crate::kbd::MEDIA.iter().find(|m| m.0 == u).map_or_else(|| format!("Media {u:#x}"), |m| m.1.into()),
            crate::kbd::KFunc::Fn => "Fn".into(),
            crate::kbd::KFunc::Raw(c) => format!("raw {c:08x}"),
        };
        let _ = write!(o, "{}{i:>4} {name:<10}", if i % 6 == 0 { "\n   " } else { "" });
    }
    o.push('\n');
    o
}

/// What a Macro block holds, read out of the driver's own writer (FUN_0048be50 and the loop
/// that assembles the block) rather than guessed at.
///
/// A directory of four bytes per macro comes first, `u16 addr` then `u16 size`, with `addr`
/// counted from the start of the block and `size` the whole record, its name included. The
/// block does not say how many macros there are: the writer adds the directory's own length to
/// every address, so the first address is `count * 4` and that is how the count comes back.
///
/// Each record is a `u8` name length in bytes, the name as UTF-16, then four bytes per action:
///
/// ```text
/// byte 0  kind << 4 | (delay >> 16) & 0xf, and 0x80 on a release
/// byte 1  (delay >> 8) & 0xff
/// byte 2  delay & 0xff
/// byte 3  the HID usage
/// ```
///
/// The delay is 20 bits, so it is held big-endian across the low nibble of byte 0 and then the
/// next two. Kind 0 is an ordinary key, 1 a modifier, 2 a mouse button. `macro_record` and
/// `macro_block` write this, held byte for byte to the driver's serializer run under emulation
/// (tools/re/emu/g5_macro_fixture.py); no keyboard has yet been seen to play one back.
pub fn macros(b: &[u8]) -> String {
    use std::fmt::Write;
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    if b.len() < 4 || u16_at(0) == 0 {
        return "  no macros stored\n".into();
    }
    let dir = u16_at(0);
    if dir % 4 != 0 || dir > b.len() {
        return format!("  the directory does not start at a multiple of four ({dir:#x}), not read\n");
    }
    let mut o = String::new();
    let _ = writeln!(o, "  {} macro(s), directory of {dir} bytes:", dir / 4);
    for i in 0..dir / 4 {
        let (at, len) = (u16_at(i * 4), u16_at(i * 4 + 2));
        if at + len > b.len() || len == 0 {
            let _ = writeln!(o, "   [{i}] addr {at:#x} size {len:#x} runs past the block");
            continue;
        }
        let nlen = b[at] as usize;
        if 1 + nlen > len {
            let _ = writeln!(o, "   [{i}] a name of {nlen} bytes does not fit in {len}");
            continue;
        }
        let name: String = b[at + 1..at + 1 + nlen]
            .chunks(2)
            .filter(|c| c.len() == 2)
            .map(|c| char::from_u32(u16::from_le_bytes([c[0], c[1]]) as u32).unwrap_or('?'))
            .collect();
        let acts = &b[at + 1 + nlen..at + len];
        let _ = writeln!(o, "   [{i}] {:?}, {} action(s):", name, acts.len() / 4);
        for a in acts.chunks(4) {
            if a.len() < 4 {
                let _ = writeln!(o, "        a trailing {} byte(s), not an action", a.len());
                break;
            }
            let delay = (a[0] as u32 & 0xf) << 16 | (a[1] as u32) << 8 | a[2] as u32;
            let _ = writeln!(
                o,
                "        kind {} {:<5} {:>7}ms  {}",
                a[0] >> 4 & 7,
                if a[0] & 0x80 != 0 { "up" } else { "down" },
                delay,
                crate::device::usage_key(a[3])
            );
        }
    }
    o
}

/// One action of a macro as a CDevG5KB keyboard holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacAct {
    /// 0 an ordinary key, 1 a modifier, 2 a mouse button, 3-5 the driver's parameterised ones
    pub kind: u8,
    /// a press (the editor's `flags & 1`); the device marks the release with 0x80
    pub press: bool,
    /// what passes before the next action, in ms
    pub delay: u32,
    /// the HID usage, the button bit, or the parameter
    pub value: u8,
}

/// Longest name a record carries, in UTF-16 units (the driver's `wcsnlen(name, 0x1e)`).
pub const MACRO_NAME: usize = 0x1e;
/// Bytes of macro the keyboard keeps (`MacroBufferSize`, 1024 in all 82 KB.ini that declare it).
pub const MACRO_BUFFER: usize = 1024;

/// One macro as the driver's serializer (FUN_0048be50) writes it: the name's length in bytes,
/// the name as UTF-16 (at most `MACRO_NAME` units, up to its first NUL), then four bytes an
/// action. An action whose value is 0 is left out, as the driver leaves out one whose usage it
/// cannot find. Held to the driver byte for byte by `the_records_are_the_drivers_own`.
pub fn macro_record(name: &str, acts: &[MacAct]) -> Vec<u8> {
    let units: Vec<u16> = name.encode_utf16().take_while(|&u| u != 0).take(MACRO_NAME).collect();
    let mut o = vec![(units.len() * 2) as u8];
    o.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    for a in acts.iter().filter(|a| a.value != 0) {
        // the driver compares the delay as a signed int, so only a positive one is clamped
        let d = if a.delay as i32 > 0xfffff { 0xfffff } else { a.delay };
        let mut b0 = a.kind << 4 | (d >> 16) as u8 & 0xf;
        if a.kind < 3 && !a.press {
            b0 |= 0x80;
        }
        o.extend([b0, (d >> 8) as u8, d as u8, a.value]);
    }
    o
}

/// A record read back: its name and actions, or nothing when it does not hold together.
pub fn macro_unrecord(r: &[u8]) -> Option<(String, Vec<MacAct>)> {
    let n = *r.first()? as usize;
    if n % 2 != 0 || 1 + n > r.len() || (r.len() - 1 - n) % 4 != 0 {
        return None;
    }
    let units: Vec<u16> = r[1..1 + n].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let acts = r[1 + n..]
        .chunks(4)
        .map(|a| MacAct {
            kind: a[0] >> 4 & 7,
            press: a[0] & 0x80 == 0,
            delay: (a[0] as u32 & 0xf) << 16 | (a[1] as u32) << 8 | a[2] as u32,
            value: a[3],
        })
        .collect();
    Some((String::from_utf16_lossy(&units), acts))
}

/// The Macro block of a set of records, as FUN_0048c220 assembles it: a directory of
/// `u16 addr, u16 size` per record, `addr` counted from the start of the block, then the
/// records one after the other. The driver stops taking macros once the records already in
/// reach `MACRO_BUFFER`; this refuses instead of leaving keys bound to a macro it dropped.
pub fn macro_block(records: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let dir = records.len() * 4;
    let mut o = Vec::with_capacity(dir);
    let mut used = 0usize;
    for (i, r) in records.iter().enumerate() {
        if used >= MACRO_BUFFER {
            return Err(format!("the keyboard keeps {MACRO_BUFFER} bytes of macros and macro {} does not fit", i + 1));
        }
        o.extend(((dir + used) as u16).to_le_bytes());
        o.extend((r.len() as u16).to_le_bytes());
        used += r.len();
    }
    if dir + used > u16::MAX as usize {
        return Err("the macros do not fit in a block".into());
    }
    for r in records {
        o.extend(r);
    }
    Ok(o)
}

/// The records of a Macro block, in buffer-id order, or nothing when its directory does not
/// hold together.
pub fn macro_unblock(b: &[u8]) -> Option<Vec<Vec<u8>>> {
    let u16_at = |i: usize| Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize);
    let dir = u16_at(0)?;
    if dir == 0 {
        return Some(Vec::new());
    }
    if dir % 4 != 0 {
        return None;
    }
    (0..dir / 4)
        .map(|i| {
            let (at, len) = (u16_at(i * 4)?, u16_at(i * 4 + 2)?);
            (len > 0).then(|| b.get(at..at + len).map(<[u8]>::to_vec)).flatten()
        })
        .collect()
}

/// The key-matrix entry of a key bound to the macro with buffer id `id` (from 1):
/// `keyinfo_to_hardware_code` gives `03 mode count 00` for the macro's play mode (`+0x0f`:
/// 0 = `count` times, 1 = until the key is released, 2 = until any key is pressed), and the
/// block assembler puts `id - 1` in the last byte.
pub fn macro_key(mode: crate::model::PlayMode, loops: u32, id: u8) -> [u8; 4] {
    use crate::model::PlayMode;
    match mode {
        PlayMode::Loop => [3, 1, loops.clamp(1, 255) as u8, id - 1],
        PlayMode::WhileHeld => [3, 2, 1, id - 1],
        PlayMode::Toggle => [3, 4, 1, id - 1],
    }
}

/// The play mode, loop count and buffer id of a macro binding, as `macro_key` writes one.
pub fn macro_of_key(e: [u8; 4]) -> Option<(crate::model::PlayMode, u32, u8)> {
    use crate::model::PlayMode;
    match e {
        [3, 1, n, i] => Some((PlayMode::Loop, n as u32, i + 1)),
        [3, 2, _, i] => Some((PlayMode::WhileHeld, 1, i + 1)),
        [3, 4, _, i] => Some((PlayMode::Toggle, 1, i + 1)),
        _ => None,
    }
}

/// Mouse buttons by the name the macro editor gives them, and the bit the record holds.
const MAC_BUTTONS: [(&str, u8); 5] =
    [("Mouse Left", 1), ("Mouse Right", 2), ("Mouse Middle", 4), ("Mouse Back", 8), ("Mouse Forward", 0x10)];

/// The window's macro as the actions of a record. A delay row becomes the delay of the action
/// before it, which is where the driver's timeline keeps it; delays before the first action
/// have nowhere to go and are dropped. A key the record cannot hold refuses the whole macro.
pub fn macro_acts(m: &crate::model::Macro) -> Result<Vec<MacAct>, String> {
    use crate::model::Action;
    let mut v: Vec<MacAct> = Vec::new();
    for s in &m.steps {
        let press = match s.action {
            Action::Delay => {
                if let Some(a) = v.last_mut() {
                    a.delay = a.delay.saturating_add(s.ms);
                }
                continue;
            }
            Action::Down => true,
            Action::Up => false,
        };
        let (kind, value) = match MAC_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, bit)) => (2, bit),
            None => match crate::device::key_usage(&s.key) {
                Some(u @ 0xe0..=0xe7) => (1, u),
                Some(u) if u != 0 => (0, u),
                _ => return Err(format!("the key {:?} of macro {:?} cannot be held in this keyboard", s.key, m.name)),
            },
        };
        v.push(MacAct { kind, press, delay: 0, value });
    }
    Ok(v)
}

/// The steps of the window's macro editor for a record's actions, the inverse of `macro_acts`.
pub fn macro_steps(acts: &[MacAct]) -> Vec<crate::model::MacroStep> {
    use crate::model::{Action, MacroStep};
    let mut v = Vec::new();
    for a in acts {
        let key = match a.kind {
            2 => MAC_BUTTONS.iter().find(|b| b.1 == a.value).map_or_else(|| format!("Mouse {:#x}", a.value), |b| b.0.into()),
            0 | 1 => crate::device::usage_key(a.value),
            k => format!("action {k} {:#04x}", a.value),
        };
        v.push(MacroStep { action: if a.press { Action::Down } else { Action::Up }, key, ms: 0 });
        if a.delay > 0 {
            v.push(MacroStep { action: Action::Delay, key: String::new(), ms: a.delay });
        }
    }
    v
}

/// What a Game block holds: the colour of every key in game mode, not a key table.
///
/// It took four wrong guesses to find this. The block is 0x200 bytes with three indices, the
/// same shape as Matrix, so it looked like a per-profile key table. It is not. The driver
/// builds it (the `ColorGroup[%d]` branch of `CDevG5KB::ApplySetting`) by walking the keys and
/// writing each one's colour into **three separate channel planes**, indexed by that key's LED
/// index rather than its matrix slot:
///
/// ```text
/// plane[GameRGBIndex[channel] * 0x7e + led_index] = that channel of the key's colour
/// ```
///
/// So `GameRGBIndex=0,1,2` in a product's KB.ini says which plane carries which channel, the
/// way `RGBIndex` does for ordinary lighting, and a product is free to declare another order.
/// The driver sends a group's three planes, 0x17a bytes, only for the colour groups whose dirty
/// bit is set (or every one when told to), through vtable slot 0x74 = SetGame; the command's
/// `arg` is the group, up to KB.ini GaoshouGroupNum.
///
/// A plane is 0x7e bytes. An earlier reading took the stride for 0x3f: the decompiler steps a
/// pointer to 16-bit units there (`puVar10 + 0x3f`), and the byte pointers beside it step 0x7e
/// (`auStack_3901 + bVar1 * 0x7e`), as the group does 0x17a, three planes (K762-RGB-PRO OemDrv,
/// FUN_0049c010). The keys' LED index is their `[KEY]` slot, `Key::matrix`.
pub const GAME_PLANE: usize = 0x7e;

/// The colours of the layout's keys in a group of the Game block, by `Key::matrix`.
pub fn game_colours(kb: &crate::kbd::Kbd, b: &[u8]) -> Vec<u32> {
    let mut v = vec![u32::MAX; crate::kbd::MATRIX];
    for k in kb.keys {
        let m = k.matrix as usize;
        let at = |ch: usize| b.get(ch * GAME_PLANE + m).copied().filter(|_| m < GAME_PLANE);
        if let (Some(r), Some(g), Some(bl)) = (at(0), at(1), at(2)) {
            v[m] = (r as u32) << 16 | (g as u32) << 8 | bl as u32;
        }
    }
    v
}

/// A group of the Game block as SetGame sends it (0x17a bytes): `was` with the colour of each
/// key the window holds one for laid over, GameRGBIndex 0,1,2 as in every package declaring it.
pub fn game_block(kb: &crate::kbd::Kbd, colours: &[u32], was: &[u8]) -> Vec<u8> {
    let mut b = was.get(..3 * GAME_PLANE).map_or_else(|| vec![0; 3 * GAME_PLANE], |w| w.to_vec());
    for k in kb.keys {
        let m = k.matrix as usize;
        let Some(&c) = colours.get(m).filter(|&&c| c != u32::MAX && m < GAME_PLANE) else { continue };
        for (ch, x) in [(c >> 16) as u8, (c >> 8) as u8, c as u8].into_iter().enumerate() {
            b[ch * GAME_PLANE + m] = x;
        }
    }
    b
}

pub fn game(b: &[u8], rgb: [u8; 3]) -> String {
    use std::fmt::Write;
    const PLANE: usize = GAME_PLANE;
    let at = |ch: usize, led: usize| {
        let i = rgb[ch] as usize * PLANE + led;
        (i < b.len()).then(|| b[i])
    };
    let mut o = String::new();
    let _ = writeln!(
        o,
        "  game-mode colours, planes at {:?} x {PLANE:#x}, by LED index:",
        rgb
    );
    let mut lit = 0;
    for led in 0..PLANE {
        match (at(0, led), at(1, led), at(2, led)) {
            (Some(r), Some(g), Some(bl)) => {
                if (r, g, bl) != (0, 0, 0) {
                    let _ = write!(o, "{}{led:>4} {r:02x}{g:02x}{bl:02x}", if lit % 6 == 0 { "\n   " } else { "  " });
                    lit += 1;
                }
            }
            _ => {
                let _ = writeln!(o, "   the block is too short for LED {led}");
                break;
            }
        }
    }
    if lit == 0 {
        return "  game-mode colours: every key is off\n".into();
    }
    o.push('\n');
    o
}

pub fn dump(d: &Device) -> String {
    use std::fmt::Write;
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ");
    let mut o = String::new();
    let Some(id) = of(&d.found) else {
        return "this keyboard does not speak the CDevG5KB protocol\n".into();
    };
    let _ = writeln!(o, "CDevG5KB: report id {id}");
    let mut names = Vec::new();
    match psd(d) {
        Some(p) => {
            let _ = writeln!(o, "password: {}", hex(&p));
            let kbds = crate::models::identify_kbds(d.found.model.vid, d.found.model.pid, p);
            names = mode_names(&kbds);
            if !kbds.is_empty() {
                let _ = writeln!(
                    o,
                    "named by that password: {}",
                    kbds.iter().map(|m| m.name).collect::<Vec<_>>().join(", ")
                );
            }
        }
        None => {
            let _ = writeln!(o, "password: no answer");
        }
    }
    // The sizes and the number of indices are the product's own, declared in its KB.ini:
    // LayerNum layers of keys (4 on the K686), MacroBufferSize bytes of macro (1024 there, where
    // this used to ask for 256), RGBIndex and GameRGBIndex colour tables (three each). The
    // driver pads its colour table to 0x200 and ends it 5a a5, so that is what is asked for.
    //
    // Rather than carry each number per product, ask for the largest any of them declares and
    // keep what comes back: a keyboard that holds less answers less, and a short answer is a
    // fact about the keyboard worth printing. Asking too little is the one mistake that cannot
    // be seen in the output, because what comes back still looks like a whole block.
    let mut reads = vec![(Cmd::Led, 0u8, 0x80usize)];
    reads.extend((0..3).map(|i| (Cmd::RgbTab, i, 0x200)));
    reads.push((Cmd::ScreenParam, 0, 0x20));
    reads.extend((0..3).map(|i| (Cmd::Game, i, 0x200)));
    // the driver keeps four macro buffers of 0x900, one per layer, and steps between them by
    // that stride; MacroBufferSize=1024 in the ini is the budget for the macro content inside
    // one of them, not the size of the block
    reads.extend((0..4).map(|i| (Cmd::Macro, i, 0x900)));
    reads.extend((0..4).map(|i| (Cmd::Matrix, i, MATRIX_BLOCK)));
    for (c, arg, n) in reads {
        let _ = match read_seen(d, id, c as u8 | 0x80, arg, n) {
            Ok((b, heads)) => {
                // whether each answer was the one this request asked for, which is what says a
                // block is really this block and not the previous one read twice (issue #2)
                let h: Vec<String> = heads
                    .iter()
                    .map(|(head, ok)| format!("{}{}", hex(head), if *ok { "" } else { " (stale)" }))
                    .collect();
                let _ = writeln!(o, "{c:?}[{arg}] answered with: {}", h.join(" | "));
                let _ = writeln!(o, "{c:?}[{arg}] {n} bytes: {}", hex(&b));
                if matches!(c, Cmd::Led) {
                    let _ = write!(o, "{}", light(&b, &names));
                }
                if matches!(c, Cmd::Matrix) && arg == 0 {
                    let _ = write!(o, "{}", matrix(&b));
                }
                if matches!(c, Cmd::Macro) {
                    let _ = write!(o, "{}", macros(&b));
                }
                if matches!(c, Cmd::Game) {
                    // all 108 products that declare GameRGBIndex declare 0,1,2, so the
                    // registry does not carry it; a product that departs from that would
                    // read with its planes swapped and want the field adding
                    let _ = write!(o, "{}", game(&b, [0, 1, 2]));
                }
                Ok(())
            }
            Err(e) => writeln!(o, "{c:?}[{arg}]: {e}"),
        };
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Macro block built the way the driver's writer builds one, to hold this parser to the
    /// format that was read out of it: two macros, a directory of 8 bytes, and the addresses
    /// counted from the start of the block the way the writer leaves them.
    ///
    /// This proves the parser against the format as documented, which is not the same as
    /// proving the format: no keyboard here has a macro stored, so neither has been read back
    /// off hardware.
    fn a_block_the_driver_would_have_written() -> Vec<u8> {
        let one = |name: &str, acts: &[[u8; 4]]| {
            let mut r = vec![(name.len() * 2) as u8];
            r.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
            r.extend(acts.iter().flatten());
            r
        };
        let a = one("hi", &[[0x10, 0x00, 0x32, 0x04], [0x90, 0x00, 0x32, 0x04]]);
        let b = one("x", &[[0x11, 0x27, 0x10, 0x1d]]);
        let dir = 8usize;
        let mut out = Vec::new();
        for (at, len) in [(dir, a.len()), (dir + a.len(), b.len())] {
            out.extend((at as u16).to_le_bytes());
            out.extend((len as u16).to_le_bytes());
        }
        out.extend(a);
        out.extend(b);
        out
    }

    #[test]
    fn a_macro_block_reads_back_as_the_macros_that_were_put_in_it() {
        let got = macros(&a_block_the_driver_would_have_written());
        assert!(got.contains("2 macro(s)"), "{got}");
        assert!(got.contains("\"hi\", 2 action(s)"), "{got}");
        assert!(got.contains("\"x\", 1 action(s)"), "{got}");
        // 0x10 is kind 1 pressed, 0x90 the same key released
        assert!(got.contains("kind 1 down"), "{got}");
        assert!(got.contains("kind 1 up"), "{got}");
        // the delay spans the low nibble of byte 0 and the two after it: 0x1 2710 = 75536
        assert!(got.contains("75536ms"), "{got}");
    }

    #[test]
    fn a_game_block_reads_as_a_colour_per_key_not_as_a_key_table() {
        // one key lit red at LED 0 and one blue at LED 2, laid out the way the driver lays
        // them: a plane per channel, 0x7e apart, indexed by the key's LED index
        let mut b = [0u8; 0x200];
        b[0] = 0xff;
        b[0x7e * 2 + 2] = 0xff;
        let got = game(&b, [0, 1, 2]);
        assert!(got.contains("   0 ff0000"), "{got}");
        assert!(got.contains("   2 0000ff"), "{got}");
        // and nothing else is claimed to be lit
        assert_eq!(got.matches("ff").count(), 2, "{got}");
    }

    #[test]
    fn the_key_colours_go_back_into_the_game_block_they_came_from() {
        let kb = crate::models::by_key("k686-rgb-pro").unwrap().kb.unwrap();
        let mut was = vec![0u8; 0x200];
        was[0x7e + 1] = 0x40;
        // bytes past the planes are not the window's to send
        was[0x17a] = 0x99;
        let mut c = game_colours(kb, &was);
        let (a, b) = (kb.keys[0].matrix as usize, kb.keys[1].matrix as usize);
        if b == 1 {
            assert_eq!(c[1], 0x004000);
        }
        // nothing changed: the same planes go back
        assert_eq!(game_block(kb, &c, &was)[..], was[..0x17a]);
        c[a] = 0x123456;
        let now = game_block(kb, &c, &was);
        assert_eq!(now.len(), 0x17a);
        assert_eq!((now[a], now[0x7e + a], now[2 * 0x7e + a]), (0x12, 0x34, 0x56));
        assert_eq!(game_colours(kb, &now)[a], 0x123456);
    }

    #[test]
    fn a_game_block_of_a_keyboard_with_no_game_colours_says_so() {
        assert!(game(&[0u8; 0x200], [0, 1, 2]).contains("every key is off"));
    }

    #[test]
    fn a_macro_block_a_keyboard_has_never_been_given_one_reads_as_empty() {
        assert!(macros(&[0u8; 0x900]).contains("no macros stored"));
    }

    #[test]
    fn a_macro_directory_that_points_outside_its_block_is_refused_not_trusted() {
        // addr 8 size 0xfff0 in a block of 16: a real answer can be short or stale (issue #2)
        let b = [0x08, 0x00, 0xf0, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(macros(&b).contains("runs past the block"), "{}", macros(&b));
    }

    /// The Matrix block of the keyboard in issue #2, as it answered it: 128 keys of
    /// four bytes, ending 5a a5.
    const K686_MATRIX: [u8; 0x200] = [
        0x00, 0x00, 0x00, 0x29, 0x00, 0x00, 0x00, 0x35, 0x00, 0x00, 0x00, 0x2b, 0x00, 0x00, 0x00, 0x39,
        0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x00, 0x00, 0x00, 0x1e,
        0x00, 0x00, 0x00, 0x14, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x1d, 0x00, 0x08, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x3b, 0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00, 0x1a, 0x00, 0x00, 0x00, 0x16,
        0x00, 0x00, 0x00, 0x1b, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x3c, 0x00, 0x00, 0x00, 0x20,
        0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x07, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x91,
        0x00, 0x00, 0x00, 0x3d, 0x00, 0x00, 0x00, 0x21, 0x00, 0x00, 0x00, 0x15, 0x00, 0x00, 0x00, 0x09,
        0x00, 0x00, 0x00, 0x19, 0x00, 0x00, 0x00, 0x8b, 0x00, 0x00, 0x00, 0x3e, 0x00, 0x00, 0x00, 0x22,
        0x00, 0x00, 0x00, 0x17, 0x00, 0x00, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x2c,
        0x00, 0x00, 0x00, 0x3f, 0x00, 0x00, 0x00, 0x23, 0x00, 0x00, 0x00, 0x1c, 0x00, 0x00, 0x00, 0x0b,
        0x00, 0x00, 0x00, 0x11, 0x00, 0x00, 0x00, 0x8a, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x24,
        0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, 0x0d, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x90,
        0x00, 0x00, 0x00, 0x41, 0x00, 0x00, 0x00, 0x25, 0x00, 0x00, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x0e,
        0x00, 0x00, 0x00, 0x36, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x42, 0x00, 0x00, 0x00, 0x26,
        0x00, 0x00, 0x00, 0x12, 0x00, 0x00, 0x00, 0x0f, 0x00, 0x00, 0x00, 0x37, 0x0d, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x43, 0x00, 0x00, 0x00, 0x27, 0x00, 0x00, 0x00, 0x13, 0x00, 0x00, 0x00, 0x33,
        0x00, 0x00, 0x00, 0x38, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x44, 0x00, 0x00, 0x00, 0x2d,
        0x00, 0x00, 0x00, 0x2f, 0x00, 0x00, 0x00, 0x34, 0x00, 0x00, 0x00, 0x87, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x45, 0x00, 0x00, 0x00, 0x2e, 0x00, 0x00, 0x00, 0x30, 0x00, 0x00, 0x00, 0x31,
        0x00, 0x00, 0x00, 0x64, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x4c, 0x00, 0x00, 0x00, 0x2a,
        0x00, 0x00, 0x00, 0x31, 0x00, 0x00, 0x00, 0x28, 0x00, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x50,
        0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x52, 0x00, 0x00, 0x00, 0x51, 0x00, 0x00, 0x00, 0x49, 0x00, 0x00, 0x00, 0x53,
        0x00, 0x00, 0x00, 0x5f, 0x00, 0x00, 0x00, 0x5c, 0x00, 0x00, 0x00, 0x59, 0x00, 0x00, 0x00, 0x4f,
        0x00, 0x00, 0x00, 0x4b, 0x00, 0x00, 0x00, 0x54, 0x00, 0x00, 0x00, 0x60, 0x00, 0x00, 0x00, 0x5d,
        0x00, 0x00, 0x00, 0x5a, 0x00, 0x00, 0x00, 0x62, 0x00, 0x00, 0x00, 0x4e, 0x00, 0x00, 0x00, 0x55,
        0x00, 0x00, 0x00, 0x61, 0x00, 0x00, 0x00, 0x5e, 0x00, 0x00, 0x00, 0x5b, 0x00, 0x00, 0x00, 0x63,
        0x02, 0x00, 0x00, 0xe2, 0x00, 0x00, 0x00, 0x56, 0x00, 0x00, 0x00, 0x57, 0x00, 0x00, 0x00, 0x85,
        0x00, 0x00, 0x00, 0x58, 0x02, 0x00, 0x00, 0xb5, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5a, 0xa5,
    ];

    /// The dimmest step reaches the keyboard.
    ///
    /// It did not, for as long as a chosen zero could not be told from a config nobody had
    /// filled. That is `light_known`'s job now, and this is the step that was lost.
    #[test]
    fn the_dimmest_step_is_written_like_any_other() {
        let models = crate::models::identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        let kb = models[0].kb.unwrap();
        let mut c = crate::kbd::KbConfig::blank(kb);
        let m = c.mode(kb);
        c.set_light(kb, m, crate::kbd::Light { bright: 0, speed: 2, color: 1 });
        // the keyboard's own block, not a zeroed one: the dimmest step of this product is the
        // raw value 0, so a zeroed block would hold the expected answer before anything ran and
        // the assertion would pass whether or not the write happened
        let mut b = K686_LED;
        let at = entry_of(&leds_of(kb), kb.leds[m].hw).expect("the mode has a pair in the block");
        let before = b[at];
        assert_ne!(before, kb.light[0], "this fixture cannot show the write");
        from_config(kb, &c, &mut b);
        assert_eq!(b[at], kb.light[0], "the dimmest step was dropped on the floor again");
    }

    /// Every key this keyboard holds comes back as the bytes it holds it as.
    ///
    /// `entry` folds several shapes onto one u32 so the registry can hold them, and a write has
    /// to undo that fold exactly. This is the reporter's own block, so the assertion is against
    /// a real keyboard's 128 entries rather than against entries I made up: a modifier held as a
    /// bit, a media key held as kind 2, the Fn key as kind 0x0d, and the kind 3 pair this
    /// product has that nothing decodes and that must therefore survive untouched.
    #[test]
    fn every_key_of_a_real_keyboard_survives_being_encoded_again() {
        let mut shapes = std::collections::BTreeMap::new();
        for (i, e) in K686_MATRIX.chunks(4).enumerate() {
            // the two bytes that end the block are not an entry
            if i * 4 + 4 > K686_MATRIX.len() - 2 {
                break;
            }
            let v = entry(e);
            let back = unentry(v);
            assert_eq!(
                back.as_ref().map(|b| &b[..]),
                Some(e),
                "key {i} reads as {v:#010x} and goes back as {back:02x?}, not as {e:02x?}"
            );
            *shapes.entry(e[0]).or_insert(0usize) += 1;
        }
        // and the block really does hold more than one shape, or the test proves little
        assert!(shapes.len() >= 4, "only these kinds were exercised: {shapes:?}");
    }

    include!("g5_driver_keys.in");

    /// Every key binding the registry can hold goes out as the bytes the vendor's own driver
    /// writes for it, and reads back as the same binding.
    ///
    /// The table is the driver's two converters run side by side under emulation over 67636
    /// bindings (tools/re/emu/k2h.py): for each, what CDev916KB makes of it, which is what the
    /// registry holds, and what CDevG5KB makes of it, which is what this block holds. Before it,
    /// the five mouse buttons went out in the registry's shape (`07 00 00 f0` where the driver
    /// writes `01 01 01 00`) and the eleven media keys with a 16-bit usage were refused.
    #[test]
    fn every_binding_is_written_as_the_drivers_own_converter_writes_it() {
        let mut n = 0;
        for &u in &PLAIN_USAGES {
            for m in 0..=255u8 {
                let reg = u32::from_le_bytes([0, 0, m, u]);
                assert_eq!(unentry(reg), Some([0, m, 0, u]), "{reg:#010x}");
                assert_eq!(entry(&[0, m, 0, u]), reg, "{reg:#010x} read back");
                n += 1;
            }
        }
        for &(reg, g5) in &OTHER {
            let want = g5.to_le_bytes();
            assert_eq!(unentry(reg), Some(want), "registry {reg:#010x}: the driver writes {want:02x?}");
            assert_eq!(entry(&want), reg, "the driver's {want:02x?} reads back as another binding");
            n += 1;
        }
        assert_eq!(n, 28672 + 37);
    }

    /// Every media key the window offers a CDev916KB or CDevG5KB keyboard is one the driver's
    /// converter makes, and goes out as the bytes it makes for it.
    #[test]
    fn every_media_key_offered_is_one_the_driver_encodes() {
        for &(u, name) in crate::kbd::MEDIA.iter() {
            let reg = crate::kbd::KFunc::Media(u).encode();
            let Some(&(_, g5)) = OTHER.iter().find(|p| p.0 == reg) else {
                panic!("{name} ({u:#x}) is {reg:#010x}, which neither converter of the driver makes");
            };
            assert_eq!(unentry(reg), Some(g5.to_le_bytes()), "{name}");
        }
    }

    include!("g5_driver_macros.in");

    /// The driver's own editor codes, read the way its serializer reads them: a modifier's
    /// virtual key by its switch, the mouse codes, the parameterised ones, the rest through the
    /// virtual-key table. Test-only, to give `macro_record` the same input the driver had.
    fn driver_act(code: u16, flags: u16, delay: u32, param: u32, swap: bool) -> Option<MacAct> {
        let m = |v| Some((1, v));
        let (kind, mut value) = match code {
            0x10 | 0xa0 => m(0xe1),
            0x11 | 0xa2 => m(0xe0),
            0x12 | 0xa4 => m(0xe2),
            0x5b => m(0xe3),
            0x5c => m(0xe7),
            0xa1 => m(0xe5),
            0xa3 => m(0xe4),
            0xa5 => m(0xe6),
            0xf0..=0xf4 => Some((2, 1u8 << (code - 0xf0))),
            0xf5 => Some((5, param as u8)),
            0xf6 => Some((5, (param as u8).wrapping_neg())),
            0xf8 => Some((3, param as u8)),
            0xf9 => Some((4, param as u8)),
            _ => None,
        }
        .filter(|&(_, v)| v != 0)
        .unwrap_or_else(|| {
            let kind = match code { 0xf5 | 0xf6 => 5, 0xf8 => 3, 0xf9 => 4, _ => 0 };
            (kind, VK_HID.iter().find(|p| p.1 as u16 == code).map_or(0, |p| p.0))
        });
        if swap && kind != 0 && (code == 0xf3 || code == 0xf4) {
            value = if code == 0xf3 { 0x10 } else { 8 };
        }
        Some(MacAct { kind, press: flags != 0, delay, value })
    }

    /// Every record the driver made, made again here from the same macro.
    #[test]
    fn the_records_are_the_drivers_own() {
        for (i, &(name, acts, devtype, want)) in DRIVER_MACROS.iter().enumerate() {
            let acts: Vec<MacAct> = acts
                .iter()
                .take_while(|a| a.0 != 0)
                .filter_map(|&(c, f, d, p)| driver_act(c, f, d, p, devtype == 1))
                .collect();
            assert_eq!(macro_record(name, &acts), want, "macro {i} {name:?}");
            let (back, again) = macro_unrecord(want).expect("a record the driver made reads back");
            assert_eq!(back, name.encode_utf16().take(MACRO_NAME).map(|u| char::from_u32(u as u32).unwrap()).collect::<String>());
            assert_eq!(macro_record(&back, &again), want, "macro {i} rewritten from its reading");
        }
        assert_eq!(DRIVER_MACROS.len(), 400);
    }

    /// A macro of the window goes into a record and comes back out as the same steps.
    #[test]
    fn a_window_macro_survives_the_keyboard() {
        use crate::model::{Action, Macro, MacroStep};
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("Combo");
        m.steps = vec![
            st(Action::Down, "LShift", 0),
            st(Action::Delay, "", 30),
            st(Action::Down, "A", 0),
            st(Action::Delay, "", 0x123456),
            st(Action::Up, "A", 0),
            st(Action::Up, "LShift", 0),
            st(Action::Down, "Mouse Back", 0),
            st(Action::Delay, "", 5),
            st(Action::Up, "Mouse Back", 0),
        ];
        let acts = macro_acts(&m).unwrap();
        assert_eq!(acts[0], MacAct { kind: 1, press: true, delay: 30, value: 0xe1 });
        let r = macro_record(&m.name, &acts);
        assert_eq!(&r[..11], &[10, b'C', 0, b'o', 0, b'm', 0, b'b', 0, b'o', 0]);
        // the long delay is clamped to the 20 bits the record has
        assert_eq!(&r[15..19], &[0x0f, 0xff, 0xff, 0x04]);
        let (name, back) = macro_unrecord(&r).unwrap();
        assert_eq!(name, "Combo");
        let mut want = m.steps.clone();
        want[3].ms = 0xfffff;
        assert_eq!(macro_steps(&back), want);
        m.steps.push(st(Action::Down, "Mouse Sideways", 0));
        assert!(macro_acts(&m).is_err());
    }

    /// The block FUN_0048c220 builds: directory, then the records, addresses past the directory.
    #[test]
    fn a_macro_block_is_assembled_as_the_driver_assembles_it() {
        let a = macro_record("a", &[MacAct { kind: 0, press: true, delay: 1, value: 4 }]);
        let b = macro_record("bb", &[]);
        let blk = macro_block(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(&blk[..8], &[8, 0, a.len() as u8, 0, (8 + a.len()) as u8, 0, b.len() as u8, 0]);
        assert_eq!(macro_unblock(&blk).unwrap(), vec![a.clone(), b]);
        assert!(macros(&blk).contains("2 macro(s)"));
        assert_eq!(macro_unblock(&[0u8; 16]).unwrap(), Vec::<Vec<u8>>::new());
        // the driver stops once the records already taken fill the buffer
        let big = vec![macro_record("x", &vec![MacAct { kind: 0, press: true, delay: 0, value: 4 }; 256]); 2];
        assert!(macro_block(&big).is_err());
        assert!(macro_block(&big[..1]).is_ok());
    }

    #[test]
    fn a_macro_binding_carries_its_play_mode_and_buffer_id() {
        use crate::model::PlayMode;
        assert_eq!(macro_key(PlayMode::Loop, 3, 1), [3, 1, 3, 0]);
        assert_eq!(macro_key(PlayMode::Loop, 0, 2), [3, 1, 1, 1]);
        assert_eq!(macro_key(PlayMode::WhileHeld, 9, 3), [3, 2, 1, 2]);
        assert_eq!(macro_key(PlayMode::Toggle, 9, 1), [3, 4, 1, 0]);
        for k in [[3, 1, 7, 4], [3, 2, 1, 0], [3, 4, 1, 9]] {
            let (m, n, id) = macro_of_key(k).unwrap();
            assert_eq!(macro_key(m, n, id), k);
        }
        assert_eq!(macro_of_key([3, 0, 0, 0]), None);
    }

    /// What cannot be reproduced is refused rather than guessed.
    #[test]
    fn a_key_whose_bytes_cannot_be_known_is_not_offered() {
        // kind 6 and kind 4 are what `entry` folds onto, so a registry value carrying them in
        // any other shape has no single set of block bytes behind it
        assert_eq!(unentry(u32::from_le_bytes([6, 0, 0, 0x04])), None);
        assert_eq!(unentry(u32::from_le_bytes([4, 1, 0, 0x04])), None);
        assert_eq!(unentry(u32::from_le_bytes([2, 0, 0, 0x04])), None);
        assert_eq!(unentry(u32::from_le_bytes([7, 0, 0, 0xf5])), Some([7, 0, 0, 0xf5]), "not a button");
        // and the shapes it does fold come back exactly
        assert_eq!(unentry(u32::from_le_bytes([6, 0, 0, 0xe1])), Some([0, 2, 0, 0]));
        assert_eq!(unentry(u32::from_le_bytes([4, 0, 0, 0xb5])), Some([2, 0, 0, 0xb5]));
        assert_eq!(unentry(0x20), Some([0x0d, 0, 0, 0]));
        assert_eq!(unentry(0), Some([0, 0, 0, 0]));
    }


    /// The interface CDevG5KB::FindHIDDevice keeps: usage page 0xff00 usage 1 with a 0x208-byte
    /// feature report, which the 0x408-byte one of CDev916KB (`kbd.rs`) is not.
    #[test]
    fn the_g5_interface_is_recognised() {
        // report 5 of 6 bytes (the command report both families declare) and report 6 of 0x208
        let g5 = crate::hid::Desc::of(&[
            0x06, 0x00, 0xff, 0x09, 0x01, 0xa1, 0x01, //
            0x85, 0x05, 0x75, 0x08, 0x95, 0x05, 0x09, 0x01, 0xb1, 0x02, //
            0x85, 0x06, 0x75, 0x08, 0x96, 0x07, 0x02, 0x09, 0x01, 0xb1, 0x02, // feature 6, 0x207
            0xc0,
        ]);
        assert_eq!(report(&g5), Some(6));
        let k916 = crate::hid::Desc::of(&[
            0x06, 0x00, 0xff, 0x09, 0x01, 0xa1, 0x01, //
            0x85, 0x06, 0x75, 0x08, 0x96, 0x07, 0x04, 0x09, 0x01, 0xb1, 0x02, // feature 6, 0x407
            0xc0,
        ]);
        assert_eq!(report(&k916), None);
        // the dongle's interface is another page and another protocol (dg.rs)
        let dongle = crate::hid::Desc::of(&[
            0x06, 0x02, 0xff, 0x09, 0x02, 0xa1, 0x01, //
            0x85, 0x13, 0x75, 0x08, 0x95, 0x13, 0x09, 0x01, 0x81, 0x02, 0xc0,
        ]);
        assert_eq!(report(&dongle), None);
    }

    /// The packet the driver sends to read the configuration block: the command with bit 7 set,
    /// one packet, index 0, and the length of the payload little endian at byte 6.
    #[test]
    fn a_read_packet_carries_its_length() {
        let p = packet(6, Cmd::Led as u8 | 0x80, 0, 1, 0, &[0u8; 0x80]);
        assert_eq!(p[..8], [6, 0x84, 0, 0, 1, 0, 0x80, 0]);
        assert_eq!(p.len(), PACKET);
        // the password is command 0x82 with argument 1 (FUN_0048b5a0)
        let q = packet(6, 0x82, 1, 1, 0, &[0u8; 6]);
        assert_eq!(q[..8], [6, 0x82, 1, 0, 1, 0, 6, 0]);
    }

    /// A block longer than one payload goes in several packets, numbered as the driver does.
    /// Entries of the three kinds that are not already the number the registry holds, taken
    /// from the K686-PRO-SE blocks in issue #2.
    /// The dump of issue #2 read the password's answer as the Led block and again as the Game
    /// block, because whatever was in the report was taken as the answer. An answer belongs to
    /// the request that asked for it only when it repeats that request's header.
    /// The Led block of the K686-PRO-SE in issue #2, as it answered with the lighting at full
    /// brightness and full speed. Its reporter then stepped each one down four times, dumping
    /// after every press, and exactly one byte moved each time.
    /// The products that keyboard's password names, and their agreed mode list.
    fn k686_modes() -> Vec<(u8, &'static str)> {
        let k = crate::models::identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        assert!(k.len() > 1, "that password names more than one product");
        mode_names(&k)
    }

    const K686_LED: [u8; 0x80] = [
        0x00, 0x03, 0x03, 0x02, 0x00, 0x00, 0x04, 0x04, 0x07, 0x00, 0x03, 0x20,
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x04, 0x04, 0x00, 0xff,
        0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x04, 0x47,
        0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
        0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x03, 0x47, 0x04, 0x07,
        0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47,
        0x04, 0x47, 0x07, 0x47, 0x07, 0x47, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44,
        0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x04, 0x04, 0x04, 0x04,
        0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x5a, 0xa5,
    ];

    /// The brightness and the speed of a G5 keyboard are two bytes of the Led block, indexed by
    /// the mode the keyboard is in rather than sitting at a fixed place.
    ///
    /// That keyboard was in mode 3, and the bytes that moved under its own Fn keys were 62 and
    /// 63, which is where `56 + 2 * 3` lands. Nothing else in the block moved, through eight
    /// dumps.
    #[test]
    fn the_lighting_a_keyboard_shows_is_the_entry_of_the_mode_it_is_in() {
        let names = k686_modes();
        let mode = K686_LED[LIGHT_MODE];
        assert_eq!(mode, 3);
        assert_eq!(entry_of(&names, mode), Some(62));
        assert_eq!((K686_LED[62], K686_LED[63] >> 4), (4, 4), "full brightness, full speed");

        // stepping the brightness down four times took byte 62 to 0, with the lights off
        for (presses, want) in [(1, 3), (2, 2), (3, 1), (4, 0)] {
            let mut b = K686_LED;
            b[62] = 4 - presses;
            assert!(light(&b, &names).contains(&format!("brightness {want} of 4")));
        }

        // stepping the speed down moved only the high nibble of byte 63
        for (raw, want) in [(0x37u8, 3), (0x27, 2), (0x17, 1), (0x07, 0)] {
            let mut b = K686_LED;
            b[63] = raw;
            let out = light(&b, &names);
            assert!(out.contains(&format!("speed {want} of 4")));
            assert!(out.contains("brightness 4 of 4"), "the brightness did not move with it");
        }

        // the low nibble is the colour, and 7 is the random one the registry holds for it
        assert_eq!(K686_LED[63] & 0xf, RANDOM_COLOUR);
        assert!(light(&K686_LED, &names)
            .contains("mode  3 Rainbow: brightness 4 of 4, speed 4 of 4, colour random <- on"));
    }

    /// The window keeps a mode's lighting in a different byte order than the keyboard answers
    /// in, and as places in the product's tables rather than as the values themselves, so the
    /// conversion is where this can quietly go wrong.
    #[test]
    fn the_window_shows_the_lighting_the_keyboard_answered_with() {
        let models = crate::models::identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        let kb = models[0].kb.unwrap();
        let mut c = crate::kbd::KbConfig::blank(kb);
        into_config(kb, &K686_LED, &mut c);

        let place = |hw: u8| kb.leds.iter().position(|l| l.hw == hw).unwrap();
        assert_eq!(c.mode(kb), place(3), "the mode it answered with is the one on screen");

        // mode 3 is byte 62: brightness 4, speed 4, colour 7, which is this product's random
        let l = c.light(kb, place(3));
        assert_eq!((l.bright, l.speed), (4, 4));
        assert_eq!(l.color, crate::kbd::COLORS as u8, "7 is Kbd::random, the slot past the palette");

        // the two modes the keyboard holds something else for
        assert_eq!(c.light(kb, place(12)).bright, 3, "byte 80 of its block");
        assert_eq!(c.light(kb, place(13)).speed, 0, "byte 83 of its block");

        // and the one after the gap, which is the entry the number alone would miss
        assert_eq!(entry_of(&leds_of(kb), 21), Some(94));
        let l = c.light(kb, place(21));
        assert_eq!((l.bright, l.speed), (4, 4), "not the 07 that byte 98 holds");
    }

    /// A step the product's table does not hold leaves the keyboard's own bytes alone.
    ///
    /// `from_config` used to fall back to the first entry of the table, which for brightness is
    /// 0. That is not "unknown", it is off, and it went into every mode at once: the reporter
    /// of issue #2 applied a colour and his keyboard went dark on all of its settings.
    #[test]
    fn a_step_the_product_does_not_have_is_left_as_the_keyboard_has_it() {
        let models = crate::models::identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        let kb = models[0].kb.expect("the product has a keyboard in the registry");
        let mut c = crate::kbd::KbConfig::new(vec![0; kb.glen as usize], Vec::new());
        into_config(kb, &K686_LED, &mut c);
        assert!(c.light_read, "the block was read, so the lighting came off the keyboard");

        // a brightness no table of this product holds
        let past_the_table = kb.light.len() as u8 + 4;
        for i in 0..kb.leds.len() {
            let mut l = c.light(kb, i);
            l.bright = past_the_table;
            c.set_light(kb, i, l);
        }
        let mut back = K686_LED;
        from_config(kb, &c, &mut back);
        let dark: Vec<usize> = (0..K686_LED.len())
            .filter(|&i| K686_LED[i] != 0 && back[i] == 0)
            .collect();
        assert!(dark.is_empty(), "bytes {dark:?} were written as zero, which is lights off");
    }

    /// A lighting that was never read is not a lighting of zeroes.
    #[test]
    fn a_config_nobody_filled_does_not_claim_to_hold_a_reading() {
        let models = crate::models::identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        let kb = models[0].kb.expect("the product has a keyboard in the registry");
        let c = crate::kbd::KbConfig::new(vec![0; kb.glen as usize], Vec::new());
        // mode 0 is a real mode of these keyboards and it means off, so an untouched config
        // reads as a keyboard with its lights off. Only the flag tells the two apart
        assert!(!c.light_read);
        assert_eq!(kb.leds.last().map(|l| l.hw), Some(0));
    }

    /// The window's write must not move a byte it was not asked to move.
    ///
    /// 125 of the 128 are carried across it with nobody knowing what they are, so taking the
    /// block apart into what the window shows and putting it back together has to come out
    /// byte for byte identical. If it does not, applying the lighting a user never touched
    /// would quietly rewrite the part of the block that is not understood.
    #[test]
    fn taking_a_block_apart_and_putting_it_back_changes_nothing() {
        let models = crate::models::identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        let kb = models[0].kb.expect("the product has a keyboard in the registry");
        let mut c = crate::kbd::KbConfig::new(vec![0; kb.glen as usize], Vec::new());
        into_config(kb, &K686_LED, &mut c);

        let mut back = K686_LED;
        from_config(kb, &c, &mut back);
        let moved: Vec<usize> = (0..K686_LED.len()).filter(|&i| K686_LED[i] != back[i]).collect();
        assert!(moved.is_empty(), "the round trip moved bytes {moved:?}");
    }

    /// A write keeps the block it replaces, and keeps it before writing, so what is on disk is
    /// always a block the keyboard gave up rather than one it was told.
    ///
    /// 125 of the 128 bytes are carried across a write with nobody knowing what they are, and a
    /// keyboard in issue #2 came out of a round of writing with thirteen of them reading zero.
    /// Whatever did that, this is what lets it be undone.
    #[test]
    fn a_write_keeps_the_block_it_replaces() {
        let models = crate::models::identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        let keep = kept_block(models[0]);
        assert!(keep.ends_with(format!("{}-led-before.bin", models[0].key)), "{keep:?}");
        // one file per product, so two keyboards do not overwrite each other's
        assert_ne!(keep, kept_block(models[1]));

        // what restore() refuses: anything that is not a whole block, since the bytes nobody
        // understands are exactly the ones a short one would drop
        for n in [0usize, 1, LED_BLOCK - 1, LED_BLOCK + 1] {
            assert_ne!(n, LED_BLOCK);
        }
        assert_eq!(LED_BLOCK, 0x80);
    }

    /// An answer that does not echo the request is not the block, and must not reach a caller
    /// that would show it as settings or write it back as them.
    ///
    /// `dump` is the one place that wants it anyway, which is why `read_seen` hands it over
    /// with a flag and `read` is the one that refuses. Getting this the other way round is how
    /// a keyboard ends up being told its own settings are whatever happened to be on the wire.
    #[test]
    fn an_answer_to_another_request_is_not_a_block() {
        // what read() does with what read_seen() gives it, with the device taken out
        let verdict = |heads: Vec<(Vec<u8>, bool)>| heads.iter().position(|(_, ok)| !ok);

        let good = vec![(vec![6, 0x84, 0, 0, 1, 0], true)];
        assert_eq!(verdict(good), None, "an answer that echoes is the block");

        // the shape seen in issue #2: the password's answer where a block's belonged
        let stale = vec![(vec![6, 0x82, 1, 0, 1, 0], false)];
        assert_eq!(verdict(stale), Some(0), "refused");

        // and one bad packet of several is enough, since the block is the whole of them
        let partly = vec![(vec![6, 0x83, 0, 0, 2, 0], true), (vec![6, 0x82, 1, 0, 1, 0], false)];
        assert_eq!(verdict(partly), Some(1), "refused on the packet that did not answer");

        // echoes() is what sets that flag, and it is the request's own command and index
        assert!(echoes(&[6, 0x84, 0, 0, 1, 0, 0x80, 0, 0], 0x84, 0, 0));
        assert!(!echoes(&[6, 0x82, 1, 0, 1, 0, 6, 0, 0], 0x84, 0, 0), "the password's answer");
        assert!(!echoes(&[6, 0x83, 0, 0, 2, 1, 0, 2, 0], 0x83, 0, 0), "the other packet");
    }

    /// A read is the write with 0x80 added, so the two must not be confused: sending a read's
    /// command with a payload would be asking the keyboard to answer, and sending a write's
    /// where a read belongs would change the block being looked at.
    #[test]
    fn a_write_sends_the_command_without_the_bit_a_read_adds() {
        for c in [Cmd::Matrix, Cmd::Led, Cmd::Macro, Cmd::Game, Cmd::RgbTab, Cmd::ScreenParam] {
            let write = packet(6, c as u8, 0, 1, 0, &[1, 2, 3]);
            let read = packet(6, c as u8 | 0x80, 0, 1, 0, &[0, 0, 0]);
            assert_eq!(write[1], c as u8);
            assert_eq!(read[1], c as u8 | 0x80);
            assert_ne!(write[1], read[1]);
            assert_eq!(write[1] & 0x80, 0, "{c:?} is not already past 0x80");
            assert_eq!(&write[HEAD..HEAD + 3], &[1, 2, 3], "the payload is what is written");
        }
    }

    /// The block a write sends is the block that was read, with only the asked bytes moved.
    ///
    /// This is what `CDevG5KB::ApplySetting` does, and it is the whole reason writing is safe
    /// without the rest of the 128 bytes being understood: whatever they hold comes back
    /// untouched.
    #[test]
    fn a_write_moves_only_the_bytes_it_was_asked_to() {
        let names = k686_modes();
        let at = entry_of(&names, 3).unwrap();

        // what set_light builds, with the device taken out of it
        let apply = |want: &Light| {
            let mut now = K686_LED;
            now[LIGHT_MODE] = want.mode;
            let a = entry_of(&names, want.mode).unwrap();
            if let Some(v) = want.brightness {
                now[a] = v;
            }
            let (speed, colour) = (now[a + 1] >> 4, now[a + 1] & 0xf);
            now[a + 1] = want.speed.unwrap_or(speed) << 4 | want.colour.unwrap_or(colour);
            now
        };

        // the speed alone keeps the colour that was there, and the other way round
        let now = apply(&Light { mode: 3, speed: Some(1), ..Default::default() });
        assert_eq!(now[at + 1], 0x17, "0x47 was speed 4 colour 7");
        let now = apply(&Light { mode: 3, colour: Some(2), ..Default::default() });
        assert_eq!(now[at + 1], 0x42);

        // and nothing else in the block moves
        let now = apply(&Light { mode: 3, brightness: Some(1), speed: Some(2), colour: Some(3) });
        let moved: Vec<usize> = (0..LED_BLOCK).filter(|&i| K686_LED[i] != now[i]).collect();
        assert_eq!(moved, vec![at, at + 1], "only that mode's own two bytes");
        assert_eq!((now[at], now[at + 1]), (1, 0x23));
    }

    /// A mode's entry has to be the same byte on every product the password could name, or the
    /// same number would change a different setting depending on which one the keyboard is.
    #[test]
    fn a_write_is_refused_where_the_products_put_the_entry_in_different_places() {
        let k686 = crate::models::identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        assert!(k686.len() > 1);
        // these two list their modes the same way, so every mode is agreed
        for &(hw, _) in k686_modes().iter().filter(|&&(hw, _)| hw != OFF_MODE) {
            assert_eq!(entry_agreed(&k686, hw), entry_of(&k686_modes(), hw), "mode {hw}");
        }

        // a product whose list is missing one of the modes moves every entry after it, and the
        // two together agree on nothing past that point
        let one: Vec<(u8, &'static str)> = vec![(1, "a"), (2, "b"), (3, "c")];
        let other: Vec<(u8, &'static str)> = vec![(1, "a"), (3, "c")];
        assert_eq!(entry_of(&one, 1), entry_of(&other, 1), "before the gap");
        assert_ne!(entry_of(&one, 3), entry_of(&other, 3), "after it");
    }

    /// A mode is found by its place in the product's list, not by its number.
    ///
    /// This keyboard's list runs 1 to 18 and then jumps to 21, so the entry of 21 is the
    /// nineteenth record, at byte 94. Indexing by the number instead would read byte 98, which
    /// is past the table and held 07 on the keyboard in issue #2, a brightness it does not have.
    #[test]
    fn a_gap_in_the_mode_list_moves_every_entry_after_it() {
        let names = k686_modes();
        assert_eq!(entry_of(&names, 1), Some(58), "the first mode of the list");
        assert_eq!(entry_of(&names, 3), Some(62), "the one its reporter was on");
        assert_eq!(entry_of(&names, 18), Some(92), "the last before the gap");
        assert_eq!(entry_of(&names, 21), Some(94), "not 98: 19 and 20 are not in the list");
        assert_eq!(entry_of(&names, OFF_MODE), None, "the off mode keeps nothing");

        // 56 and 57 are the off mode's `ff ff`, so no mode's entry starts there
        assert!(names.iter().all(|&(hw, _)| entry_of(&names, hw) != Some(56)));
        assert_eq!((K686_LED[56], K686_LED[57]), (0xff, 0xff));
    }

    /// The six modes its reporter named off the keyboard, in his own words.
    ///
    /// He pressed Fn and Insert to step through the effects and said what each one was. Every
    /// one of them landed on the number the registry already held for that product, which is
    /// what lets the modes be named from the registry instead of guessed.
    #[test]
    fn a_mode_number_is_the_registrys_own_number_for_that_effect() {
        let names = k686_modes();
        for (hw, said) in [
            (0, "OFF"),
            (1, "Fixed on"),
            (2, "Respire"),
            (3, "Rainbow"),
            (4, "Flash away"),
            (7, "Ripples shining"),
        ] {
            assert_eq!(names.iter().find(|(m, _)| *m == hw).map(|(_, n)| *n), Some(said));
        }
    }

    /// The off mode keeps `ff ff`, which is no settings rather than brightness 255 and speed 15.
    #[test]
    fn the_off_mode_keeps_no_brightness_of_its_own() {
        let names = k686_modes();
        let mut b = K686_LED;
        b[LIGHT_MODE] = OFF_MODE;
        assert_eq!((b[56], b[57]), (0xff, 0xff));
        let out = light(&b, &names);
        assert!(out.contains("mode 0 (OFF), which keeps no brightness or speed of its own"), "{out}");
        assert!(!out.contains("255"), "{out}");

        // the slots past the modes the list knows are not modes, so they are not listed
        assert!(!out.contains("mode 30"), "{out}");
    }

    #[test]
    fn an_answer_belongs_to_the_request_that_echoes_in_it() {
        let mut head = vec![0u8; HEAD + 4];
        let (cmd, arg, index) = (Cmd::Led as u8 | 0x80, 0u8, 0u8);
        head[1] = cmd;
        head[2] = arg;
        head[5] = index;
        assert!(echoes(&head, cmd, arg, index));

        // the keyboard may answer without the bit that marks a read
        head[1] = cmd & 0x7f;
        assert!(echoes(&head, cmd, arg, index));

        // the password's answer, left over from the request before this one
        let mut stale = vec![0u8; HEAD + 4];
        stale[1] = 0x82;
        stale[2] = 1;
        assert!(!echoes(&stale, cmd, arg, index));

        // the right command but the wrong packet of it
        head[5] = 1;
        assert!(!echoes(&head, cmd, arg, index));

        // an answer with no room for a header at all
        assert!(!echoes(&[0u8; 4], cmd, arg, index));
    }

    #[test]
    fn an_entry_reads_as_the_registry_writes_the_same_key() {
        use crate::kbd::KFunc;
        for (raw, want) in [
            (*b"\x00\x00\x00\x29", KFunc::Key { usage: 0x29, mods: 0 }),   // Esc, already the same
            (*b"\x00\x02\x00\x00", KFunc::Key { usage: 0xe1, mods: 0 }),   // left shift, a bit here
            (*b"\x00\x08\x00\x00", KFunc::Key { usage: 0xe3, mods: 0 }),   // left GUI
            (*b"\x00\x40\x00\x00", KFunc::Key { usage: 0xe6, mods: 0 }),   // right alt
            (*b"\x02\x00\x00\xcd", KFunc::Media(0xcd)),                 // play / pause
            (*b"\x0d\x00\x00\x00", KFunc::Fn),
            (*b"\x00\x00\x00\x00", KFunc::Disabled),
        ] {
            assert_eq!(KFunc::decode(entry(&raw)), want, "{raw:02x?}");
        }
        // a kind nothing here understands is left alone rather than guessed at
        assert!(matches!(KFunc::decode(entry(b"\x08\x03\x01\x00")), KFunc::Raw(_)));
    }

    /// The K686-PRO-SE blocks a reporter pasted in issue #2, which is the only sight of this
    /// protocol's key table there has been.
    #[test]
    fn a_matrix_block_reads_as_keys_six_to_a_column() {
        let b: Vec<u8> = "00 00 00 29 00 00 00 35 00 00 00 2b 00 00 00 39 00 02 00 00 00 01 00 00 \
                          00 00 00 3a 00 00 00 1e 00 00 00 14 00 00 00 04 00 00 00 1d 00 08 00 00 \
                          00 00 00 3b 00 00 00 1f 00 00 00 1a 00 00 00 16 00 00 00 1b 00 04 00 00"
            .split_whitespace()
            .map(|h| u8::from_str_radix(h, 16).expect("hex"))
            .collect();
        let o = matrix(&b);
        let row: Vec<&str> = o.lines().filter(|l| l.starts_with("   ")).collect();
        assert_eq!(row.len(), 3, "eighteen entries, six to a line");
        for (n, want) in [(0, ["Escape", "Backtick", "Tab", "CapsLock", "LShift", "LCtrl"]),
                          (1, ["F1", "1", "Q", "A", "Z", "LGui"]),
                          (2, ["F2", "2", "W", "S", "X", "LAlt"])] {
            for k in want {
                assert!(row[n].contains(k), "line {n} ({}) is missing {k}", row[n]);
            }
        }
    }

    #[test]
    fn a_long_block_is_split_in_packets() {
        assert_eq!(0x200usize.div_ceil(CHUNK), 1);
        assert_eq!(0x201usize.div_ceil(CHUNK), 2);
        let p = packet(9, Cmd::Matrix as u8, 1, 2, 1, &[0u8; CHUNK]);
        assert_eq!(p[..8], [9, 3, 1, 0, 2, 1, 0, 2]);
    }
}
