//! The mice this app configures. Mostly the Holtek-based family (USB 04d9:xxxx)
//! that Redragon's universal driver RDCfg.exe ("REDRAGON Gaming Mouse.exe")
//! supports, plus the Sinowealth (sino.rs) and CompX (compx.rs) mice of other
//! Redragon drivers (`Proto`). The Holtek ones share the M801 protocol and memory
//! map (device.rs); per model
//! only these differ, each extracted from RDCfg.exe by running its own code in
//! Ghidra's emulator (tools/re/rdcfg, MECHANICS.md "Other models"):
//!   - which bcdDevice revisions of a product id it is (Config.ini Mouse_List)
//!   - button slots and their address in the profile block (FUN_0045d5c0)
//!   - button markers on the product photo (FUN_00406780)
//!   - sensor, i.e. how a DPI stage is encoded (FUN_004314d0/00432150/00457b30)
//!   - DPI slider range (FUN_00436d40) and lighting variant (FUN_00431a30)
//!
//! One model is active at a time (the mouse being configured), kept globally
//! because the encoders in device.rs and model.rs are called from the UI and
//! from the background Apply thread alike.

use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "models_data.rs"]
mod data;
pub use data::MODELS;

#[path = "models_cid.rs"]
mod cid;
pub use cid::COMPX_IDS;

#[path = "models_wl.rs"]
mod wl;
pub use wl::WIRELESS_IDS;

/// A button slot: its 4-byte function at `profile base + off`, and where its
/// number is drawn on the product photo (general page box coordinates).
#[derive(Debug)]
pub struct Btn {
    pub off: u16,
    pub mark: Option<(i16, i16)>,
}

#[derive(Debug)]
pub struct Model {
    pub key: &'static str,
    pub name: &'static str,
    pub vid: u16,
    pub pid: u16,
    /// other product ids of the same mouse (CompX: wired / 2.4 GHz dongle)
    pub alt_pids: &'static [u16],
    /// bcdDevice range; (0, 0) = any revision. CompxFeature DEV_n mice sharing a dongle
    /// id: (CID << 8 | MID, same) of the mouse's answer to command 1 (compx.rs `psd`)
    pub bcd: (u16, u16),
    pub sensor: u16,
    /// RDCfg lighting variant: 3 = M801 modes, 0-2 = six-mode firmware, 4 = zones
    pub led: u8,
    /// DPI slider range as sensor table indices
    pub dpi: (u16, u16),
    pub photo: Option<&'static str>,
    pub buttons: &'static [Btn],
    /// wheel up / wheel down
    pub wheel: [Btn; 2],
    pub proto: Proto,
    /// Sino: each button's default 4-byte code (OemDrv Cfg.ini K lines); empty otherwise
    pub defaults: &'static [u32],
    /// Profiles the mouse holds (Sino: OemDrv "modes"; the UI always shows 5)
    pub modes: u8,
    /// Keyboards (Proto::SinoKbd): keys, lighting modes, protocol constants (kbd.rs)
    pub kb: Option<&'static crate::kbd::Kbd>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Proto {
    /// RDCfg / M801 protocol (device.rs)
    Holtek,
    /// Later single-model RDCfg builds: same, but a whole profile block (and a
    /// macro slot) goes in one 256-byte feature report 4 (device.rs `write_bulk`)
    HoltekBulk,
    /// Sinowealth firmware driven by OemDrv.exe (sino.rs); `Btn::off` = key matrix
    /// index, no wheel rows, `sensor` = this model's own table in SENSORS
    Sino,
    /// OemDrv "CDrvBY24G" builds (sino.rs): command = 8-byte feature report 5, data =
    /// feature report 8, a 0x92-byte general block with 16-bit DPI values; one profile
    /// per connection (wired = mode 1, dongle = mode 2)
    SinoBy24g,
    /// OemDrv "CDrv8832" build (M712, MsFw=10; sino.rs `s8832`): general block, mode and key
    /// matrix in feature reports 4 / 8 / 6 of one interface
    Sino8832,
    /// OemDrv build 7a7c5b20 (Lavawolf M701, appdir BY8801; sino.rs `s8801`): general block in
    /// feature report 4 (0x99 bytes), key matrix + current mode in feature report 6, own key codes
    Sino8801,
    /// CompX firmware (Mouse Drive Beta / HIDUsb.dll, compx.rs); `Btn::off` = key index,
    /// no wheel rows, `sensor` = this model's table (register = x | DPIex << 8)
    Compx,
    /// Old Sinowealth OemDrv builds (Lowerdev.dll): the CompX packets and flash map,
    /// sent as feature report 8 and answered with input report 9 (compx.rs)
    CompxFeature,
    /// Sinowealth keyboards of KeyboardDrv.exe / OemDrv.exe (kbd.rs); `kb` holds the
    /// layout, one id serves many keyboards told apart by their password (`Kbd::psd`)
    SinoKbd,
    /// Evision firmware of the DuiLib drivers (du.rs); `Btn::off` = key index, no wheel rows,
    /// `sensor` = the generator's guess until the mouse reports its own (du.rs `Info`)
    Duilib,
    /// xyui mice (xy.rs): write-only, `Btn::off` = the layout's key_value, no wheel rows,
    /// `defaults` = the layout's function values
    Xyui,
    /// BYDUI mice (bd.rs)
    Bydui,
    /// MosArt mice of the C++Builder drivers (mo.rs)
    Mosart,
    /// libdc mice (dc.rs): write-only property writes
    Libdc,
    /// PixArt mice of PXICtrl3169.dll (pxi.rs): EEPROM rows; `Btn::off` = button number
    Pixart,
}

/// The M801-RGB: RDCfg lists 04d9:fc58 rev 2.00-2.FF as "M912-RGB"; the M801
/// driver's buttons, DPI table and lighting are exactly this entry's.
pub const M801: &str = "m912-rgb";

static CURRENT: AtomicUsize = AtomicUsize::new(usize::MAX);
// tests run in parallel threads: each gets its own current model
#[cfg(test)]
thread_local!(static CURRENT_TEST: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) });

fn current_index() -> usize {
    #[cfg(test)]
    return CURRENT_TEST.with(|c| c.get());
    #[cfg(not(test))]
    CURRENT.load(Ordering::Relaxed)
}

pub fn by_key(key: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.key == key)
}

pub fn current() -> &'static Model {
    MODELS.get(current_index()).unwrap_or_else(|| by_key(M801).expect("M801 entry"))
}

pub fn set_current(m: &'static Model) {
    let i = MODELS.iter().position(|x| std::ptr::eq(x, m)).expect("registered model");
    #[cfg(test)]
    CURRENT_TEST.with(|c| c.set(i));
    CURRENT.store(i, Ordering::Relaxed);
}

/// The model of a plugged mouse. A revision RDCfg does not list falls back to
/// the first entry of that product id (the M801 for fc58).
pub fn identify(vid: u16, pid: u16, bcd: u16) -> Option<&'static Model> {
    let same_pid = || MODELS.iter().filter(move |m| m.vid == vid && (m.pid == pid || m.alt_pids.contains(&pid)));
    same_pid()
        .find(|m| m.bcd == (0, 0) || (m.proto != Proto::CompxFeature && (m.bcd.0..=m.bcd.1).contains(&bcd)))
        .or_else(|| same_pid().find(|m| m.key == M801))
        .or_else(|| same_pid().next())
}

/// The CompxFeature model of this id answering CID / MID, when several share the id.
pub fn identify_psd(vid: u16, pid: u16, cid: u8, mid: u8) -> Option<&'static Model> {
    let psd = (cid as u16) << 8 | mid as u16;
    MODELS.iter().find(|m| m.vid == vid && (m.pid == pid || m.alt_pids.contains(&pid)) && m.bcd == (psd, psd))
}

/// Whether more than one model answers to this id with a CID / MID (compx.rs `psd` decides).
pub fn needs_psd(vid: u16, pid: u16) -> bool {
    MODELS.iter().filter(|m| m.vid == vid && (m.pid == pid || m.alt_pids.contains(&pid)) && m.bcd != (0, 0)
        && m.proto == Proto::CompxFeature).count() > 1
}

/// The "Mouse Drive Beta" mice of this id reporting CID / MID (`COMPX_IDS`, the Config.ini of
/// their Windows package; the driver matches them the same way, FormHomePage::GetDeviceInfo).
/// Usually one, but some shells ship the same pair (M913-WL and M913W-WL).
pub fn identify_compx(vid: u16, pid: u16, cid: u8, mid: u8) -> Vec<&'static Model> {
    COMPX_IDS
        .iter()
        .filter(|(_, c, m)| (*c, *m) == (cid, mid))
        .filter_map(|(k, ..)| by_key(k))
        .filter(|m| m.vid == vid && (m.pid == pid || m.alt_pids.contains(&pid)))
        .collect()
}

/// Whether asking a CompX mouse of this id its CID / MID can name one of them: several entries
/// answer to the id and at least one of them has a CID / MID on file.
pub fn needs_compx_id(vid: u16, pid: u16) -> bool {
    let of_id = || MODELS.iter().filter(move |m| m.vid == vid && (m.pid == pid || m.alt_pids.contains(&pid)) && m.proto == Proto::Compx);
    of_id().count() > 1 && of_id().any(|m| COMPX_IDS.iter().any(|(k, ..)| *k == m.key))
}

/// Every keyboard of this id whose password is `psd` (KeyboardDrv / OemDrv GetPassword).
/// One password is not always unique:
/// K686-RGB-PRO and K688-RGB-PRO both answer 03 00 00 00 01 20 on 258a:010c, so the caller
/// offers all of them instead of taking whichever comes first (issue #2).
pub fn identify_kbds(vid: u16, pid: u16, psd: [u8; 6]) -> Vec<&'static Model> {
    MODELS.iter().filter(|m| m.vid == vid && m.pid == pid && m.kb.is_some_and(|k| k.psd == psd)).collect()
}

/// (VID, PID) of every model.
/// The products this knows that share a usb id's vendor, for an id it does not know.
///
/// Issue #43 is why: a Vishnu K596RGB answers 062a:38b3, and --diagnose called it "a dongle or
/// a Bluetooth link?" because the id is not in the registry. But 062a is MosArt, a vendor three
/// products here are built on, and the K596 entries are other silicon entirely. Saying which
/// vendor it is, and that this knows that vendor but not this id, is the difference between a
/// reporter guessing and a reporter knowing what to tell me.
pub fn vendor_kin(vid: u16) -> Vec<&'static str> {
    let mut v: Vec<&str> = MODELS.iter().filter(|m| m.vid == vid).map(|m| m.name).collect();
    v.sort_unstable();
    v.dedup();
    v
}

pub fn product_ids() -> Vec<(u16, u16)> {
    let mut v: Vec<(u16, u16)> =
        MODELS.iter().flat_map(|m| std::iter::once(m.pid).chain(m.alt_pids.iter().copied()).map(|p| (m.vid, p))).collect();
    // a keyboard on its 2.4 GHz dongle is a different id of a different vendor, and the udev
    // rule and the scan both go by this list
    v.extend(WIRELESS_IDS.iter().map(|(_, vid, pid)| (*vid, *pid)));
    v.sort();
    v.dedup();
    v
}

/// Every keyboard whose 2.4 GHz dongle shows this usb id (`models_wl.rs`). The product is the
/// wired entry; only the protocol changes (`dg.rs`).
pub fn wireless_models(vid: u16, pid: u16) -> Vec<&'static Model> {
    WIRELESS_IDS.iter().filter(|(_, v, p)| (*v, *p) == (vid, pid)).filter_map(|(k, ..)| by_key(k)).collect()
}

/// Those of them whose password is `psd`, which the dongle answers as the cable does.
pub fn identify_wireless(vid: u16, pid: u16, psd: [u8; 6]) -> Vec<&'static Model> {
    wireless_models(vid, pid).into_iter().filter(|m| m.kb.is_some_and(|k| k.psd == psd)).collect()
}

/// Every product a dongle showing this one's id could be carrying, this one included.
///
/// The scan already matches a dongle to a product by password and offers one of each it could
/// be, so a device in hand names one. Which others answer the same password still matters:
/// what their blocks mean depends on the product's own lists, so a block is only read the same
/// way by all of them where they agree.
pub fn wireless_siblings(m: &'static Model) -> Vec<&'static Model> {
    let Some(psd) = m.kb.map(|k| k.psd) else { return Vec::new() };
    WIRELESS_IDS
        .iter()
        .find(|(k, ..)| *k == m.key)
        .map(|&(_, vid, pid)| identify_wireless(vid, pid, psd))
        .unwrap_or_default()
}

/// A mouse light the window edits as a list of modes, like a keyboard's: each mode's number in
/// the firmware and which of colour, speed and brightness it takes, and the firmware value of
/// each brightness and speed step.
pub struct MouseLight {
    pub modes: &'static [crate::kbd::LedOpt],
    pub light: &'static [u8],
    pub speed: &'static [u8],
}

impl Model {
    pub fn is_m801(&self) -> bool {
        self.key == M801
    }

    /// RDCfg / M801 protocol, either write form.
    pub fn is_holtek(&self) -> bool {
        matches!(self.proto, Proto::Holtek | Proto::HoltekBulk)
    }

    pub fn is_bulk(&self) -> bool {
        self.proto == Proto::HoltekBulk
    }

    pub fn is_sino(&self) -> bool {
        matches!(self.proto, Proto::Sino | Proto::SinoBy24g | Proto::Sino8832 | Proto::Sino8801)
    }

    pub fn is_kbd(&self) -> bool {
        self.kb.is_some()
    }

    pub fn is_du(&self) -> bool {
        self.proto == Proto::Duilib
    }

    /// Nothing to read back (xyui): the UI keeps its profiles and sends them.
    pub fn is_xy(&self) -> bool {
        self.proto == Proto::Xyui
    }

    pub fn is_bd(&self) -> bool {
        self.proto == Proto::Bydui
    }

    pub fn is_mo(&self) -> bool {
        self.proto == Proto::Mosart
    }

    pub fn is_dc(&self) -> bool {
        self.proto == Proto::Libdc
    }

    pub fn is_px(&self) -> bool {
        self.proto == Proto::Pixart
    }

    /// Firmware that always runs profile 1's block: 0x2c (written by both vendor
    /// drivers) and the mouse's own profile button leave DPI on profile 1
    /// (M801-RGB / M912-RGB rev 02xx, tested on the device 2026-11-07). The
    /// selected profile is mirrored into block 1; 0x2c still records which one.
    pub fn single_live_profile(&self) -> bool {
        self.key == "m912-rgb"
    }

    /// Mice whose driver only sends: the app keeps the UI's profiles, nothing is read back.
    pub fn write_only(&self) -> bool {
        self.is_xy() || self.is_mo() || self.is_dc()
    }

    pub fn is_compx(&self) -> bool {
        matches!(self.proto, Proto::Compx | Proto::CompxFeature)
    }

    /// Holtek firmware: wheel up/down are remappable rows after the buttons.
    pub fn has_wheel_rows(&self) -> bool {
        matches!(self.proto, Proto::Holtek | Proto::HoltekBulk)
    }

    /// Number of button rows: the buttons, then wheel up and wheel down
    /// (Sinowealth / CompX mice: the wheel is not remappable).
    pub fn slot_count(&self) -> usize {
        self.buttons.len() + if self.has_wheel_rows() { 2 } else { 0 }
    }

    pub fn slot(&self, i: usize) -> &Btn {
        self.buttons.get(i).unwrap_or_else(|| &self.wheel[(i - self.buttons.len()).min(1)])
    }

    pub fn is_wheel(&self, i: usize) -> bool {
        self.has_wheel_rows() && i >= self.buttons.len()
    }

    fn table(&self) -> &'static [(u32, u16)] {
        if self.is_du() {
            if let Some(t) = crate::du::runtime_table() {
                return t;
            }
        }
        data::SENSORS.iter().find(|(s, _)| *s == self.sensor).map(|(_, t)| *t).unwrap_or(&[])
    }

    /// Every CPI value the DPI slider can take, ascending.
    pub fn dpi_values(&self) -> Vec<u32> {
        if self.is_m801() {
            // the M801 driver's own steps (its pfd index), kept so the slider
            // matches the original pixel for pixel
            let (lo, hi) = (crate::model::dpi_to_index(200), crate::model::dpi_to_index(12400));
            return (lo..=hi).map(crate::model::index_to_dpi).collect();
        }
        // RDCfg's table sometimes gives two steps the same register (e.g. 15900
        // and 16000 on the 2805): only the first one is a distinct setting
        let t = self.table();
        let mut seen = std::collections::HashSet::new();
        let mut v: Vec<u32> = (self.dpi.0 as usize..=self.dpi.1 as usize)
            .filter_map(|i| t.get(i))
            .filter(|e| seen.insert(e.1))
            .map(|e| e.0)
            .collect();
        v.dedup();
        v
    }

    pub fn dpi_min(&self) -> u32 {
        self.dpi_values().first().copied().unwrap_or(200)
    }

    pub fn dpi_max(&self) -> u32 {
        self.dpi_values().last().copied().unwrap_or(12400)
    }

    /// Nearest value the sensor can do.
    pub fn snap_dpi(&self, v: i64) -> u32 {
        let vals = self.dpi_values();
        // ties go up, like the M801's original rounding (6500 -> 6600)
        *vals.iter().min_by_key(|&&c| ((c as i64 - v).abs(), std::cmp::Reverse(c))).unwrap_or(&200)
    }

    /// Position of a CPI value on the slider (0 = lowest).
    pub fn dpi_pos(&self, cpi: u32) -> usize {
        let vals = self.dpi_values();
        vals.iter().enumerate().min_by_key(|(_, c)| (**c as i64 - cpi as i64).abs()).map(|(i, _)| i).unwrap_or(0)
    }

    pub fn dpi_encode(&self, cpi: u32) -> u16 {
        if self.is_m801() {
            return crate::device::dpi_encode(cpi);
        }
        let t = self.table();
        let lo = self.dpi.0 as usize;
        let hi = (self.dpi.1 as usize).min(t.len().saturating_sub(1));
        (lo..=hi).min_by_key(|&i| (t[i].0 as i64 - cpi as i64).abs()).map(|i| t[i].1).unwrap_or(0)
    }

    pub fn dpi_decode(&self, reg: u16) -> u32 {
        if self.is_m801() {
            return crate::device::dpi_decode(reg);
        }
        let t = self.table();
        let hi = (self.dpi.1 as usize).min(t.len().saturating_sub(1));
        (self.dpi.0 as usize..=hi).find(|&i| t[i].1 == reg).map(|i| t[i].0).unwrap_or_else(|| self.dpi_min())
    }

    /// Lighting other than the Holtek driver's eight effects: the mouse's light, then its DPI
    /// light, each as the driver offers it.
    pub fn mouse_lights(&self) -> (Option<&'static MouseLight>, Option<&'static MouseLight>) {
        if self.proto == Proto::Compx {
            let has = |keys: &[&str]| keys.contains(&self.key);
            return (has(crate::compx::BAR_KEYS).then_some(&crate::compx::BAR), has(crate::compx::DPI_LIGHT_KEYS).then_some(&crate::compx::DPI_LIGHT));
        }
        if self.proto == Proto::CompxFeature {
            let has = |keys: &[&str]| keys.contains(&self.key);
            if has(crate::compx::DEV_DPI_KEYS) {
                return (has(crate::compx::DEV_MAIN_KEYS).then_some(&crate::compx::DEV_MAIN), Some(&crate::compx::DEV_DPI));
            }
            let bar = if has(crate::compx::OLD_MAIN_KEYS) {
                Some(&crate::compx::OLD_MAIN)
            } else {
                has(crate::compx::OLD_LOGO_KEYS).then_some(&crate::compx::OLD_LOGO)
            };
            let second = if has(crate::compx::OLD_DPI_KEYS) {
                Some(&crate::compx::OLD_DPI)
            } else {
                has(crate::compx::OLD_MAIN_LOGO_KEYS).then_some(&crate::compx::OLD_LOGO)
            };
            return (bar, second);
        }
        if self.is_du() {
            return (crate::du::light(self.key), None);
        }
        if matches!(self.proto, Proto::Sino | Proto::SinoBy24g) {
            return (crate::sino::light(self.key).map(|l| &l.light), None);
        }
        if self.proto == Proto::Xyui {
            return (crate::xy::light(self.key), None);
        }
        if self.proto == Proto::Libdc {
            return (Some(&crate::dc::LIGHT), None);
        }
        if self.proto == Proto::Sino8801 {
            return (Some(&crate::sino::LIGHT8801), None);
        }
        if self.proto == Proto::Sino8832 {
            return (Some(&crate::sino::LIGHT8832), None);
        }
        if self.proto == Proto::Pixart {
            return (Some(&crate::pxi::LIGHT), None);
        }
        if self.proto == Proto::Mosart {
            return (crate::mo::LIGHT_KEYS.contains(&self.key).then_some(&crate::mo::LIGHTS), None);
        }
        (None, None)
    }

    /// Lighting modes (UI tab indices) this firmware has, None = not supported here.
    pub fn light_modes(&self) -> Option<&'static [usize]> {
        match self.led {
            3 if self.key != "2850" => Some(&[0, 1, 2, 3, 4, 5, 6, 7]),
            0..=2 if self.key != "2850" => Some(&[0, 1, 2, 3, 6, 7]),
            // breathing, static, off (device::light10_block)
            10 => Some(&[0, 2, 7]),
            _ => None,
        }
    }

    /// Where this model's profiles live (the M801 keeps the original location).
    pub fn profile_dir(&self, base: &std::path::Path) -> std::path::PathBuf {
        if self.is_m801() { base.to_path_buf() } else { base.join("models").join(self.key) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VID: u16 = 0x04d9; // Holtek

    /// A K618RGB-PRO is offered as itself, not only as the keyboard it shares a password with.
    ///
    /// The vendor shipped a later revision of this keyboard that answers 03 00 00 00 00 6a and
    /// has 118 keys, and that is the same password the K621RGB-PRO answers. The registry held
    /// only an older K618 revision, which answers 03 00 00 00 00 9d, so a K618 bought today was
    /// identified as a K621 and shown its 97 keys, leaving 21 of its own unreachable. Both
    /// products now answer for that password and the dialog asks which one it is.
    #[test]
    fn a_keyboard_sharing_a_password_is_still_offered_as_itself() {
        let both = identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x00, 0x6a]);
        let keys = |k: &str| {
            both.iter()
                .find(|m| m.key == k)
                .unwrap_or_else(|| panic!("{k} does not answer that password; got {:?}",
                                          both.iter().map(|m| m.key).collect::<Vec<_>>()))
                .kb
                .expect("a keyboard")
                .keys
                .len()
        };
        assert_eq!(keys("k621rgb-pro"), 97);
        assert_eq!(keys("k618rgb-pro-b"), 118);
        // and the older revision keeps its own password to itself
        let old = identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x00, 0x9d]);
        assert_eq!(old.iter().map(|m| m.key).collect::<Vec<_>>(), ["k618rgb-pro"]);
    }

    /// The reporter in issue #43 was told his keyboard might be a dongle. It is not.
    #[test]
    fn an_unknown_id_of_a_vendor_this_knows_names_that_vendor() {
        // 062a is MosArt; his keyboard answers 062a:38b3 and 062a:8519, neither in the registry
        let kin = vendor_kin(0x062a);
        assert!(!kin.is_empty(), "062a should name the products built on it");
        assert!(identify_kbds(0x062a, 0x38b3, [0; 6]).is_empty(), "his pid is not here");
        // and a vendor nothing is built on stays silent rather than inventing a relative
        assert!(vendor_kin(0xffff).is_empty());
    }

    /// No two keys may claim the same slot of the keyboard's table.
    ///
    /// The K670-RGB had one: slot 124 appeared twice with the same default, once in a stray
    /// column of rectangles measured against a photo that is not the one shipped. Two cells
    /// for one key means remapping either writes the same byte, and the one the user did not
    /// touch then shows the other's function.
    #[test]
    fn no_keyboard_claims_one_slot_twice() {
        for m in MODELS {
            let Some(k) = m.kb else { continue };
            let mut slots: Vec<u8> = k.keys.iter().map(|x| x.matrix).collect();
            slots.sort_unstable();
            let before = slots.len();
            slots.dedup();
            assert_eq!(slots.len(), before, "{} claims a slot twice", m.key);
        }
    }

    /// Every product's picture is the size the pages are laid out for.
    ///
    /// A keyboard's drawing is the vendor's own, fitted into 650 x 300, and a mouse's is a
    /// 189 x 270 render with the button marks placed on it. Both numbers are what the pages
    /// reserve, so a picture over them is drawn past its panel and the rectangles stop
    /// landing on the keys they name. The sizes are read out of each PNG's header rather
    /// than decoded, which is all this needs.
    #[test]
    fn every_picture_is_the_size_its_page_reserves() {
        for m in MODELS {
            let Some(photo) = m.photo else { continue };
            let Some((_, png)) = crate::assets::FILES.iter().find(|(n, _)| *n == photo) else {
                panic!("{} names a picture that is not embedded: {photo}", m.key);
            };
            // PNG: 8 bytes of signature, then the IHDR length and tag, then width and height
            let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
            let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
            if m.kb.is_some() {
                assert!(w <= 650 && h <= 300, "{} draws a {w}x{h} keyboard", m.key);
                let k = m.kb.unwrap();
                assert_eq!((w, h), (k.photo_w as u32, k.photo_h as u32),
                           "{}: the entry says {}x{} and the picture is {w}x{h}", m.key, k.photo_w, k.photo_h);
            } else {
                assert_eq!((w, h), (189, 270), "{} draws a {w}x{h} mouse", m.key);
            }
        }
    }

    /// Every key is reachable: either it has a rectangle that fits its photo, or the keys tab
    /// gives it a cell of its own below the photo.
    ///
    /// 193 keys across 40 products have no usable rectangle, 139 of them 0x0. A zero-area
    /// rect is never hit by hover or pressed, and one off the photo is drawn outside the
    /// band, so before the spare cells those keys could not be remapped at all. This holds
    /// the count: it may fall, and a rise means a new entry brought more unplaced keys in.
    #[test]
    fn keys_with_no_place_on_the_photo_are_counted_so_they_stay_reachable() {
        let mut n = 0;
        let mut worst = ("", 0);
        for m in MODELS {
            let Some(k) = m.kb else { continue };
            let bad = k
                .keys
                .iter()
                .filter(|x| {
                    x.w <= 0
                        || x.h <= 0
                        || x.x as i32 + x.w as i32 > k.photo_w as i32
                        || x.y as i32 + x.h as i32 > k.photo_h as i32
                })
                .count();
            n += bad;
            if bad > worst.1 {
                worst = (m.key, bad);
            }
        }
        // 216: 36 of them are the K705WG-R-PRO, whose vendor skin draws 68 of the 104 keys
        // its table holds, and three came with the duilib keyboards. Such keys keep their
        // spare cells rather than being left out of the entry, which is what would make
        // them unassignable
        assert!(n <= 216, "{n} keys have no place on their photo, was 216 ({worst:?})");
        // and the tab lays them out 22 to a row in two rows, so no product may exceed that
        assert!(worst.1 <= 44, "{} has {} unplaced keys, more than two rows", worst.0, worst.1);
    }

    /// The mouse half of the registry, held to the things that would break on hardware
    /// nobody here owns. All 391 products pass today; this is here so they keep passing.
    ///
    /// Written after the keyboard sweep found 193 keys with no usable rectangle. The same
    /// question asked of the mice came back clean, which is worth recording rather than
    /// leaving as an untested assumption.
    ///
    /// Two checks I wrote first were wrong, and both would have fired on healthy data:
    /// `dpi` reads as a pair of cpi values but is a pair of **indices** into the sensor's
    /// table, and a button with no `mark` is not unreachable, because the mark is only the
    /// numbered badge drawn on the photo while the clickable row sits in the list beside it.
    #[test]
    fn every_mouse_can_do_its_dpi_and_its_buttons() {
        for m in MODELS {
            if m.kb.is_some() {
                continue;
            }
            let t = m.table();
            // an unknown sensor resolves to an empty table (`unwrap_or(&[])`), which leaves
            // the mouse with no dpi ladder at all rather than a wrong one
            assert!(!t.is_empty(), "{} has sensor {:#x}, which is in no table", m.key, m.sensor);
            assert!(
                (m.dpi.1 as usize) < t.len(),
                "{} tops out at index {} of a {}-step table",
                m.key, m.dpi.1, t.len()
            );
            assert!(m.dpi.0 <= m.dpi.1, "{} has dpi indices {:?}", m.key, m.dpi);
            assert!(!m.dpi_values().is_empty(), "{} offers no dpi step", m.key);
            // these protocols write `defaults` as the button table; for the rest the field is
            // unused and empty is correct, so an unconditional check here would be noise
            let needs = matches!(
                m.proto,
                Proto::Xyui | Proto::Libdc | Proto::Mosart | Proto::Sino | Proto::SinoBy24g | Proto::Sino8832 | Proto::Sino8801
            );
            if needs {
                assert!(
                    m.defaults.len() >= m.buttons.len(),
                    "{} is {:?} and has {} defaults for {} buttons",
                    m.key, m.proto, m.defaults.len(), m.buttons.len()
                );
            }
        }
    }

    /// A mouse that answers the keyboard protocol's report must not be asked for a key table.
    ///
    /// `Found::g5` asks the device's report descriptor rather than the registry, and all
    /// fifteen CompxFeature products are mice with no `kb`. Ten of them share one of two usb
    /// ids, and a shared id is exactly what makes --diagnose ask the device to tell itself
    /// apart, so that path had an `expect("keyboard")` waiting on real hardware.
    #[test]
    fn the_g5_mice_have_no_key_table_to_be_asked_for() {
        let g5: Vec<&Model> = MODELS.iter().filter(|m| matches!(m.proto, Proto::CompxFeature) && m.kb.is_none()).collect();
        assert_eq!(g5.len(), 15, "the CompxFeature mice moved; the diagnose path assumes they have no kb");
        // and they really do collide, which is what makes the path reachable
        let mut shared = 0;
        for m in &g5 {
            if MODELS.iter().filter(|o| o.vid == m.vid && o.pid == m.pid).count() > 1 {
                shared += 1;
            }
        }
        assert!(shared >= 10, "only {shared} share an id; the diagnose path may have changed");
    }

    #[test]
    fn registry_matches_rdcfg() {
        // + KUMARA K552-RGB-1, read off the keyboard (tools/re/fleet/gen_hidserv_live.py),
        // the seven keyboards of the vendor's current catalogue that this had never held, and
        // the APAS K535 and CASS K645W, whose InstallShield packages could not be unpacked
        // until tools/isoverlay.py (tools/re/fleet/hs_entry.py builds the entry), and the
        // K705WG-R-PRO, whose 1a2c:7301 was in no entry at all (xy_entry.py), and the three
        // duilib keyboards gen_duilib_kb.py could not see while it filtered on the old
        // download layout: K774-WL, K711GBP-WL and the S164W / S163 combo's keyboard, and
        // the mouse that ships in the K654-RGB / K670-RGB / K771BGP / K774-WL combos,
        // whose 320f:221c and 221d were in no entry (du_mouse_entry.py), and the K598P, whose
        // Cfg has no PSD (its driver then skips the password: an all-zero `psd`)
        assert_eq!(MODELS.len(), 400);
        let k598p = by_key("k598p").and_then(|m| m.kb).unwrap();
        assert_eq!(k598p.psd, [0; 6]);
        assert!(k598p.mbuf_left && k598p.gaoshou_planes == [2, 1, 0] && k598p.gaoshou_custom_only);
        let cobra = identify(VID, 0xfc30, 0x0100).unwrap();
        assert_eq!(cobra.key, "m711");
        assert_eq!(cobra.slot_count(), 10);
        assert_eq!(cobra.slot(8).off, 0x6a);
        assert_eq!((cobra.dpi_min(), cobra.dpi_max()), (100, 10000));
        // fc58 rev 0x300 is RDCfg's "2805" (other sensor); unknown revisions are the M801
        assert_eq!(identify(VID, 0xfc58, 0x0300).unwrap().key, "2805");
        assert_eq!(identify(VID, 0xfc58, 0x0001).unwrap().key, M801);
        assert!(identify(VID, 0x1234, 0).is_none());
        // one 2.4 GHz dongle id, five mice: told apart by CID / MID only
        assert!(needs_psd(0x25a7, 0xfa7b));
        assert_eq!(identify_psd(0x25a7, 0xfa7c, 0x33, 0x02).unwrap().key, "m994");
        assert_eq!(identify_psd(0x25a7, 0xfa7b, 0x33, 0x01).unwrap().name, "M693-RGB");
        assert!(!needs_psd(0x25a7, 0xfa68));
    }

    /// A keyboard on its dongle is a usb id of its own that the wired entries do not carry,
    /// and almost all of them share it, so the password is what names the product (issue #6).
    #[test]
    fn a_dongle_id_is_named_by_the_password() {
        let keys = |v: Vec<&Model>| v.iter().map(|m| m.key).collect::<Vec<_>>();
        let on_dongle = wireless_models(0x3554, 0xfa09);
        assert!(on_dongle.len() > 1, "{} keyboards answer to 3554:fa09", on_dongle.len());
        assert!(on_dongle.iter().any(|m| m.key == "k686-rgb-pro"));
        // the wired registry knows nothing of that id, but the scan has to look for it
        assert!(identify(0x3554, 0xfa09, 0).is_none());
        assert!(product_ids().contains(&(0x3554, 0xfa09)));
        // K686AK-RGB-PRO: KB.ini Psd=3,0,0,0,1,20 on the cable and on the dongle alike
        assert_eq!(keys(identify_wireless(0x3554, 0xfa09, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20])), ["k686-rgb-pro"]);
        assert!(identify_wireless(0x3554, 0xfa09, [0; 6]).is_empty());
        assert!(wireless_models(0x258a, 0x010c).is_empty(), "010c is the wired id");
        // every row names an entry of the registry
        for (key, ..) in WIRELESS_IDS {
            assert!(by_key(key).is_some(), "{key} is not in the registry");
        }
    }

    #[test]
    fn shared_ids_keep_every_candidate() {
        // one password, two keyboards of 258a:010c (issue #2): neither may win by position
        let both = identify_kbds(0x258a, 0x010c, [0x03, 0x00, 0x00, 0x00, 0x01, 0x20]);
        let keys: Vec<&str> = both.iter().map(|m| m.key).collect();
        assert_eq!(keys, ["k688-rgb-pro", "k686-rgb-pro"]);
        assert!(identify_kbds(0x258a, 0x010c, [0; 6]).is_empty());
        // the usb id of the CompX mice names only the first entry (issue #1): M916AK-PRO is
        // wired 3554:f55e, which 24 entries answer to, and M814W-WL comes first
        let f55e = MODELS.iter().filter(|m| m.vid == 0x3554 && m.proto == Proto::Compx
            && (m.pid == 0xf55e || m.alt_pids.contains(&0xf55e))).count();
        assert!(f55e > 1, "3554:f55e is shared, got {f55e} entries");
        assert_eq!(identify(0x3554, 0xf55e, 0).unwrap().key, "m814w-wl");
        // its CID / MID does name it: Config.ini CID "Redragon M916-PRO-1K23", [Device1] MID 5
        assert!(needs_compx_id(0x3554, 0xf55e));
        let keys = |v: Vec<&Model>| v.iter().map(|m| m.key).collect::<Vec<_>>();
        assert_eq!(keys(identify_compx(0x3554, 0xf55e, 0x17, 0x05)), ["m916-pro-1k"]);
        assert_eq!(keys(identify_compx(0x3554, 0xf55e, 0x17, 0x2e)), ["m814w-wl"]);
        // the two M913-WL shells ship the same pair: both are offered, nothing else of the id
        assert_eq!(keys(identify_compx(0x3554, 0xf55e, 0x17, 0x33)), ["m913-wl", "m913w-wl"]);
        // a pair of another id, or one no package carries, names nothing
        assert!(identify_compx(0x3554, 0xf55e, 0x17, 0x2f).is_empty());
        assert!(identify_compx(0x3554, 0xf55e, 0x17, 0xff).is_empty());
        assert!(!needs_compx_id(0x3554, 0xf54c));
    }

    #[test]
    fn m801_entry_is_the_verified_layout() {
        let m = by_key(M801).unwrap();
        let offs: Vec<u16> = (0..m.slot_count()).map(|i| m.slot(i).off).collect();
        assert_eq!(offs, [0x42, 0x46, 0x4a, 0x4e, 0x52, 0x56, 0x5a, 0x5e, 0x62, 0x9a, 0x9e]);
        // RDCfg's sensor table for this entry is the M801's hid.exe table
        let t = m.table();
        for (i, &(cpi, reg)) in t.iter().enumerate().skip(1).take(91) {
            assert_eq!(reg, crate::device::dpi_encode(cpi), "index {i} ({cpi} CPI)");
        }
    }

    #[test]
    fn sensor_codec_round_trips() {
        for m in MODELS.iter().filter(|m| !m.is_m801()) {
            for cpi in m.dpi_values() {
                assert_eq!(m.dpi_decode(m.dpi_encode(cpi)), cpi, "{} {cpi}", m.key);
            }
        }
    }

    /// No product may write two of its buttons to the same place.
    ///
    /// Every protocol addresses a button by `slot(i).off`: Holtek writes four bytes at
    /// `profile base + off`, Bydui indexes `off * 4` into the key buffer, Libdc adds it to a
    /// property id, Mosart and Pixart use it as a key number, xyui puts it in the packet. So
    /// two slots sharing an `off` is not a cosmetic duplicate: assigning one button silently
    /// reassigns the other, and the mouse obeys. Nothing in the window could show that -- the
    /// two rows are separate and both read back the same bytes, which look right.
    ///
    /// This is the mouse counterpart of `no_keyboard_claims_one_slot_twice`, and the registry
    /// is where it can be checked without owning all 391 products.
    #[test]
    fn no_product_writes_two_buttons_to_one_place() {
        for m in MODELS {
            let n = m.slot_count();
            let mut seen: Vec<(u16, usize)> = Vec::new();
            for i in 0..n {
                let off = m.slot(i).off;
                if let Some(&(_, j)) = seen.iter().find(|&&(o, _)| o == off) {
                    panic!("{} writes slot {i} and slot {j} both to {off:#x}", m.key);
                }
                seen.push((off, i));
            }
        }
    }

    /// And every one of those places has to exist on the device.
    ///
    /// The bounds come from the code that does the writing, not from the field's name: the
    /// Holtek path writes four bytes at `base + off` inside a profile block of
    /// `PROFILE_IMAGE` bytes whose first 34 hold the stage and the five DPI stages, Bydui
    /// resizes the key buffer to `4 * 6` bytes and skips anything past it, and Pixart's
    /// `code` packs button 3..=10 into a 13-byte bit stream with 11 kept apart, so an `off`
    /// of 12 would read somebody else's bits.
    ///
    /// A slot out of bounds is worse than a slot that does nothing: bd and the Holtek bulk
    /// image silently drop it, so the button looks assignable and never takes.
    #[test]
    fn every_button_has_a_place_on_the_device() {
        for m in MODELS {
            for i in 0..m.slot_count() {
                let off = m.slot(i).off as usize;
                match m.proto {
                    Proto::Holtek | Proto::HoltekBulk => {
                        assert!(
                            off + 4 <= crate::device::PROFILE_IMAGE,
                            "{} slot {i} writes {off:#x}..{:#x} of a {:#x}-byte profile",
                            m.key, off + 4, crate::device::PROFILE_IMAGE
                        );
                        assert!(off >= 34, "{} slot {i} at {off:#x} lands in the dpi stages", m.key);
                    }
                    Proto::Bydui => assert!(off * 4 + 4 <= 24, "{} slot {i} indexes {off} of 6 keys", m.key),
                    Proto::Pixart => assert!(off <= 11, "{} slot {i} is button {off}, past the stream", m.key),
                    _ => {}
                }
            }
        }
    }
}
