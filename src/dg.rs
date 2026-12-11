//! The 2.4 GHz dongle of the Sinowealth keyboards (OemDrv.exe `CDev3632` / `CDevCombo`,
//! decompile of the K686AK-RGB-PRO build de7646c7; tools/re/fleet/NOTES.md "the dongle").
//!
//! On the cable the keyboard answers the feature reports of `kbd.rs`. On its dongle it is
//! another usb id (`KB.ini [OPT] VID_Wireless / PID_Wireless`, `models_wl.rs`) and another
//! protocol: `CDev3632::FindHIDDevice` (FUN_004853e0) opens no interface of its own and
//! everything goes through 20-byte interrupt reports on the dongle's own interface.
//!
//! Which interface (FUN_0040c140, the table FUN_00415b90 fills from HIDP_CAPS): usage page
//! **0xff02**, input and output reports of **20 bytes**, and the report id says which dongle
//! it is: **0x13** = the single-device dongle (CDev3632), **0x15** = the combo dongle that
//! carries a keyboard and a mouse (CDevCombo, tag 0x5588). Usage 2 and a 0x208-byte feature
//! report is the third kind (tag 0x8805), which is not this protocol.
//!
//! Every packet, in both directions, is
//!
//! ```text
//!   0    report id (0x13 or 0x15)
//!   1    command
//!   2    number of packets, bit 7 = the device refused this one (checksum)
//!   3    index of this packet, 0 based
//!   4    high nibble: the command's argument (the layer, for instance)
//!        low nibble:  bytes of payload in this packet, at most 14
//!   5..18 payload
//!   19   checksum: the low byte of the sum of bytes 0..18
//! ```
//!
//! A read (`SendCMD` FUN_004856e0) sends one packet with no payload and collects the answers
//! until `index + 1 == packets`. Commands (`Cmd`): a read is its write plus 0x40. The combo
//! dongle answers its own small set on report 0x15: 5 and 0x15 are the password of the keyboard
//! and of the mouse (`OnNewCombo` FUN_0040c5c0, the same six bytes `kbd::psd` reads on the
//! cable, so the same registry entry names the product), 7 is which of the two is online.
//!
//! Writing is what the vendor's own software does over the dongle, not an extrapolation of it:
//! `CDev3632::AccessData` (FUN_00485440) is called with command 4, the configuration block, by
//! FUN_00485a90, and the combo class has `SetMatrix`, `SetLED`, `SetOnBoard` and `ApplySetting`
//! of its own. Its `SendData` (FUN_004891f0) is a second copy of the same loop that hardcodes
//! report 0x15 where `AccessData` hardcodes 0x13, which is why the report id here is the kind
//! of dongle.
//!
//! Writing is `AccessData` (FUN_00485440): the same packets with the payload 14 bytes at a time,
//! each answered by the device echoing the command, except for the commands with bit 7 set
//! (0x88, 0x8e), which are live effects and are not answered. A packet the device times out on
//! or refuses for its checksum is sent again, up to five times, before the block is given up on.
//!
//! What the blocks hold is the layout of `CDevG5KB::ApplySetting` (FUN_0048cb20), not the one
//! `kbd.rs` reads on the cable: a 0x80-byte configuration block, a key matrix per layer and a
//! colour table. The same driver function fills it either way, so for a **keyboard** the
//! configuration block is the Led block of `g5.rs` byte for byte, and its keys and its lighting
//! are read and written here exactly as on the cable. For a **mouse** that layout is not
//! decoded, and `dump` reads the blocks as they are so they can be.
use crate::device::Device;

/// Report id of the dongle's packets, which is also what kind of dongle it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dongle {
    /// CDev3632: the keyboard has the dongle to itself
    One = 0x13,
    /// CDevCombo (tag 0x5588): a keyboard and a mouse share it
    Combo = 0x15,
}

/// The commands of the dongle. A read is the write plus 0x40, which is how the driver names
/// them (CDev3632::SetMatrix 1 / GetMatrix 0x41, and so on).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    /// key matrix of one layer, 4 bytes per key (the argument is the layer)
    Matrix = 1,
    /// the "game" block
    Game = 2,
    Macro = 3,
    /// the 0x80-byte configuration block, which is what CDevG5KB calls Cfg
    Cfg = 4,
    /// the colour table, 3 bytes per entry
    RgbTab = 9,
    /// whether the keyboard keeps its settings without the driver
    OnBoard = 0x0a,
    /// the six bytes the registry names the product by
    Psd = 5,
    /// the screen of the products that have one; `CDev3632::SetScreenParam` sends it over the
    /// dongle with this number, the same one the cable class uses
    ScreenParam = 0x0b,
}

impl Cmd {
    /// The number this command carries for one of the two devices a combo dongle holds.
    ///
    /// `CDevComboFilm` builds every one of its commands as the keyboard's number plus 0x10 for
    /// the other device (`SetMatrix` 1, `SetLED` 4, `SetOnBoard` 10, each written
    /// `(-(dev != 1) & 0x10) + base`), which is also why the password of the keyboard is 5 and
    /// the password of the mouse is 0x15. `CDev3632` holds one device and has no offset, and
    /// the keyboard's number is the base either way, so this is only ever 0x10 for a mouse.
    pub fn of(self, mouse: bool) -> u8 {
        self as u8 + if mouse { 0x10 } else { 0 }
    }

    /// Reading a block is its write plus 0x40 (`CDev3632::SetMatrix` 1 / `GetMatrix` 0x41).
    pub fn read(self, mouse: bool) -> u8 {
        self.of(mouse) | 0x40
    }
}

/// Is this interface a dongle of this protocol, and which (FUN_0040c140: usage page 0xff02,
/// input and output reports of 20 bytes, the report id telling the two dongles apart)?
pub fn kind(d: &crate::hid::Desc) -> Option<Dongle> {
    if !d.page(0xff02) {
        return None;
    }
    [Dongle::One, Dongle::Combo].into_iter().find(|k| {
        d.len_of(*k as u8, crate::hid::Kind::Out) == Some(PACKET) && d.len_of(*k as u8, crate::hid::Kind::In) == Some(PACKET)
    })
}

/// What the driver leaves the dongle between one packet and the next.
///
/// `AccessData` spins on `QueryPerformanceCounter` (FUN_00405100) before every packet, for the
/// delay its caller passes: 0xf for a block and 10 for the live effects. This is 0x14, the
/// number the same driver uses on the cable, because a wait that is too short is what made the
/// keyboard answer the request before last (issue #2, fixed in 1.1.20) and a wait that is too
/// long only costs time. Nothing here has run on a dongle yet, so it is the generous one.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(20);
pub const PACKET: usize = 20;
const PAYLOAD: usize = 14;

/// The byte the device checks: the low byte of the sum of the other nineteen
/// (FUN_00485d10, and the same sum inlined in AccessData).
fn sum(p: &[u8]) -> u8 {
    p[..PACKET - 1].iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

fn packet(kind: Dongle, cmd: u8, packets: u8, index: u8, arg: u8, data: &[u8]) -> [u8; PACKET] {
    let mut p = [0u8; PACKET];
    p[0] = kind as u8;
    p[1] = cmd;
    p[2] = packets;
    p[3] = index;
    p[4] = arg << 4 | data.len() as u8;
    p[5..5 + data.len()].copy_from_slice(data);
    p[PACKET - 1] = sum(&p);
    p
}

/// The next packet of this command, skipping whatever else the dongle is sending
/// (FUN_00488c50: at most 20 reports, and the device says so when it refused ours).
fn answer(d: &Device, cmd: u8, ms: i32) -> std::io::Result<[u8; PACKET]> {
    for _ in 0..20 {
        let Some(r) = d.read_report(ms)? else {
            return Err(std::io::Error::other(format!("the dongle did not answer command {cmd:#04x}")));
        };
        if r.len() < PACKET || r[1] != cmd {
            continue;
        }
        if r[2] & 0x80 != 0 {
            return Err(std::io::Error::other(format!("the dongle refused command {cmd:#04x} (checksum)")));
        }
        let mut p = [0u8; PACKET];
        p.copy_from_slice(&r[..PACKET]);
        return Ok(p);
    }
    Err(std::io::Error::other(format!("no answer to command {cmd:#04x} in twenty reports")))
}

/// Reads `n` bytes of a block (SendCMD FUN_004856e0): one empty packet out, then its answers
/// until the device says the last one is in.
pub fn read(d: &Device, kind: Dongle, cmd: u8, arg: u8, n: usize) -> std::io::Result<Vec<u8>> {
    while d.read_report(0)?.is_some() {}
    // the same wait the two writes take before every packet. It is not read off SendCMD, whose
    // decompile is not at hand, but AccessData waits before sending on both transports and a
    // wait that was missing before sending is exactly what made this keyboard answer the
    // request before last on the cable (issue #2, fixed in 1.1.20)
    std::thread::sleep(SETTLE);
    d.write_report(&packet(kind, cmd, 1, 0, arg, &[]))?;
    let mut out = Vec::with_capacity(n);
    loop {
        let r = answer(d, cmd, 500)?;
        let len = (r[4] & 0xf) as usize;
        out.extend_from_slice(&r[5..5 + len.min(PAYLOAD)]);
        if out.len() >= n || r[3] as usize + 1 >= (r[2] & 0x7f) as usize {
            break;
        }
    }
    out.truncate(n);
    if out.len() < n {
        return Err(std::io::Error::other(format!("the dongle sent {} of the {n} bytes of command {cmd:#04x}", out.len())));
    }
    Ok(out)
}

/// Writes a block (`AccessData` FUN_00485440): the payload fourteen bytes a packet, each one
/// answered by the dongle echoing the command.
///
/// The driver waits before every packet and sends the same one again when the dongle times out
/// or reports a bad checksum, up to five times, before giving up on the block. A packet that
/// is never taken is not a block half written: the dongle applies what it has been given, so
/// the caller is told which packet stopped it.
///
/// The commands with bit 7 set are live effects that are not answered, and this app sends none
/// of them, so every packet here is waited for.
pub fn write_block(d: &Device, kind: Dongle, c: Cmd, arg: u8, data: &[u8]) -> std::io::Result<()> {
    if data.is_empty() {
        return Err(std::io::Error::other("nothing to write"));
    }
    let packets = data.len().div_ceil(PAYLOAD) as u8;
    for (index, chunk) in data.chunks(PAYLOAD).enumerate() {
        let mut last = None;
        for _ in 0..5 {
            std::thread::sleep(SETTLE);
            // whatever the dongle was still saying belongs to the packet before this one
            while d.read_report(0)?.is_some() {}
            d.write_report(&packet(kind, c.of(false), packets, index as u8, arg, chunk))?;
            match answer(d, c.of(false), 500) {
                Ok(_) => {
                    last = None;
                    break;
                }
                Err(e) => last = Some(e),
            }
        }
        if let Some(e) = last {
            return Err(std::io::Error::other(format!(
                "packet {index} of {packets} was not taken, so the block is part written: {e}"
            )));
        }
    }
    Ok(())
}

pub fn read_block(d: &Device, kind: Dongle, c: Cmd, arg: u8, n: usize) -> std::io::Result<Vec<u8>> {
    read(d, kind, c.read(false), arg, n)
}

/// Which of the two devices of a combo dongle are online: keyboard, mouse (command 7, the
/// `bOnline[2]` of FUN_0040c1f0). The single-device dongle does not answer it.
pub fn online(d: &Device) -> Option<(bool, bool)> {
    let r = read(d, Dongle::Combo, 7, 0, 2).ok()?;
    Some((r[0] != 0, r[1] != 0))
}

/// The six-byte password of the keyboard (command 5) or of the mouse (command 0x15) the dongle
/// carries, which is the one `kbd::psd` reads on the cable, so the same registry entry names
/// the product (OnNewCombo FUN_0040c5c0).
pub fn psd(d: &Device, kind: Dongle, mouse: bool) -> Option<[u8; 6]> {
    let r = read(d, kind, Cmd::Psd.of(mouse), 0, 6).ok()?;
    let mut p = [0u8; 6];
    p.copy_from_slice(&r);
    (p != [0; 6]).then_some(p)
}

/// Every block the dongle will part with, as it sends them. The layout inside is not decoded,
/// so this is what `--dongle-dump` prints for a keyboard whose settings are known.
pub fn dump(d: &Device, kind: Dongle) -> String {
    let mut answered = false;
    use std::fmt::Write;
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ");
    let mut o = String::new();
    let _ = writeln!(o, "dongle: report id {:#04x}", kind as u8);
    if let Some((kb, ms)) = online(d) {
        let _ = writeln!(o, "online: keyboard {kb}, mouse {ms}");
    }
    for (name, mouse) in [("keyboard", false), ("mouse", true)] {
        match psd(d, kind, mouse) {
            Some(p) => {
                answered = true;
                let _ = writeln!(o, "password of the {name}: {}", hex(&p));
            }
            None => {
                let _ = writeln!(o, "password of the {name}: no answer");
            }
        }
    }
    // a dongle with nothing paired to it answers no password and no block either, so reading
    // them all prints seven failures and says the same thing once would. Its keyboard is on the
    // cable, or off (issue #2)
    if !answered {
        let _ = writeln!(o, "nothing is connected through this dongle: no password and no block \
                             is answered, so there is nothing here to read");
        return o;
    }
    let kin = crate::models::wireless_siblings(d.found.model);
    let names = crate::g5::mode_names(&kin);
    if !kin.is_empty() {
        // the products that share the password this dongle just answered, not the one the app
        // happened to assume: saying "named by that password" of a default was a plain untruth
        let _ = writeln!(o, "products sharing that password: {}", kin.iter().map(|m| m.name).collect::<Vec<_>>().join(", "));
    }
    // Every command the driver's own dongle class sends, with the sizes the products declare
    // rather than the ones that fitted in one packet. `CDev3632::AccessData` is called with 1,
    // 2, 3, 4, 9, 10 and 0x0b and nothing else, so this list is now that whole set.
    //
    // As on the cable, ask for the largest any product declares and keep what comes back: a
    // short answer is a fact about the keyboard, while asking too little cannot be seen in the
    // output at all, because what comes back still looks like a whole block.
    let mut reads = vec![(Cmd::Cfg, 0u8, 0x80usize), (Cmd::OnBoard, 0, 1)];
    reads.extend((0..3).map(|i| (Cmd::Game, i, 0x200)));
    reads.extend((0..3).map(|i| (Cmd::RgbTab, i, 0x200)));
    reads.extend((0..4).map(|i| (Cmd::Macro, i, 0x900)));
    reads.push((Cmd::ScreenParam, 0, 0x20));
    reads.extend((0..4).map(|i| (Cmd::Matrix, i, 0x200)));
    for (c, arg, n) in reads {
        let _ = match read_block(d, kind, c, arg, n) {
            Ok(b) => {
                let r = writeln!(o, "{c:?}[{arg}] {n} bytes: {}", hex(&b));
                // the dongle fills this block with the same function of the same driver as the
                // cable does (FUN_0048c760), so the lighting in it reads the same way
                if matches!(c, Cmd::Cfg) {
                    let _ = write!(o, "{}", crate::g5::light(&b, &names));
                }
                r
            }
            Err(e) => writeln!(o, "{c:?}[{arg}]: {e}"),
        };
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The command set is the driver's, not a subset of it.
    ///
    /// `CDev3632::AccessData` of the Windows driver (`OemDrv.exe` build de7646c7, FUN_00485440)
    /// is called with 1, 2, 3, 4, 9, 10 and 0x0b and with nothing else. ScreenParam, the 0x0b,
    /// was missing here for a while, which is the kind of gap that leaves a whole block of a
    /// product unreachable without anything looking wrong.
    #[test]
    fn the_dongle_speaks_every_command_the_driver_does() {
        let mine: std::collections::BTreeSet<u8> = [
            Cmd::Matrix,
            Cmd::Game,
            Cmd::Macro,
            Cmd::Cfg,
            Cmd::RgbTab,
            Cmd::OnBoard,
            Cmd::ScreenParam,
        ]
        .iter()
        .map(|c| *c as u8)
        .collect();
        let driver: std::collections::BTreeSet<u8> = [1, 2, 3, 4, 9, 10, 0x0b].into_iter().collect();
        assert_eq!(mine, driver);
        // and Psd, which the driver only ever reads, stays out of the write set
        assert!(!driver.contains(&(Cmd::Psd as u8)));
    }

    /// The combo dongle numbers its commands by which of its two devices they are for.
    ///
    /// `CDevComboFilm` writes every one as `(-(dev != 1) & 0x10) + base`, so the keyboard gets
    /// the base and the mouse gets it plus 0x10. Getting this wrong would send a keyboard's
    /// 128-byte configuration block to whatever block of the mouse shares the number, which is
    /// why the arithmetic is in one place and asserted here.
    #[test]
    fn a_combo_dongle_numbers_its_commands_per_device() {
        // the numbers the driver spells out: SetMatrix 1, SetLED 4, SetOnBoard 10
        assert_eq!(Cmd::Matrix.of(false), 1);
        assert_eq!(Cmd::Cfg.of(false), 4);
        assert_eq!(Cmd::OnBoard.of(false), 10);
        // and the pair that proves the offset, since the driver reads the keyboard's password
        // on 5 and the mouse's on 0x15
        assert_eq!(Cmd::Psd.of(false), 5);
        assert_eq!(Cmd::Psd.of(true), 0x15);
        assert_eq!(Cmd::Cfg.of(true), 0x14);
        // a read is its write plus 0x40, per device
        assert_eq!(Cmd::Matrix.read(false), 0x41);
        assert_eq!(Cmd::Cfg.read(true), 0x54);
    }

    /// A keyboard on its dongle is the same product, so its Cfg block is read with the
    /// product's own mode list, exactly as the cable's Led block is.
    ///
    /// The driver fills both with the same function (FUN_0048c760), which is why one decode
    /// serves the two. This holds the chain that makes that reachable: a dongle's usb id names
    /// the products it could be carrying, the password narrows them, and their agreed mode list
    /// is what the block is read against.
    #[test]
    fn a_dongle_reads_its_lighting_with_the_products_own_modes() {
        let wired = crate::models::by_key("k686-rgb-pro").unwrap();
        let kin = crate::models::wireless_siblings(wired);
        assert!(kin.iter().any(|m| std::ptr::eq(*m, wired)), "the product is among the ones its own dongle could carry");

        let names = crate::g5::mode_names(&kin);
        assert!(!names.is_empty(), "the dongle reads the block against the same list as the cable");
        for want in [(0u8, "OFF"), (1, "Fixed on"), (3, "Rainbow"), (21, "Self-define")] {
            assert!(names.contains(&want), "{want:?} is in the list the dongle would use");
        }

        // and the dongle asks for the same 0x80 bytes the cable does
        let p = packet(Dongle::One, Cmd::Cfg as u8 | 0x40, 1, 0, 0, &[]);
        assert_eq!(p[1], Cmd::Cfg as u8 | 0x40, "the read of the configuration block");
        assert_eq!(crate::g5::LED_BLOCK, 0x80);
    }

    /// The packet the driver sends to read the configuration block: report id, command, one
    /// packet, index 0, no payload, and the sum of the other nineteen bytes last.
    #[test]
    fn a_read_packet_carries_its_checksum() {
        let p = packet(Dongle::One, Cmd::Cfg as u8 | 0x40, 1, 0, 0, &[]);
        assert_eq!(p[..5], [0x13, 0x44, 1, 0, 0]);
        assert_eq!(p[19], 0x13u8.wrapping_add(0x44).wrapping_add(1));
        assert_eq!(p[19], sum(&p));
    }

    /// The interface the driver keeps: usage page 0xff02 with 20-byte reports, the report id
    /// telling the single-device dongle from the combo one.
    #[test]
    fn the_dongle_interface_is_recognised() {
        let desc = |id: u8| {
            let rd = [
                0x06, 0x02, 0xff, 0x09, 0x02, 0xa1, 0x01, // usage page 0xff02, usage 2, collection
                0x85, id, 0x75, 0x08, 0x95, 0x13, 0x09, 0x01, 0x81, 0x02, // input, 19 bytes
                0x95, 0x13, 0x09, 0x01, 0x91, 0x02, // output, 19 bytes
                0xc0,
            ];
            crate::hid::Desc::of(&rd)
        };
        assert_eq!(kind(&desc(0x13)), Some(Dongle::One));
        assert_eq!(kind(&desc(0x15)), Some(Dongle::Combo));
        // another report id on that page is one of the dongles this protocol does not drive
        assert_eq!(kind(&desc(0x08)), None);
        // the keyboard's own interface on the cable is not a dongle
        let wired = crate::hid::Desc::of(&[0x06, 0x00, 0xff, 0x09, 0x01, 0xa1, 0x01, 0x85, 0x05, 0x75, 0x08, 0x95, 0x05, 0x09, 0x01, 0xb1, 0x02, 0xc0]);
        assert_eq!(kind(&wired), None);
    }

    /// A packet carries the argument in the high nibble of byte 4 and the length in the low one,
    /// and holds at most fourteen bytes.
    #[test]
    fn a_packet_holds_fourteen_bytes() {
        let data: Vec<u8> = (0..14).collect();
        let p = packet(Dongle::Combo, Cmd::Matrix as u8, 2, 1, 3, &data);
        assert_eq!(p[..5], [0x15, 1, 2, 1, 0x3e]);
        assert_eq!(p[5..19], data[..]);
        assert_eq!(p[19], sum(&p));
        assert_eq!(30usize.div_ceil(PAYLOAD), 3);
    }
}
