//! Sinowealth keyboards configured by Redragon's KeyboardDrv.exe and the keyboard
//! builds of OemDrv.exe (258a:xxxx), from the decompiled drivers (KeyboardDrv 801262a0
//! FUN_004110e0 ApplySetting, OemDrv 4f3eab8b FUN_0048a6d0 CDev916KB::ApplySetting;
//! tools/re/fleet/NOTES.md "Sinowealth keyboards"):
//!   command   feature report 5 `05 CMD ADDR 00 00 00 ..` (its size from the descriptor)
//!   data      feature report 6, 1032 bytes `06 CMD ADDR 00 40 00 00 00 data`; a read is the
//!             command, then GET feature report 6 with the data at byte 8
//!   83 / 03 ProAddr     general block (0x88 bytes KeyboardDrv, 0xfe OemDrv)
//!   84 / 04 KeyAddr     key matrix: 0x100 little-endian u32, one firmware code per matrix
//!                       index (keyinfo_to_hardware_code FUN_00489960, see `KFunc`)
//!   08 RgbTabAddr       the 7-colour table of each lighting mode (written only)
//!   05 81 ..            password: GET feature 5 = `05 01 p0..p5`, the model's Cfg PSD
//! One id (258a:0049 / 010c / 019d) serves dozens of keyboards: the password tells them
//! apart (FUN_004454d0 / FUN_00489100 compare it with Cfg.ini PSD).
//! General block (FUN_00410f70 / FUN_0048a5b0), profile part from byte 8, `o` =
//! LedModeSelectOffset (4): [o] 1 in the custom ("Gaoshou") mode, [o+1] hardware code of
//! the lighting mode, [o+2] custom colour group; from [0x16] two bytes per lighting mode
//! (LedOpt order): colour index 0-6 in the low nibble (RandomVal = colourful), then
//! SpeedHW[speed] << 4 | LightHW[brightness]. Everything else is kept as read.
//! Colour table: 21 zero bytes, then 21 bytes per mode (7 colours, components in
//! RGBIndex order); written whole, as the drivers do, unless the custom mode is active.
//!
//! xyui keyboards (DeviceDriver.exe + XYUI.dll, 1a2c:xxxx; NOTES.md "xyui keyboards"): no
//! settings memory to read, the driver keeps them in its own database. Wired, feature report
//! 7, 8 bytes: lighting `07 f7 MODE-1 COLOUR DIR SPEED BRIGHT 0` (FUN_0040ecc0; mode 4, one RGB
//! colour: `.. R G BRIGHT B`), key slots
//! `07 fa 01 SLOT KEY 01 VALUE 01` (FUN_0040e470, slots 1-10, KEY 0 / VALUE 0 = empty). The
//! app keeps the same KbConfig for them (matrix indexed by HID usage, general block laid out as
//! above) and writes all of it on every Apply.
//!
//! QMK/VIA keyboards (Redragon ships only the VIA definition; tools/re/fleet/gen_via.py): the
//! VIA raw HID protocol, 32-byte output / input reports on the usage page 0xff60 interface.
//! 04 L R C -> keycode (big endian) of layer L row R col C, 05 L R C hi lo sets it; 07 CH ID v.. /
//! 08 CH ID -> v.. a lighting value (channel and ids from the definition: brightness, effect,
//! effect speed 0-255, colour = hue, saturation), 09 CH saves the channel. Matrix index =
//! row * cols + col, codes = QMK keycodes (layer 0). The general block holds the lighting as for
//! the other keyboards (levels 0-4 scaled to 0-255).
//!
//! HidServ keyboards (InstallShield "<model>.exe" + HidServ.dll, Sonix 0c45:5004 / 5204 / 5304;
//! tools/re/fleet/gen_hidserv.py, NOTES.md "HidServ keyboards"): 64-byte output / input reports on
//! the usage page 0xff1c usage 0x92 interface, `04 SUM_lo SUM_hi CMD LEN OFF_lo OFF_hi 00 data`
//! (SUM = bytes 3-63 added up), each answered with the same layout, status in byte 7 (ff / fe =
//! refused), data from byte 8. 01 / 02 open / close a write, 03 reads the 0x2c-byte config
//! (active profile at 0x0a), 05 / 06 read / write the lighting block of 0x2a bytes per profile
//! (mode, brightness 0-5, speed 5-0, direction, 1 = colourful, R G B), 07 / 08 read / write the key
//! table, 0x7e entries of 3 bytes at profile * stride, 0x38 bytes per packet (`hs_code`). The
//! general block holds the lighting as for the other keyboards; its bytes 0-4 keep what the
//! keyboard reported (profile, R G B, colourful).
//!
//! Jieli / Witmod keyboards (Qt app + witmodSdk.dll, 4a4c:e987 / e989; tools/re/fleet/gen_jieli.py,
//! NOTES.md "Jieli keyboards"): 64-byte output reports with id 1 on USB interface 2. One id for
//! every keyboard: it answers `01 0d` with its firmware name (byte 1 = 0d, text from byte 6, up to
//! the first comma; CWitmodHid_GetHidAndFirmwareInfoStu), which names the model. The SDK maps the
//! app's command n to n + 1 on the wire (CWitmodHid_HidWriteBuff). Lighting only, write-only:
//! `01 07 00 00 00 0e TYPE BRIGHT-1 SPEED-1 R G B DIR MODETYPE ON UPDATE COLOURFUL ..` (FUN_004e3af0),
//! milliseconds & 0xffff in bytes 62-63.

//!
//! MosArt keyboards K598-KNS (062a:8566) / K599 (062a:8556), C++Builder + JVCL drivers (decompile
//! ghidra/out/k598kns.c, NOTES.md "K598-KNS / K599"): 64-byte output report 8 `08 CMD ADDR_lo ADDR_hi
//! LEN data` (FUN_004371a8), each answered by input report 8 echoing CMD (FUN_00440cac). 1 sync, 2 begin
//! write, 3 read (<= 0x3b bytes), 5 write, 7 end. Memory: area 0 at 0x000 (0x18 bytes, also feature 0x14),
//! area 1 at 0x100 (0x6a, feature 0x15: per-key flags of the custom mode, 8 x 13), area 2 at 0x180
//! (4 x 0x100 function blocks). Each area ends with a u16 checksum 0x8032 + sum of the bytes (FUN_00437d9c).
//! Area 0: [1] G-mode bits, [2] brightness, [5] colour (0-7 fixed colours, 8 colourful), [6] speed,
//! [8] effect group 0-5, [9 + group] its variant 0-2 (effect = group * 3 + variant, table DAT_006b68ec),
//! [0xf] custom mode. The app edits effect, colour, brightness and speed; the rest is kept as read. The
//! general block holds the lighting as for the other keyboards, then the two areas as read.
//!
//! Magnetic K729RGB-M (19f5:af08 wired / af28 receiver), MFC "Redragon Driver.exe" + mui.dll (decompile
//! ghidra/out/k729m.c, NOTES.md "K729RGB-M"): interface usage page 0xff00 usage 1, 65-byte output report
//! `00 55 CMD 00 SUM LEN OFF_lo OFF_hi 00 DATA[0x38]`, SUM = the low byte of the sum of bytes 5.. (FUN_00468680
//! / FUN_00468890); reads are answered `aa CMD .. LEN OFF_lo OFF_hi 00 DATA`. 1 begin, 2 end, 4 active profile
//! (answer byte 8), 5 / 6 read / write the profile's 0x20-byte settings at profile << 6 (FUN_0042cd50):
//! [4] & 0xf report rate, [8] light mode, [9] brightness 0..100, [10] 4 - speed, [11] direction,
//! [12] colourful, [13] colour index, [14..17] R G B. Modes (FUN_00437c70, names 661..684 of 1033.lan): 0x80
//! music, 0 per-key, 1..22 effects, 0xff off; config_func bits 1 brightness, 2 speed, 0x10 colourful, 0x20
//! colour. 7 / 9 read / write a key layer, 0a / 0b the per-key colours, 0d the macros (`mg_packets`). The
//! general block holds the lighting as for the other keyboards, then the 0x20 bytes as read, the profile
//! number, the key table the keys are written over and each key's slot (`mg_config`).
use crate::device::{Device, Found};

pub const MATRIX: usize = 0x100;
const BYK_MATRIX: usize = 0x7e;
pub const DATA_LEN: usize = 0x408;
const PROFILE: usize = 8;
const PAIRS: usize = 0x16;
/// Cfg [OPT] StartGp, KeyboardDrv's default (GetPrivateProfileIntW 0x20 at 0x43f6xx)
const KD_START_GP: u8 = 0x20;
pub const COLORS: usize = 7;

/// KeyboardDrv's default colour table of a mode (profile init, 0x0043f410)
pub const DEFAULT_PALETTE: [u32; COLORS] = [0xff0000, 0x0000ff, 0x00ff00, 0x8000ff, 0xfac603, 0xfa036a, 0xfa00fa];

#[derive(Debug)]
pub struct Key {
    /// rectangle on the keyboard photo
    pub x: i16,
    pub y: i16,
    pub w: i16,
    pub h: i16,
    pub matrix: u8,
    /// firmware code of the driver's default function (u32::MAX = not expressible)
    pub default: u32,
}

#[derive(Debug)]
pub struct LedOpt {
    pub hw: u8,
    pub name: &'static str,
    pub speed: bool,
    pub light: bool,
    pub color: bool,
    pub random: bool,
    /// xyui: the mode takes one RGB colour (attribute 0x10 / 0x80), sent in the light packet
    pub rgb: bool,
}

/// HidServ key table layout (the driver's per-profile stride, 0x17a or 0x200).
#[derive(Clone, Copy, Debug)]
pub struct Hs {
    pub stride: u16,
}

pub const HS_ENTRIES: usize = 0x7e;

/// Where a VIA keyboard keeps its settings (from its definition).
#[derive(Clone, Copy, Debug)]
pub struct Via {
    pub cols: u8,
    /// lighting channel and value ids (0 = absent)
    pub ch: u8,
    pub bright: u8,
    pub effect: u8,
    pub speed: u8,
    pub color: u8,
}

#[derive(Debug)]
pub struct Kbd {
    /// general block length
    pub glen: u16,
    pub pro: u8,
    pub key: u8,
    pub rgb: u8,
    pub led_off: u8,
    /// "BYK901" OemDrv builds: key matrix through feature report 9, their own key codes
    /// (`byk_code`), lighting feature report 10 (`byk_light`)
    pub byk: bool,
    /// xyui keyboard (`xy_code`, `write_config`): write-only, keys by HID usage
    pub xy: bool,
    /// QMK/VIA keyboard (`via_code`, `read_config`, `write_config`)
    pub via: Option<Via>,
    /// HidServ keyboard (`hs_code`, `read_config`, `write_config`)
    pub hs: Option<Hs>,
    /// Jieli keyboard: the firmware names it answers to `01 0d` (`jl_name`); lighting only
    pub jl: Option<&'static [&'static str]>,
    /// duilib keyboard (Evision firmware, du.rs transport; `du_code`, `du_read`, `du_packets`)
    pub du: bool,
    /// Shinetek (SOUI) build of the xyui protocol (`xy`): colour 1-based with the driver's
    /// per-mode reorder (`st_colour`), direction 1, media keys not mapped
    pub st: bool,
    /// MosArt keyboard (K598-KNS / K599; `mk_read`, `mk_write`): lighting only
    pub mk: bool,
    /// magnetic keyboard of the MFC "Redragon Driver.exe" (K729RGB-M; `mg_code`, `mg_read`, `mg_write`)
    pub mg: bool,
    /// macro records the driver writes (Cfg [OPT] MacroBufferNum) on the KeyboardDrv builds and
    /// the OemDrv ones of their 0x88-byte general block (`kd_macro_record`); 0 = none, as the
    /// CDev916KB class of OemDrv writes none
    pub mbuf: u8,
    /// the build records a right-hand modifier as the left one (K598P's OemDrv 1c1026da)
    pub mbuf_left: bool,
    /// hardware code of the mode the driver flags as its custom ("Gaoshou") one in the general
    /// block's [o], when Cfg [OPT] GaoshouIndex does not land on the usual Self-define (21):
    /// KeyboardDrv compares the LedOpt's 0-based place with GaoshouIndex (FUN_00410f70), which
    /// is 20 in 49 of the 50 packages and 18 (LedOpt19, hw 19) in the K568RGB-2's. 0 = the rule
    /// of `custom_hw`.
    pub gaoshou: u8,
    /// KeyboardDrv's per-key colours of the custom mode (Gaoshou groups, `kd_led_matrix`): the keys
    /// each group lights by default, as HID usages (Cfg [OPT] GaoshouKey<n> for n up to
    /// GaoshouGroupNum, VK codes there), and the colour they get (clrGaoshou, red when absent).
    /// Empty: the keyboard has no such matrix this app writes.
    pub gaoshou_keys: &'static [&'static [u8]],
    pub gaoshou_colour: u32,
    /// the plane of each group the red, green and blue go to: RGBIndex in KeyboardDrv and the
    /// OemDrv builds e4a9ef3d / 6993c8ef, fixed 2, 1, 0 in the OemDrv builds de31fe08 / 1c1026da
    pub gaoshou_planes: [u8; 3],
    /// the matrix goes out only while the custom mode is on (OemDrv e4a9ef3d, de31fe08,
    /// 1c1026da: `flags & 0xc` and the mode at GaoshouIndex); KeyboardDrv sends it on every Apply
    pub gaoshou_custom_only: bool,
    /// the groups of `gaoshou_keys` the user may paint, a bit each: all of them on the
    /// KeyboardDrv / OemDrv 0x88 keyboards; on the BYK901 ones only the "custom" game groups,
    /// Cfg GameCustomMask or else those from ColorCustomIndex (8 when absent) on, the others
    /// being key sets the firmware holds
    pub paint_groups: u16,
    /// xyui keyboard (not Shinetek): the colour buttons of its build (`xy_packets`)
    pub xy_light: Option<XyLight>,
    /// password the keyboard answers to 05 81 (Cfg.ini PSD)
    pub psd: [u8; 6],
    pub keys: &'static [Key],
    pub leds: &'static [LedOpt],
    pub light: &'static [u8],
    pub speed: &'static [u8],
    pub rgbi: [u8; 3],
    pub random: u8,
    /// photo size
    pub photo_w: u16,
    pub photo_h: u16,
}

impl Kbd {
    /// Firmware code of `f` for this keyboard.
    pub fn code(&self, f: &KFunc) -> u32 {
        if matches!(f, KFunc::Macro(_)) && self.st {
            return u32::MAX;
        }
        if let KFunc::Media(u) = *f {
            let extra = MEDIA.iter().position(|m| m.0 == u).is_some_and(|i| i >= MEDIA_COMMON);
            // the xyui and VIA tables answer for themselves; the default path is CDev916KB /
            // CDevG5KB, whose driver encodes all twenty
            let proven = self.xy || self.via.is_some() || !(self.byk || self.hs.is_some() || self.du);
            if extra && !proven {
                return u32::MAX;
            }
        }
        if self.byk {
            byk_code(f)
        } else if self.xy {
            if self.st && matches!(f, KFunc::Media(_)) { u32::MAX } else { xy_code(f) }
        } else if self.via.is_some() {
            via_code(f)
        } else if self.hs.is_some() {
            hs_code(f)
        } else if self.du {
            du_code(f)
        } else if self.mg {
            mg_code(f)
        } else if self.jl.is_some() {
            jl_code(f)
        } else {
            f.encode()
        }
    }

    pub fn func(&self, c: u32) -> KFunc {
        if self.byk {
            byk_func(c)
        } else if self.xy {
            xy_func(c)
        } else if self.via.is_some() {
            via_func(c)
        } else if self.hs.is_some() {
            hs_func(c)
        } else if self.du {
            du_func(c)
        } else if self.mg {
            mg_func(c)
        } else if self.jl.is_some() {
            jl_func(c)
        } else {
            KFunc::decode(c)
        }
    }

    /// Macros reach the keyboard by a write of its own (VIA, xyui, HidServ, duilib, K729RGB-M, Jieli,
    /// KeyboardDrv): the G5 blocks hold theirs in `g5_write`, every other family is refused one in `code`.
    pub fn takes_macros(&self) -> bool {
        self.via.is_some() || self.xy && !self.st || self.hs.is_some() || self.du || self.mg || self.jl.is_some() || self.mbuf > 0
    }

    /// Key combinations can be assigned.
    pub fn combos(&self) -> bool {
        !self.xy && self.hs.is_none()
    }

    /// Mouse buttons can be assigned (VIA: their keycodes changed between protocol versions;
    /// HidServ: left / right / middle only).
    pub fn mouse_keys(&self) -> bool {
        !self.xy && self.via.is_none() && self.hs.is_none()
    }

    /// Nothing to read back: the app keeps the settings and sends them (xyui, Jieli).
    /// A Jieli keyboard with a side strip (`jl_side_light`): a layout with one, unless the
    /// keyboard reported no side modes (FUN_004e71b0, "The device has no atmosphere lamp").
    pub fn jl_side(&self) -> bool {
        self.jl.is_some_and(|n| n.iter().any(|n| JL_SIDE.contains(n)))
            && self.jl_reported().is_none_or(|(_, side)| side.is_none_or(|z| !z.types.is_empty()))
    }

    /// A Jieli magnetic keyboard: the driver asks the switch settings of a firmware it lists or
    /// whose name has "HE" (FUN_004898a0), which every Jieli firmware here has.
    pub fn jl_he(&self) -> bool {
        self.jl.is_some_and(|n| n.iter().any(|n| n.contains("HE")))
    }

    /// The zones (keys, side strip) a Jieli keyboard of these firmwares reported (`jl_identify`).
    fn jl_reported(&self) -> Option<(Option<JlZone>, Option<JlZone>)> {
        let names = self.jl?;
        let seen = JL_ZONES.lock().ok()?;
        seen.iter().find(|(n, ..)| names.contains(&n.as_str())).map(|(_, k, s)| (k.clone(), s.clone()))
    }

    /// The brightness and speed steps of the keys' lighting, or of a Jieli side strip's. A Jieli
    /// keyboard's are the positions of the driver's two sliders, 0 to the count the keyboard
    /// reported (`JlZone`); both zones share the sliders, so a count of 0 leaves the one before
    /// (the keys': 5, the sliders as built, FUN_004d65a0). Everything else: the tables.
    pub fn steps(&self, side: bool) -> (&'static [u8], &'static [u8]) {
        let Some((keys, strip)) = self.jl_reported() else { return (self.light, self.speed) };
        let pick = |z: &Option<JlZone>, f: fn(&JlZone) -> u8, before: u8| z.as_ref().map(f).filter(|&n| n != 0).unwrap_or(before);
        let (mut bright, mut speed) = (pick(&keys, |z| z.bright, 5), pick(&keys, |z| z.speed, 5));
        if side {
            (bright, speed) = (pick(&strip, |z| z.bright, bright), pick(&strip, |z| z.speed, speed));
        }
        (&STEPS[..=bright as usize], &STEPS[..=speed as usize])
    }

    pub fn write_only(&self) -> bool {
        self.xy || self.jl.is_some()
    }

    /// Key entries the app may leave as the keyboard has them (u32::MAX in the matrix).
    fn keeps_unset(&self) -> bool {
        self.via.is_some() || self.hs.is_some() || self.du || self.mg
    }

    /// Does this keyboard keep its key table in an order of its own (`hs_slot`)?
    pub fn hs_keys(&self) -> bool {
        self.hs.is_some()
    }

    /// The row of colour buttons xyui mode `mode` shows (`XyLight`).
    pub fn xy_row(&self, mode: usize) -> Option<&[u32; 8]> {
        self.xy_light.as_ref()?.row(mode)
    }

    /// The colours of mode `l` can be changed (xyui: fixed colours, except one RGB colour).
    pub fn colour_picker(&self, l: &LedOpt) -> bool {
        !self.mk && !self.mg && (!self.xy || (l.hw == 4 && l.rgb))
    }

    pub fn default_palette(&self) -> [u32; COLORS] {
        if self.xy {
            XY_PALETTE
        } else if self.mk {
            MK_PALETTE
        } else {
            DEFAULT_PALETTE
        }
    }

    /// Hardware code of the custom (per-key colour) mode, when the keyboard has one.
    /// The mode that lights every key on its own, which is 21 where the app met it first and
    /// 20 ("Coastal") on the HidServ keyboards.
    pub fn custom_hw(&self) -> Option<u8> {
        // Jieli: ledType 10 ("Custom", FUN_004e5880), hw = ledType + 1
        let want = if self.hs.is_some() { 20 } else if self.mg { 0 } else if self.gaoshou != 0 { self.gaoshou } else if self.jl.is_some() { 11 } else { 21 };
        self.leds.iter().any(|l| l.hw == want).then_some(want)
    }

    pub fn custom_index(&self) -> Option<usize> {
        self.leds.iter().position(|l| Some(l.hw) == self.custom_hw())
    }

    /// Can the colour of one key be read and written? The HidServ keyboards, whose table
    /// `hs_colour` finds, the K729RGB-M (`mg_colours`) and the Jieli ones (`jl_custom`). The others list a mode that lights
    /// every key on its own, so `custom_index` is Some for them too, but nothing here can edit
    /// what it shows.
    pub fn paints_keys(&self) -> bool {
        (self.hs.is_some() || self.mg || self.jl.is_some() || !self.gaoshou_keys.is_empty()) && self.custom_index().is_some()
    }

    /// The mode byte that turns the lights off: 0, except on the K729RGB-M, whose 0 is its
    /// per-key mode ("Custom Light") and whose off is ff.
    pub fn off_hw(&self) -> u8 {
        if self.mg { 0xff } else { 0 }
    }
}

/// What a key does, as the firmware codes it (wire bytes [type, 0, b2, b3]).
#[derive(Clone, Debug, PartialEq)]
pub enum KFunc {
    /// keyboard usage (0xe0-0xe7 = modifier) with modifier mask
    Key { usage: u8, mods: u8 },
    /// 0 left, 1 right, 2 middle, 3 back, 4 forward
    Mouse(u8),
    /// consumer page usage
    Media(u16),
    Fn,
    Disabled,
    /// the macro at this index of `KbConfig::macros`; only a CDevG5KB keyboard on its cable
    /// holds one this app can write (`g5::macro_block`)
    Macro(u8),
    Raw(u32),
}

/// What `KFunc::Macro(i)` is held as in a `KbConfig`: `03 00 00 i`. A macro binding the keyboard
/// holds is `03 mode count id` with a mode of 1, 2 or 4, so the 0 here never collides with one.
pub fn macro_code(i: u8) -> u32 {
    3 | (i as u32) << 24
}

/// The index of a `macro_code`, when `c` is one.
pub fn macro_index(c: u32) -> Option<u8> {
    (c & 0x00ff_ffff == 3).then_some((c >> 24) as u8)
}

/// Media keys offered in the menu (usage, name).
///
/// The first eleven every keyboard family has. The rest are the ones the vendor's own drivers
/// add on top, and only where a driver shows it: CDev916KB and CDevG5KB answer all twenty (both
/// `keyinfo_to_hardware_code` run under emulation, tools/re/emu/k2h.py), the xyui and VIA
/// keyboards the web ones of their own tables (`XY_MEDIA`, `VIA_MEDIA`). `Kbd::code` turns an
/// extra away on the other families rather than send a usage their driver was never seen to.
pub const MEDIA: [(u16, &str); 20] = [
    (0xcd, "Play/Pause"), (0xb7, "Stop"), (0xb6, "Previous"), (0xb5, "Next"), (0xe9, "Volume +"),
    (0xea, "Volume -"), (0xe2, "Mute"), (0x183, "Media player"), (0x18a, "Mail"), (0x192, "Calculator"),
    (0x223, "Browser"),
    (0x194, "My computer"), (0x221, "Search"), (0x224, "Web back"), (0x225, "Web forward"),
    (0x226, "Web stop"), (0x227, "Web refresh"), (0x22a, "Favorites"), (0x6f, "Brightness +"),
    (0x70, "Brightness -"),
];

/// Where the media keys every family has end in `MEDIA`.
pub const MEDIA_COMMON: usize = 11;

impl KFunc {
    pub fn decode(c: u32) -> KFunc {
        let b = c.to_le_bytes();
        match b[0] {
            _ if c == 0 => KFunc::Disabled,
            0x20 if c == 0x20 => KFunc::Fn,
            0 if b[3] != 0 => KFunc::Key { usage: b[3], mods: b[2] },
            6 if (0xe0..=0xe7).contains(&b[3]) && b[1] == 0 && b[2] == 0 => KFunc::Key { usage: b[3], mods: 0 },
            7 if (0xf0..=0xf4).contains(&b[3]) && b[1] == 0 && b[2] == 0 => KFunc::Mouse(b[3] - 0xf0),
            4 if b[1] == 0 => KFunc::Media((b[2] as u16) << 8 | b[3] as u16),
            3 if b[1] == 0 && b[2] == 0 => KFunc::Macro(b[3]),
            _ => KFunc::Raw(c),
        }
    }

    pub fn encode(&self) -> u32 {
        match *self {
            KFunc::Key { usage, mods } if (0xe0..=0xe7).contains(&usage) && mods == 0 => (usage as u32) << 24 | 6,
            KFunc::Key { usage, mods } => (usage as u32) << 24 | (mods as u32) << 16,
            KFunc::Mouse(n) => (0xf0 + n.min(4) as u32) << 24 | 7,
            KFunc::Media(u) => ((u & 0xff) as u32) << 24 | ((u >> 8) as u32) << 16 | 4,
            KFunc::Fn => 0x20,
            KFunc::Disabled => 0,
            KFunc::Macro(i) => macro_code(i),
            KFunc::Raw(c) => c,
        }
    }
}

/// Key codes of the "BYK901" builds (OemDrv 6fccdd79 / c755de9a keyinfo_to_hardware_code
/// FUN_00402b30): key [0, mods, usage, 2nd usage], Fn 0x00b00000, mouse [0x10, f0+n, 0, 0]
/// (its f3/f4 swapped against KeyboardDrv's for the same menu entry), consumer
/// [1, 0, usage hi, usage lo].
fn byk_code(f: &KFunc) -> u32 {
    match *f {
        KFunc::Key { usage, mods } => (usage as u32) << 16 | (mods as u32) << 8,
        KFunc::Mouse(n) => (0xf0 + [0, 1, 2, 4, 3][n.min(4) as usize]) << 8 | 0x10,
        KFunc::Media(u) => ((u & 0xff) as u32) << 24 | ((u >> 8) as u32) << 16 | 1,
        KFunc::Fn => 0xb00000,
        KFunc::Disabled => 0,
        KFunc::Macro(i) => macro_code(i),
        KFunc::Raw(c) => c,
    }
}

fn byk_func(c: u32) -> KFunc {
    if let Some(i) = macro_index(c) {
        return KFunc::Macro(i);
    }
    let b = c.to_le_bytes();
    match b[0] {
        _ if c == 0 => KFunc::Disabled,
        _ if c == 0xb00000 => KFunc::Fn,
        0 if b[2] != 0 && b[3] == 0 => KFunc::Key { usage: b[2], mods: b[1] },
        0x10 if (0xf0..=0xf4).contains(&b[1]) && b[2] == 0 && b[3] == 0 => KFunc::Mouse([0, 1, 2, 4, 3][(b[1] - 0xf0) as usize]),
        1 if b[1] == 0 => KFunc::Media((b[2] as u16) << 8 | b[3] as u16),
        _ => KFunc::Raw(c),
    }
}

/// xyui key values: HID usage, 1 = disabled, e8-f9 consumer functions (XYUI.dll
/// KeyFuncControl::InitItemInfo, type 2), here with their consumer usage.
const XY_MEDIA: [(u8, u16); 18] = [
    (0xe8, 0x183), (0xe9, 0xea), (0xea, 0xe9), (0xeb, 0xe2), (0xec, 0xb7), (0xed, 0xb6), (0xee, 0xcd),
    (0xef, 0xb5), (0xf0, 0x18a), (0xf1, 0x223), (0xf2, 0x192), (0xf3, 0x224), (0xf4, 0x225), (0xf5, 0x226),
    (0xf6, 0x227), (0xf7, 0x221), (0xf8, 0x22a), (0xf9, 0x194),
];

/// The xyui RGB sliders' presets in COLOUR order (the one RGB colour of mode 4, attribute 0x10).
pub const XY_PALETTE: [u32; COLORS] = [0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff, 0xffffff];

/// An xyui colour button showing a btn_colorful*.png rather than a colour.
pub const XY_COLOURFUL: u32 = 0x100_0000;

/// What the light page of an xyui keyboard's driver build offers (DeviceDriver.exe FUN_0041d920
/// in the S155 build; gen_xyui.py ROWS): rows of 8 colour buttons, a mode's attribute showing one
/// of them (0x40 the first, 0x80 the second, 0x1000 the third). A click stores the button's place
/// in its row as the colorindex the light packet carries; the record starts at 0 (FUN_0041d6f0).
#[derive(Clone, Copy, Debug)]
pub struct XyLight {
    /// RGB, or XY_COLOURFUL
    pub rows: [[u32; 8]; 3],
    /// each mode's row, 1-based (0: none, the colorindex stays 0)
    pub leds: &'static [u8],
    /// the K521-PRO build family (FUN_0040f4f0): no `07 f7 00` before mode 8, mode 9's speed
    /// sent like the others'
    pub plain: bool,
}

impl XyLight {
    pub fn row(&self, mode: usize) -> Option<&[u32; 8]> {
        self.rows.get((*self.leds.get(mode)? as usize).checked_sub(1)?)
    }
}
/// MosArt keyboards: the first 7 fixed colours (DAT_006b6854; the 8th is white)
pub const MK_PALETTE: [u32; COLORS] = [0xff0000, 0xff5500, 0xffff00, 0x00ff00, 0x00ffff, 0x0000ff, 0xff00ff];

fn xy_code(f: &KFunc) -> u32 {
    match *f {
        KFunc::Key { usage, .. } => usage as u32,
        KFunc::Media(u) => XY_MEDIA.iter().find(|m| m.1 == u).map_or(u32::MAX, |m| m.0 as u32),
        KFunc::Disabled => 1,
        // its own slot (`xy_macro_packets`), not a value of the simple ones
        KFunc::Macro(i) => macro_code(i),
        KFunc::Raw(c) => c,
        KFunc::Mouse(_) | KFunc::Fn => u32::MAX,
    }
}

fn xy_func(c: u32) -> KFunc {
    if let Some(i) = macro_index(c) {
        return KFunc::Macro(i);
    }
    match c {
        1 => KFunc::Disabled,
        _ if c > 0xff => KFunc::Raw(c),
        _ => XY_MEDIA.iter().find(|m| m.0 as u32 == c).map_or(KFunc::Key { usage: c as u8, mods: 0 }, |m| KFunc::Media(m.1)),
    }
}

/// QMK media keycodes (KC_AUDIO_MUTE ..) with their consumer usage.
const VIA_MEDIA: [(u16, u16); 18] = [
    (0xa8, 0xe2), (0xa9, 0xe9), (0xaa, 0xea), (0xab, 0xb5), (0xac, 0xb6), (0xad, 0xb7), (0xae, 0xcd),
    (0xaf, 0x183), (0xb1, 0x18a), (0xb2, 0x192), (0xb3, 0x194), (0xb4, 0x221), (0xb5, 0x223), (0xb6, 0x224),
    (0xb7, 0x225), (0xb8, 0x226), (0xb9, 0x227), (0xba, 0x22a),
];

/// QMK keycode: basic keycode (HID usage) with modifier bits 8-11 (ctrl shift alt gui),
/// bit 12 = right-hand ones; KFunc mods: low nibble left, high nibble right.
fn via_code(f: &KFunc) -> u32 {
    match *f {
        KFunc::Key { usage, mods } if mods & 0xf0 != 0 => 0x1000 | ((mods >> 4) as u32) << 8 | usage as u32,
        KFunc::Key { usage, mods } => ((mods & 0xf) as u32) << 8 | usage as u32,
        KFunc::Media(u) => VIA_MEDIA.iter().find(|m| m.1 == u).map_or(u32::MAX, |m| m.0 as u32),
        KFunc::Disabled => 0,
        // a keycode of its own once the protocol version is known (`via_macro_base`)
        KFunc::Macro(i) => macro_code(i),
        KFunc::Raw(c) => c,
        KFunc::Mouse(_) | KFunc::Fn => u32::MAX,
    }
}

fn via_func(c: u32) -> KFunc {
    let (usage, m) = ((c & 0xff) as u8, (c >> 8) & 0xf);
    if let Some(i) = macro_index(c) {
        return KFunc::Macro(i);
    }
    match c {
        0 => KFunc::Disabled,
        _ if c > 0x1fff => KFunc::Raw(c),
        _ if c & 0x1f00 == 0 => VIA_MEDIA.iter().find(|v| v.0 as u32 == c).map_or(KFunc::Key { usage, mods: 0 }, |v| KFunc::Media(v.1)),
        _ if c & 0x1000 != 0 => KFunc::Key { usage, mods: (m as u8) << 4 },
        _ => KFunc::Key { usage, mods: m as u8 },
    }
}

/// HidServ key entry [b0, b1, b2] as b0 | b1 << 8 | b2 << 16 (FUN_004378a0): key [02 02 usage],
/// modifier [02 01 mask], mouse button [01 01 mask], wheel [01 05 01/ff], consumer
/// [03 usage lo, usage hi], macro [05 01 n], disabled 0.
fn hs_code(f: &KFunc) -> u32 {
    match *f {
        KFunc::Key { usage, mods: 0 } if (0xe0..=0xe7).contains(&usage) => 0x0102 | 1 << (16 + usage - 0xe0),
        KFunc::Key { usage, mods: 0 } => 0x0202 | (usage as u32) << 16,
        KFunc::Mouse(n) if n < 3 => 0x0101 | 1 << (16 + n),
        KFunc::Media(u) => 3 | (u as u32 & 0xffff) << 8,
        KFunc::Disabled => 0,
        // [05 01 n] once the library is known (`hs_library`)
        KFunc::Macro(i) => macro_code(i),
        KFunc::Raw(c) => c,
        KFunc::Key { .. } | KFunc::Mouse(_) | KFunc::Fn => u32::MAX,
    }
}

fn hs_func(c: u32) -> KFunc {
    if let Some(i) = macro_index(c) {
        return KFunc::Macro(i);
    }
    let [a, b, v, _] = c.to_le_bytes();
    match (a, b) {
        _ if c == 0 => KFunc::Disabled,
        _ if c > 0xffffff => KFunc::Raw(c),
        (2, 2) => KFunc::Key { usage: v, mods: 0 },
        (2, 1) if v.count_ones() == 1 => KFunc::Key { usage: 0xe0 + v.trailing_zeros() as u8, mods: 0 },
        (1, 1) if matches!(v, 1 | 2 | 4) => KFunc::Mouse(v.trailing_zeros() as u8),
        (3, _) => KFunc::Media((c >> 8) as u16),
        _ => KFunc::Raw(c),
    }
}

/// duilib key entry [type, p1, p2] as type | p1 << 8 | p2 << 16 (du.rs, Keyboard.json
/// KeyList): key [20 modifier mask, usage] (a modifier alone: [20 mask 00]), mouse button
/// [10 mask], consumer [30 usage lo, usage hi], Fn [a0 01], macro keys [d0 a2 n], disabled 0.
/// A macro is kept as `macro_code` and becomes [70 n mode] / [71 n times] on Apply (`du_macros`).
fn du_code(f: &KFunc) -> u32 {
    match *f {
        KFunc::Key { usage, mods: 0 } if (0xe0..=0xe7).contains(&usage) => 0x20 | 1 << (8 + usage - 0xe0),
        KFunc::Key { usage, mods } => 0x20 | (mods as u32) << 8 | (usage as u32) << 16,
        KFunc::Mouse(n) if n < 5 => 0x10 | 1 << (8 + n),
        KFunc::Media(u) => 0x30 | (u as u32 & 0xffff) << 8,
        KFunc::Fn => 0x01a0,
        KFunc::Disabled => 0,
        KFunc::Macro(i) => macro_code(i),
        KFunc::Raw(c) => c,
        KFunc::Mouse(_) => u32::MAX,
    }
}

fn du_func(c: u32) -> KFunc {
    if let Some(i) = macro_index(c) {
        return KFunc::Macro(i);
    }
    let [a, b, v, _] = c.to_le_bytes();
    match a {
        _ if c == 0 => KFunc::Disabled,
        _ if c > 0xffffff => KFunc::Raw(c),
        0x20 if v == 0 && b.count_ones() == 1 => KFunc::Key { usage: 0xe0 + b.trailing_zeros() as u8, mods: 0 },
        0x20 if v != 0 => KFunc::Key { usage: v, mods: b },
        0x10 if b.count_ones() == 1 && b < 0x20 => KFunc::Mouse(b.trailing_zeros() as u8),
        0x30 => KFunc::Media((c >> 8) as u16),
        0xa0 if c == 0x01a0 => KFunc::Fn,
        _ => KFunc::Raw(c),
    }
}

/// K729RGB-M key entry [type, p1, p2] as type | p1 << 8 | p2 << 16 (FUN_0042e290): key [10 modifier
/// mask, usage] (a modifier alone: [10 mask 00], FUN_0046bb00), mouse button [20 mask] (the
/// driver's left 1, right 2, middle 4, back 8, forward 0x10), consumer [30 usage lo, usage hi], Fn
/// [f0 ff 01] (the layouts' 0x1ff), disabled [10 00 00]. A macro is kept as `macro_code` and becomes
/// [70 n v] on Apply (`mg_macros`).
fn mg_code(f: &KFunc) -> u32 {
    match *f {
        KFunc::Key { usage, mods: 0 } if (0xe0..=0xe7).contains(&usage) => 0x10 | 1 << (8 + usage - 0xe0),
        KFunc::Key { usage, mods } => 0x10 | (mods as u32) << 8 | (usage as u32) << 16,
        KFunc::Mouse(n) if n < 5 => 0x20 | 1 << (8 + n),
        KFunc::Media(u) => 0x30 | (u as u32 & 0xffff) << 8,
        KFunc::Fn => 0x01fff0,
        KFunc::Disabled => 0x10,
        KFunc::Macro(i) => macro_code(i),
        KFunc::Raw(c) => c,
        KFunc::Mouse(_) => u32::MAX,
    }
}

fn mg_func(c: u32) -> KFunc {
    if let Some(i) = macro_index(c) {
        return KFunc::Macro(i);
    }
    let [a, b, v, _] = c.to_le_bytes();
    match a {
        _ if c > 0xffffff => KFunc::Raw(c),
        0x10 if c == 0x10 => KFunc::Disabled,
        0x10 if v == 0 && b.count_ones() == 1 => KFunc::Key { usage: 0xe0 + b.trailing_zeros() as u8, mods: 0 },
        0x10 if v != 0 => KFunc::Key { usage: v, mods: b },
        0x20 if v == 0 && b.count_ones() == 1 && b < 0x20 => KFunc::Mouse(b.trailing_zeros() as u8),
        0x30 => KFunc::Media((c >> 8) as u16),
        0xf0 if c == 0x01fff0 => KFunc::Fn,
        _ => KFunc::Raw(c),
    }
}

/// Jieli key entry [type, b1, b2, b3] as little-endian u32 (FUN_004a0120, the app's Apply): key
/// [00 usage], Fn [01] (what the app writes for the Fn key, Dec -10), disabled [00 00 00 00],
/// combination [13 modifier usage, key] or [13 modifier, modifier, key] (FUN_004b1580: the first
/// two modifiers of the mask, lowest bit first), consumer function [07 n] (FUN_004b1390,
/// `JL_MEDIA`), mouse button [12 00 mask] (FUN_004b14e0: left 1, right 2, middle 4, back 8,
/// forward 0x10). A macro is kept as `macro_code` and becomes [10 Dec slot] on Apply (`jl_tables`).
const JL_MEDIA: [(u8, u16); 15] = [
    (0x10, 0xe9), (0x11, 0xea), (0x12, 0xe2), (0x13, 0xcd), (0x14, 0xb5), (0x15, 0xb6), (0x16, 0xb7), (0x17, 0x183),
    (0x30, 0x192), (0x32, 0x194), (0x34, 0x18a), (0x23, 0x223), (0x20, 0x221), (0x38, 0x6f), (0x39, 0x70),
];

fn jl_code(f: &KFunc) -> u32 {
    match *f {
        KFunc::Key { usage, mods: 0 } => (usage as u32) << 8,
        KFunc::Key { usage, mods } => {
            let m: Vec<u32> = (0..8).filter(|b| mods >> b & 1 != 0).map(|b| 0xe0 + b).collect();
            match m[..] {
                [a] => 0x13 | a << 8 | (usage as u32) << 16,
                [a, b] => 0x13 | a << 8 | b << 16 | (usage as u32) << 24,
                _ => u32::MAX,
            }
        }
        KFunc::Media(u) => JL_MEDIA.iter().find(|m| m.1 == u).map_or(u32::MAX, |m| 7 | (m.0 as u32) << 8),
        KFunc::Mouse(n) if n < 5 => 0x12 | 1 << (16 + n),
        KFunc::Fn => 1,
        KFunc::Disabled => 0,
        KFunc::Macro(i) => macro_code(i),
        KFunc::Raw(c) => c,
        KFunc::Mouse(_) => u32::MAX,
    }
}

fn jl_func(c: u32) -> KFunc {
    if let Some(i) = macro_index(c) {
        return KFunc::Macro(i);
    }
    let [t, a, b, k] = c.to_le_bytes();
    let modifier = |u: u8| (0xe0..=0xe7).contains(&u);
    match t {
        _ if c == 0 => KFunc::Disabled,
        1 if c == 1 => KFunc::Fn,
        0 if b == 0 && k == 0 => KFunc::Key { usage: a, mods: 0 },
        7 if b == 0 && k == 0 => JL_MEDIA.iter().find(|m| m.0 == a).map_or(KFunc::Raw(c), |m| KFunc::Media(m.1)),
        0x12 if a == 0 && k == 0 && b.count_ones() == 1 && b < 0x20 => KFunc::Mouse(b.trailing_zeros() as u8),
        0x13 if modifier(a) && modifier(b) && k != 0 => KFunc::Key { usage: k, mods: 1 << (a - 0xe0) | 1 << (b - 0xe0) },
        0x13 if modifier(a) && k == 0 => KFunc::Key { usage: b, mods: 1 << (a - 0xe0) },
        _ => KFunc::Raw(c),
    }
}

/// Lighting settings of one mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// colour index 0-6, or `COLORS` = colourful
    pub color: u8,
    pub speed: u8,
    pub bright: u8,
}

/// What the keyboard holds (blocks as read, edited in place).
#[derive(Clone, Debug, PartialEq)]
pub struct KbConfig {
    pub general: Vec<u8>,
    pub matrix: Vec<u32>,
    /// One colour per key of the layout, by `Key::matrix` as `matrix` is, for the mode that
    /// lights each key on its own (`Kbd::custom_hw`). Empty when the keyboard has no such mode,
    /// `u32::MAX` for a key whose colour is not known.
    pub colours: Vec<u32>,
    /// Whether the lighting in here came off the keyboard.
    ///
    /// A keyboard that does not answer its lighting block is still worth showing for its keys,
    /// so it is shown with this false rather than dropped. What must not happen is the window
    /// treating the untouched default as a reading: an unfilled config is mode 0, which is a
    /// real mode meaning off, so the window stated the lights were off and an apply built from
    /// it wrote that (issue #2, over Bluetooth). Nothing writes the lighting while this is
    /// false.
    pub light_read: bool,
    /// Whether `colours` are the game-mode colours of a CDevG5KB keyboard, read off its Game
    /// block (`g5::game_colours`): those keyboards' per-key colours, painted and written back
    /// although the registry lists no Gaoshou groups for them.
    pub game: bool,
    /// The macros `KFunc::Macro` points into, in the order the keyboard numbers them once
    /// `order_macros` has run: the order their keys are first met in, as the driver numbers them.
    pub macros: Vec<crate::model::Macro>,
    /// The K729RGB-M's switch performance table as read (`mg_perf`), 8 bytes a slot; empty for
    /// every other keyboard.
    pub perf: Vec<u8>,
}

impl KbConfig {
    pub fn new(general: Vec<u8>, matrix: Vec<u32>) -> KbConfig {
        KbConfig { general, matrix, colours: Vec::new(), light_read: false, game: false, macros: Vec::new(), perf: Vec::new() }
    }

    /// Bind `key` (a matrix slot) to the macro `m`, keeping one copy of each macro by name.
    pub fn set_macro(&mut self, slot: usize, m: &crate::model::Macro) {
        let i = match self.macros.iter().position(|x| x.name == m.name) {
            Some(i) => {
                self.macros[i] = m.clone();
                i
            }
            None => {
                self.macros.push(m.clone());
                self.macros.len() - 1
            }
        };
        if let Some(c) = self.matrix.get_mut(slot) {
            *c = macro_code(i as u8);
        }
    }

    pub fn blank(kb: &Kbd) -> KbConfig {
        // VIA: no default keymap known, HidServ: Fn / macro entries; u32::MAX = keep what the
        // keyboard has
        let mut matrix = vec![if kb.keeps_unset() { u32::MAX } else { 0u32 }; MATRIX];
        for k in kb.keys {
            if k.default != u32::MAX {
                matrix[k.matrix as usize] = k.default;
            }
        }
        if kb.mg {
            // the profile's Fn layers, nothing known of them: kept as the keyboard has them
            matrix.resize(MG_LAYERS * MATRIX, u32::MAX);
        }
        let mut c = KbConfig::new(vec![0; kb.glen as usize], matrix);
        if kb.jl_he() {
            // no key set yet: the driver sends only the keys it was given settings for
            c.perf = vec![0; JL_PERF];
        }
        if kb.mg {
            // until a keyboard answers, each key in a slot of its own (a read files them by
            // the table, `mg_slots`)
            let b = mg_keys_base(kb) + MG_TABLE;
            for (i, s) in c.general[b..b + kb.keys.len()].iter_mut().enumerate() {
                *s = i as u8;
            }
        }
        // never "everything off": first ordinary mode, full brightness, mid speed
        let (bright, speed) = kb.steps(false);
        for i in 0..kb.leds.len() {
            c.set_light(kb, i, Light { color: 0, speed: (speed.len() / 2) as u8, bright: bright.len().saturating_sub(1) as u8 });
        }
        if let Some(i) = kb.leds.iter().position(|l| l.hw != kb.off_hw() && Some(l.hw) != kb.custom_hw()) {
            c.set_mode(kb, i, None);
        }
        c
    }

    fn p(&self, i: usize) -> u8 {
        self.general.get(PROFILE + i).copied().unwrap_or(0)
    }

    fn set_p(&mut self, i: usize, v: u8) {
        if let Some(b) = self.general.get_mut(PROFILE + i) {
            *b = v;
        }
    }

    /// Index of the active lighting mode in `kb.leds`.
    pub fn mode(&self, kb: &Kbd) -> usize {
        let hw = self.p(kb.led_off as usize + 1);
        kb.leds.iter().position(|l| l.hw == hw).unwrap_or(0)
    }

    /// Where the per-key colours the window paints start in `colours`: the keyboards with
    /// groups (`gaoshou_keys`) keep one set a group, and the window paints the one the keyboard
    /// is on (`group`).
    pub fn colour_base(&self, kb: &Kbd) -> usize {
        self.group(kb) * MATRIX
    }

    /// The group the keyboard is on, 0 for one out of range or a keyboard without groups:
    /// [o+2] of the general block less Cfg StartGp (0x20, no package sets it) on KeyboardDrv,
    /// byte 1 of report 10 less one on BYK901 (ColorGroupHw, 1..15 in every package).
    pub fn group(&self, kb: &Kbd) -> usize {
        let g = match kb.byk {
            true => (kb.glen as usize).checked_sub(BYK_LIGHT).and_then(|r| self.general.get(r + 1)).map_or(0, |&b| b.wrapping_sub(1)),
            false => self.p(kb.led_off as usize + 2).wrapping_sub(KD_START_GP),
        } as usize;
        if g < kb.gaoshou_keys.len() { g } else { 0 }
    }

    pub fn set_group(&mut self, kb: &Kbd, g: usize) {
        if g >= kb.gaoshou_keys.len() {
            return;
        }
        if kb.byk {
            if let Some(b) = (kb.glen as usize).checked_sub(BYK_LIGHT).and_then(|r| self.general.get_mut(r + 1)) {
                *b = g as u8 + 1;
            }
        } else {
            self.set_p(kb.led_off as usize + 2, KD_START_GP + g as u8);
        }
    }

    /// Whether the user may paint the group the keyboard is on.
    pub fn paints_group(&self, kb: &Kbd) -> bool {
        kb.paint_groups >> self.group(kb) & 1 != 0
    }

    pub fn set_mode(&mut self, kb: &Kbd, i: usize, custom: Option<usize>) {
        let Some(l) = kb.leds.get(i) else { return };
        self.set_p(kb.led_off as usize + 1, l.hw);
        self.set_p(kb.led_off as usize, (custom == Some(i)) as u8);
        // FUN_00410f70 writes [o+2] = group + StartGp on every Apply, the group starting at Cfg
        // DefGameGpIndex (0 everywhere): a keyboard whose byte is off that range gets group 0
        let g = self.p(kb.led_off as usize + 2).wrapping_sub(KD_START_GP) as usize;
        if !kb.byk && !kb.gaoshou_keys.is_empty() && g >= kb.gaoshou_keys.len() {
            self.set_p(kb.led_off as usize + 2, KD_START_GP);
        }
    }

    /// The side strip's mode (in `JL_SIDE_MODES`) and settings, once set: the last
    /// `JL_SIDE_LEN` bytes of the general block, mode + 1 (0 = never set), colour, brightness and
    /// speed as `Light` has them.
    pub fn jl_side(&self, kb: &Kbd) -> Option<(usize, Light)> {
        let b = self.general.get((kb.glen as usize).checked_sub(JL_SIDE_LEN)?..kb.glen as usize).filter(|_| kb.jl_side())?;
        (b[0] != 0).then(|| (b[0] as usize - 1, Light { color: b[1], bright: b[2], speed: b[3] }))
    }

    pub fn set_jl_side(&mut self, kb: &Kbd, mode: usize, l: Light) {
        let at = kb.glen as usize - JL_SIDE_LEN;
        if kb.jl_side() && self.general.len() == kb.glen as usize {
            self.general[at..].copy_from_slice(&[mode as u8 + 1, l.color, l.bright, l.speed]);
        }
    }

    pub fn light(&self, kb: &Kbd, i: usize) -> Light {
        let (a, b) = (self.p(PAIRS + 2 * i), self.p(PAIRS + 2 * i + 1));
        let color = if a & 0xf == kb.random { COLORS as u8 } else { (a & 0xf).min(COLORS as u8 - 1) };
        // A raw value the product's table does not list has no place in it, and the place it
        // does not have is reported as one past the end rather than as the first. The first is
        // the dimmest step, so calling an unknown brightness 0 was telling the window the
        // keyboard was at its dimmest, and `set_light` then wrote that back as fact. Every
        // caller of these two is a read, a change to one field, and a write back, so a place
        // past the end travels through untouched and reaches the keyboard as it left it.
        let find = |t: &[u8], v: u8| t.iter().position(|&x| x == v).unwrap_or(t.len()) as u8;
        Light { color, speed: find(kb.speed, b >> 4), bright: find(kb.light, b & 0xf) }
    }

    /// Whether this config holds a lighting for mode `i` at all.
    ///
    /// The pair is two bytes, the colour nibble and `speed << 4 | brightness`, and a config
    /// nobody has filled has them both zero. That is indistinguishable from a real setting only
    /// if a product's own tables start at zero, and some do (`Light=0,1,2,3,4`): there, "never
    /// set" and "black, slowest, dark" are the same two bytes, and writing the first as if it
    /// were the second turns the keyboard off.
    ///
    /// No user picks colour 0 at speed 0 and brightness 0 for a mode, so an all-zero pair is
    /// read as absent. `merged` uses this to leave the keyboard's own setting alone for a mode
    /// the window was never told about, which is what stopped applying one colour from
    /// darkening the other nineteen (issue #2).
    pub fn light_known(&self, i: usize) -> bool {
        self.p(PAIRS + 2 * i) != 0 || self.p(PAIRS + 2 * i + 1) != 0
    }

    pub fn set_light(&mut self, kb: &Kbd, i: usize, l: Light) {
        let a = self.p(PAIRS + 2 * i);
        let c = if l.color as usize >= COLORS { kb.random } else { l.color };
        self.set_p(PAIRS + 2 * i, (a & 0xf0) | (c & 0xf));
        // a place the table does not have leaves that field as it is, rather than writing the
        // table's first entry: for brightness the first entry is 0 on these products, which is
        // a dark keyboard, so the old `unwrap_or(0)` turned "no such step" into "off"
        let had = self.p(PAIRS + 2 * i + 1);
        let s = kb.speed.get(l.speed as usize).copied().unwrap_or(had >> 4);
        let b = kb.light.get(l.bright as usize).copied().unwrap_or(had & 0xf);
        self.set_p(PAIRS + 2 * i + 1, s << 4 | (b & 0xf));
    }
}

/// `current` (as read) with the settings the app edits taken from `want`: the key
/// matrix, the lighting mode and each mode's colour / speed / brightness. Every other
/// byte stays as the keyboard has it.
pub fn merged(kb: &Kbd, current: &KbConfig, want: &KbConfig) -> KbConfig {
    let mut new = current.clone();
    for (n, &w) in new.matrix.iter_mut().zip(&want.matrix) {
        if w != u32::MAX || !kb.keeps_unset() {
            *n = w;
        }
    }
    new.colours = want.colours.clone();
    if want.perf.len() == new.perf.len() {
        new.perf = want.perf.clone();
    }
    new.macros = want.macros.clone();
    order_macros(kb, &mut new);
    new.set_mode(kb, want.mode(kb), kb.custom_index());
    if !kb.gaoshou_keys.is_empty() {
        new.set_group(kb, want.group(kb));
    }
    for i in 0..kb.leds.len() {
        // only a mode the window actually holds something for. Taking all of them wrote the
        // window's zeroes over every mode the keyboard had, and for a product whose brightness
        // table starts at 0 those zeroes are darkness (issue #2)
        if want.light_known(i) {
            new.set_light(kb, i, want.light(kb, i));
        }
    }
    new
}

/// Number the macros the way the driver numbers them (FUN_0048c220): in the order their keys
/// come up walking the layout, each once, and drop the ones no key is bound to any more.
pub fn order_macros(kb: &Kbd, c: &mut KbConfig) {
    let mut order: Vec<u8> = Vec::new();
    // a keyboard with several layers in `matrix` (K729RGB-M) numbers them layer after layer
    let layers = c.matrix.len().div_ceil(MATRIX).max(1);
    let slots = || (0..layers).flat_map(|l| kb.keys.iter().map(move |k| l * MATRIX + k.matrix as usize));
    for s in slots() {
        if let Some(i) = c.matrix.get(s).and_then(|&v| macro_index(v)) {
            if !order.contains(&i) && (i as usize) < c.macros.len() {
                order.push(i);
            }
        }
    }
    let macros = order.iter().map(|&i| c.macros[i as usize].clone()).collect();
    for s in slots() {
        if let Some(v) = c.matrix.get_mut(s) {
            if let Some(i) = macro_index(*v) {
                *v = order.iter().position(|&o| o == i).map_or(u32::MAX, |n| macro_code(n as u8));
            }
        }
    }
    c.macros = macros;
}

/// True when `a` and `b` agree on everything `merged` sets.
/// (VIA / HidServ: only the active mode's speed and brightness, which is all the keyboard
/// reports besides the keymap; VIA's colour comes back as hue / saturation, HidServ's as RGB,
/// of which only "colourful" is compared)
pub fn same_settings(kb: &Kbd, a: &KbConfig, b: &KbConfig) -> bool {
    if kb.keeps_unset() {
        let (la, lb) = (a.light(kb, a.mode(kb)), b.light(kb, b.mode(kb)));
        let colourful = |l: Light| (kb.hs.is_some() || kb.du) && l.color as usize >= COLORS;
        return a.matrix == b.matrix
            && a.colours == b.colours
            && a.mode(kb) == b.mode(kb)
            && (la.speed, la.bright, colourful(la)) == (lb.speed, lb.bright, colourful(lb));
    }
    a.matrix == b.matrix
        && a.mode(kb) == b.mode(kb)
        && (0..kb.leds.len()).all(|i| a.light(kb, i) == b.light(kb, i))
        && a.jl_side(kb) == b.jl_side(kb)
}

/// Where a HidServ layout's key sits in the table the keyboard answers with.
///
/// The two are not the same index. The default key table in each product's Windows package is
/// in columns of **eight**, of which the last two are all but empty, and `gen_hidserv.py`
/// numbered the keys by their place in it, eight entries in (so Esc is 8, F1 16). The keyboard
/// answers the same table in columns of **six**, the empty rows dropped (Esc 0, F1 6): read off
/// the K552RGB-1 package against the keyboard itself, 2026-12-03, where the only entries that
/// then disagree are the ones an ISO keyboard shifts by its extra key.
///
/// Reading one as the other marked every key as changed and would have written a remapped key
/// into another key's entry. Rows 6 and 7 have no place in the packed table and are answered
/// elsewhere, so they have no slot here; `hs_slots` finds those by what they hold.
/// The per-key colours, read and written as the lighting is (05 / 06), hold one RGB triple per
/// key of the matrix at `HS_KEYCOLOR + profile * HS_KC_STRIDE`. 0x17a of the 0x200 are used.
pub const HS_KEYCOLOR: u16 = 0x580;
pub const HS_KC_STRIDE: u16 = 0x200;

/// Where a key's colour sits in that table, given its slot in the key table (`hs_slot`).
///
/// The two tables hold the same matrix the other way round: the key table goes down its columns
/// (slot = column * 6 + row), the colour table across its rows. Read off a K552 on 2026-12-03
/// by lighting single entries and reading the keyboard: entries 21 to 27 are the "'", 1, 2, 3,
/// 4, 5, 6 of one row, whose key table slots are 1, 7, 13, 19, 25, 31, 37.
pub fn hs_colour(slot: usize) -> usize {
    slot % 6 * (HS_ENTRIES / 6) + slot / 6
}

pub fn hs_slot(matrix: u8) -> Option<usize> {
    let k = (matrix as usize).checked_sub(8)?;
    (k % 8 < 6).then(|| k / 8 * 6 + k % 8).filter(|&i| i < HS_ENTRIES)
}

/// How many of the key table entries the keyboard reports are the ones this layout has at
/// factory defaults, out of the entries the layout can be compared on.
///
/// The HidServ keyboards answer nothing that names them (`device_id`), and two dozen products
/// share 0c45:5004, so the keyboard came up as whichever entry the registry lists first. But
/// each layout has its own default key table, and the keyboard reports the table it is holding
/// (`hs_read`), so the layouts can be scored against it: the one it matches is the keyboard, as
/// long as its keys have not been remapped. A key the registry cannot express (`u32::MAX`) and
/// an entry the keyboard leaves empty are not counted.
pub fn layout_score(kb: &Kbd, matrix: &[u32]) -> (usize, usize) {
    let (mut hit, mut of) = (0usize, 0usize);
    for k in kb.keys {
        let Some(&v) = matrix.get(k.matrix as usize) else { continue };
        if k.default == u32::MAX {
            continue;
        }
        of += 1;
        hit += (v == k.default) as usize;
    }
    (hit, of)
}

/// The colour the keyboard reports for the mode it is in, when its protocol answers one.
/// HidServ and duilib keyboards give back the mode's RGB (`hs_read` / `du_read` keep it in
/// `general[1..4]`, the "colourful" flag in `general[4]`); the others answer an index, a hue,
/// or nothing at all.
pub fn reported_rgb(kb: &Kbd, c: &KbConfig) -> Option<u32> {
    if kb.hs.is_none() && !kb.du {
        return None;
    }
    // a mode cycling through the spectrum has no one colour to show
    if c.general.get(4).copied().unwrap_or(0) != 0 {
        return None;
    }
    let g = c.general.get(1..4)?;
    Some((g[0] as u32) << 16 | (g[1] as u32) << 8 | g[2] as u32)
}

/// What the app keeps per keyboard (models/<key>/Keyboard.ini): the blocks, plus the
/// colour palettes, which most firmwares never give back.
#[derive(Clone, Debug, PartialEq)]
pub struct KbProfile {
    pub cfg: KbConfig,
    pub palettes: Vec<[u32; COLORS]>,
}

impl KbProfile {
    pub fn blank(kb: &Kbd) -> KbProfile {
        KbProfile { cfg: KbConfig::blank(kb), palettes: vec![kb.default_palette(); kb.leds.len()] }
    }

    /// Takes the keyboard's own reading of its lighting. The protocols that answer a colour
    /// answer an RGB, not one of the seven slots the window offers, so the slot has to be
    /// recovered: the one already in use when it holds that colour, else any slot that does,
    /// else the one in use, which takes it. Without this every read put the window back on
    /// slot 0 and it showed red whatever colour the keyboard was lit in.
    pub fn adopt(&mut self, kb: &Kbd, mut c: KbConfig) -> KbConfig {
        let Some(rgb) = reported_rgb(kb, &c) else { return c };
        let i = c.mode(kb);
        let was = self.cfg.light(kb, i).color as usize;
        let Some(pal) = self.palettes.get_mut(i) else { return c };
        let slot = if pal.get(was) == Some(&rgb) {
            was
        } else if let Some(j) = pal.iter().position(|&x| x == rgb) {
            j
        } else {
            // the keyboard is in a colour this palette does not hold: the slot in use takes it
            // (slot 0 when the mode was on "colourful", which is not a slot)
            let j = if was < COLORS { was } else { 0 };
            pal[j] = rgb;
            j
        };
        let l = c.light(kb, i);
        c.set_light(kb, i, Light { color: slot as u8, ..l });
        c
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        use std::fmt::Write;
        let mut o = String::from("[Keyboard]\n");
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let _ = writeln!(o, "General={}", hex(&self.cfg.general));
        let m: Vec<u8> = self.cfg.matrix.iter().flat_map(|c| c.to_le_bytes()).collect();
        let _ = writeln!(o, "Matrix={}", hex(&m));
        if self.cfg.colours.iter().any(|&c| c != u32::MAX) {
            let c: Vec<u8> = self.cfg.colours.iter().flat_map(|c| c.to_le_bytes()).collect();
            let _ = writeln!(o, "Colours={}", hex(&c));
        }
        if !self.cfg.perf.is_empty() {
            let _ = writeln!(o, "Perf={}", hex(&self.cfg.perf));
        }
        for (i, m) in self.cfg.macros.iter().enumerate() {
            let _ = writeln!(o, "Macro{i}={}", m.name);
        }
        for (i, p) in self.palettes.iter().enumerate() {
            let _ = writeln!(o, "Palette{i}={}", p.iter().map(|c| format!("{c:06x}")).collect::<Vec<_>>().join(","));
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, o)
    }

    /// `None` when the file is missing or was saved for another block size.
    pub fn load(path: &std::path::Path, kb: &Kbd) -> Option<KbProfile> {
        let ini = crate::model::parse_ini(&std::fs::read_to_string(path).ok()?);
        let sec = ini.get("Keyboard")?;
        let unhex = |s: &str| -> Option<Vec<u8>> {
            (0..s.len() / 2).map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect()
        };
        let mut general = unhex(sec.get("General")?)?;
        // the Jieli block grew with the Custom mode and the side strip: an older one is the
        // same bytes with the new ones never set
        if kb.jl.is_some() && general.len() < kb.glen as usize {
            general.resize(kb.glen as usize, 0);
        }
        let m = unhex(sec.get("Matrix")?)?;
        if general.len() != kb.glen as usize || m.is_empty() || m.len() % (MATRIX * 4) != 0 {
            return None;
        }
        let matrix = m.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let colours = sec.get("Colours").and_then(|v| unhex(v)).filter(|c| !c.is_empty() && c.len() % (MATRIX * 4) == 0).map_or_else(
            Vec::new, |c| c.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect());
        let palettes = (0..kb.leds.len())
            .map(|i| {
                let mut p = kb.default_palette();
                if let Some(v) = sec.get(&format!("Palette{i}")) {
                    for (j, c) in v.split(',').take(COLORS).enumerate() {
                        p[j] = u32::from_str_radix(c.trim(), 16).unwrap_or(p[j]) & 0xffffff;
                    }
                }
                p
            })
            .collect();
        // a profile read from a file: its lighting did not come off a keyboard. `merged` starts
        // from what the keyboard answered, so the flag it is written with comes from there
        // the macros by name: what they do is the macro library's, filled in when they are written
        let macros = (0..)
            .map_while(|i| sec.get(&format!("Macro{i}")))
            .map(|n| crate::model::Macro::new(n))
            .collect();
        let perf = sec.get("Perf").and_then(|v| unhex(v)).filter(|p| p.len() == MG_PERF || p.len() == JL_PERF).unwrap_or_default();
        Some(KbProfile { cfg: KbConfig { general, matrix, colours, light_read: false, game: false, macros, perf }, palettes })
    }
}

/// The colour table as the drivers send it (FUN_00445c20 / FUN_00489600).
pub fn rgb_table(kb: &Kbd, palettes: &[[u32; COLORS]]) -> Vec<u8> {
    let mut t = vec![0u8; 21 * (kb.leds.len() + 1)];
    for (m, pal) in palettes.iter().enumerate().take(kb.leds.len()) {
        for (j, c) in pal.iter().enumerate() {
            let rgb = [(c >> 16) as u8, (c >> 8) as u8, *c as u8];
            for k in 0..3 {
                t[21 * (m + 1) + 3 * j + kb.rgbi[k] as usize % 3] = rgb[k];
            }
        }
    }
    t.truncate(0x3ec);
    t
}

/// Size in bytes (with the id) of feature report `id`, from the report descriptor.
pub fn feature_size(found: &Found, id: u8) -> Option<usize> {
    let rd = std::fs::read(found.hidraw_sys().join("device/report_descriptor")).ok()?;
    crate::hid::Desc::of(&rd).len_of(id, crate::hid::Kind::Feat)
}

fn cmd(d: &Device, c: u8, addr: u8) -> std::io::Result<()> {
    let n = feature_size(&d.found, 5).unwrap_or(7).max(3);
    d.set_feature(&[5, c, addr], n)?;
    std::thread::sleep(std::time::Duration::from_millis(30));
    Ok(())
}

fn read(d: &Device, c: u8, addr: u8, n: usize) -> std::io::Result<Vec<u8>> {
    cmd(d, c, addr)?;
    let r = d.get_feature(6, DATA_LEN)?;
    if r[1] != c && r[1] != 0 {
        return Err(std::io::Error::other(format!("keyboard answered {:02x} to {c:02x}", r[1])));
    }
    Ok(r[8..8 + n].to_vec())
}

fn write(d: &Device, c: u8, addr: u8, len: u8, data: &[u8]) -> std::io::Result<()> {
    let mut pkt = vec![6, c, addr, 0, len, 0, 0, 0];
    pkt.extend_from_slice(data);
    d.set_feature(&pkt, DATA_LEN)?;
    std::thread::sleep(std::time::Duration::from_millis(50));
    Ok(())
}

/// The 6-byte password the keyboard answers to 05 81.
pub fn psd(d: &Device) -> Option<[u8; 6]> {
    // the CDevG5KB keyboards carry the same password behind another transport (issue #2)
    if d.found.g5().is_some() {
        return crate::g5::psd(d);
    }
    let n = feature_size(&d.found, 5).unwrap_or(0);
    // the driver sends nine bytes (`05 81` and seven zeros) and reads eight back whatever the
    // descriptor declares (GetPassword 0x486a90), so try that framing too and not only the
    // declared one: both reach the same firmware and either may be the one it answers
    let mut tried: Vec<usize> = Vec::new();
    for len in [n, 9, 7] {
        if len < 3 || tried.contains(&len) {
            continue;
        }
        tried.push(len);
        if d.set_feature(&[5, 0x81, 0], len).is_err() {
            continue;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
        let Ok(r) = d.get_feature(5, n.max(8)) else { continue };
        if r[1] == 1 {
            return Some([r[2], r[3], r[4], r[5], r[6], r[7]]);
        }
    }
    None
}

/// One VIA command and its answer (the keyboard echoes the command byte).
fn via_cmd(d: &Device, cmd: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut pkt = vec![0u8; 33];
    pkt[1..1 + cmd.len()].copy_from_slice(cmd);
    while d.read_report(0)?.is_some() {}
    d.write_report(&pkt)?;
    for _ in 0..10 {
        match d.read_report(200)? {
            Some(r) if r.first() == Some(&cmd[0]) => return Ok(r),
            Some(_) => continue,
            None => break,
        }
    }
    Err(std::io::Error::other(format!("no answer to VIA command {:02x}", cmd[0])))
}

/// VIA level (0-255) <-> app level index 0-4.
fn via_level(i: u8) -> u8 {
    (i.min(4) as u16 * 255 / 4) as u8
}

fn via_index(v: u8) -> u8 {
    ((v as u16 * 4 + 127) / 255) as u8
}

// ------------------------------------------------------------------ VIA macros
//
// QMK's dynamic keymap macros (quantum/via.c, dynamic_keymap.c): 0c -> count, 0d -> buffer size
// (big-endian), 0e OFF_hi OFF_lo N -> N (<= 28) bytes of the buffer, 0f OFF_hi OFF_lo N data
// writes them. The buffer holds the macros one after another, each ended by a 0, in the
// send_string form the VIA app writes: 01 02 kc / 01 03 kc a basic keycode down / up, 01 04
// "ms" '|' a delay. A key plays macro n with QK_MACRO + n: 0x7700 from protocol version 12
// (QMK's keycodes v2), 0x5f12 before.

const VIA_CHUNK: usize = 28;

/// The keycode of macro 0 for protocol `version` (01 -> version, big-endian).
fn via_macro_base(version: u16) -> u32 {
    if version >= 12 { 0x7700 } else { 0x5f12 }
}

/// QMK's mouse button keycodes in the keymap of `version`.
fn via_mouse(version: u16, bit: u8) -> u8 {
    if version >= 12 { 0xd1 + bit } else { 0xf4 + bit }
}

const VIA_BUTTONS: [&str; 5] = ["Mouse Left", "Mouse Right", "Mouse Middle", "Mouse Back", "Mouse Forward"];

/// The window's macro as the VIA app writes it into the buffer (its 0 included), or nothing
/// when it holds a key with no basic keycode or a play mode other than N times (played as
/// many times over).
pub fn via_macro(version: u16, m: &crate::model::Macro) -> Option<Vec<u8>> {
    use crate::model::{Action, PlayMode};
    if m.mode != PlayMode::Loop {
        return None;
    }
    let mut once = Vec::new();
    for s in &m.steps {
        let op = match s.action {
            Action::Delay => {
                if s.ms > 0 {
                    once.extend_from_slice(&[1, 4]);
                    once.extend_from_slice(s.ms.to_string().as_bytes());
                    once.push(b'|');
                }
                continue;
            }
            Action::Down => 2,
            Action::Up => 3,
        };
        let kc = match VIA_BUTTONS.iter().position(|b| *b == s.key) {
            Some(bit) => via_mouse(version, bit as u8),
            None => crate::device::key_usage(&s.key).filter(|&u| (4..=0xe7).contains(&u))?,
        };
        once.extend_from_slice(&[1, op, kc]);
    }
    let mut v: Vec<u8> = (0..m.loops.max(1)).flat_map(|_| once.iter().copied()).collect();
    v.push(0);
    Some(v)
}

/// The macros of a VIA buffer back as the window's steps (named by number).
pub fn via_unmacro(version: u16, buf: &[u8], count: usize) -> Vec<crate::model::Macro> {
    use crate::model::{Action, MacroStep};
    let mut out = Vec::new();
    for (n, m) in buf.split(|&b| b == 0).take(count).enumerate() {
        let mut mac = crate::model::Macro::new(&format!("VIA {}", n + 1));
        let mut i = 0;
        while i < m.len() {
            if m[i] == 1 && matches!(m.get(i + 1), Some(2 | 3)) && i + 2 < m.len() {
                let kc = m[i + 2];
                let key = (0..5u8).find(|&b| via_mouse(version, b) == kc).map_or_else(|| crate::device::usage_key(kc), |b| VIA_BUTTONS[b as usize].to_string());
                let action = if m[i + 1] == 2 { Action::Down } else { Action::Up };
                mac.steps.push(MacroStep { action, key, ms: 0 });
                i += 3;
            } else if m[i] == 1 && m.get(i + 1) == Some(&4) {
                let end = m[i + 2..].iter().position(|&b| b == b'|').map_or(m.len(), |p| i + 2 + p);
                let ms = std::str::from_utf8(&m[i + 2..end]).ok().and_then(|s| s.parse().ok()).unwrap_or(0);
                mac.steps.push(MacroStep { action: Action::Delay, key: String::new(), ms });
                i = end + 1;
            } else {
                // a character the VIA app typed as text: kept as nothing the window can show
                i += 1;
            }
        }
        out.push(mac);
    }
    out
}

fn via_read(d: &Device, kb: &Kbd, v: &Via) -> std::io::Result<KbConfig> {
    let version = via_cmd(d, &[0x01]).map(|a| u16::from_be_bytes([a[1], a[2]])).unwrap_or(0);
    let count = via_cmd(d, &[0x0c]).map(|a| a[1] as u32).unwrap_or(0);
    let base = via_macro_base(version);
    let mut matrix = vec![u32::MAX; MATRIX];
    let mut bound = false;
    for k in kb.keys {
        let (r, c) = (k.matrix / v.cols, k.matrix % v.cols);
        let a = via_cmd(d, &[0x04, 0, r, c])?;
        let kc = (a[4] as u32) << 8 | a[5] as u32;
        matrix[k.matrix as usize] = if (base..base + count).contains(&kc) {
            bound = true;
            macro_code((kc - base) as u8)
        } else {
            kc
        };
    }
    let mut cfg = KbConfig::new(vec![0; kb.glen as usize], matrix);
    if bound {
        let buf = via_buffer(d)?;
        cfg.macros = via_unmacro(version, &buf, count as usize);
    }
    let get = |id: u8| -> std::io::Result<Vec<u8>> { if id == 0 { Ok(vec![0; 8]) } else { via_cmd(d, &[0x08, v.ch, id]) } };
    let (b, e, s) = (get(v.bright)?[3], get(v.effect)?[3], get(v.speed)?[3]);
    if let Some(i) = kb.leds.iter().position(|l| l.hw == e) {
        cfg.set_mode(kb, i, None);
        for j in 0..kb.leds.len() {
            cfg.set_light(kb, j, Light { color: 0, speed: via_index(s), bright: via_index(b) });
        }
    }
    Ok(cfg)
}

/// The whole macro buffer.
fn via_buffer(d: &Device) -> std::io::Result<Vec<u8>> {
    let a = via_cmd(d, &[0x0d])?;
    let size = u16::from_be_bytes([a[1], a[2]]) as usize;
    let mut buf = Vec::with_capacity(size);
    while buf.len() < size {
        let n = (size - buf.len()).min(VIA_CHUNK);
        let a = via_cmd(d, &[0x0e, (buf.len() >> 8) as u8, buf.len() as u8, n as u8])?;
        buf.extend_from_slice(&a[4..4 + n]);
    }
    Ok(buf)
}

/// The buffer of `macros` and the reports that write it.
pub fn via_macro_packets(version: u16, macros: &[crate::model::Macro], count: usize, size: usize) -> std::io::Result<Vec<Vec<u8>>> {
    if macros.len() > count {
        return Err(std::io::Error::other(format!("{} macros bound, the keyboard holds {count}", macros.len())));
    }
    let mut buf = Vec::new();
    for m in macros {
        buf.extend(via_macro(version, m).ok_or_else(|| std::io::Error::other(format!("macro \"{}\" plays only N times here, with keys and mouse buttons", m.name)))?);
    }
    if buf.len() > size {
        return Err(std::io::Error::other(format!("the macros take {} bytes, the keyboard holds {size}", buf.len())));
    }
    Ok(buf.chunks(VIA_CHUNK).enumerate().map(|(i, c)| {
        let off = i * VIA_CHUNK;
        let mut p = vec![0x0f, (off >> 8) as u8, off as u8, c.len() as u8];
        p.extend_from_slice(c);
        p
    }).collect())
}

fn via_write(d: &Device, kb: &Kbd, v: &Via, new: &KbConfig, current: &KbConfig, palettes: &[[u32; COLORS]]) -> std::io::Result<()> {
    let bound = new.matrix.iter().any(|&c| macro_index(c).is_some());
    let mut base = 0;
    if bound {
        let version = via_cmd(d, &[0x01]).map(|a| u16::from_be_bytes([a[1], a[2]]))?;
        let count = via_cmd(d, &[0x0c])?[1] as usize;
        let a = via_cmd(d, &[0x0d])?;
        let size = u16::from_be_bytes([a[1], a[2]]) as usize;
        base = via_macro_base(version);
        let packets = via_macro_packets(version, &new.macros, count, size)?;
        let same = new.macros.len() == current.macros.len() && new.macros.iter().zip(&current.macros).all(|(a, b)| via_macro(version, a) == via_macro(version, b));
        if !same {
            for p in packets {
                via_cmd(d, &p)?;
            }
        }
    }
    for k in kb.keys {
        let i = k.matrix as usize;
        let c = new.matrix[i];
        let c = macro_index(c).map_or(c, |n| base + n as u32);
        if new.matrix[i] != current.matrix[i] && c <= 0xffff {
            via_cmd(d, &[0x05, 0, k.matrix / v.cols, k.matrix % v.cols, (c >> 8) as u8, c as u8])?;
        }
    }
    let i = new.mode(kb);
    let Some(m) = kb.leds.get(i) else { return Ok(()) };
    let l = new.light(kb, i);
    let set = |id: u8, val: &[u8]| -> std::io::Result<()> {
        if id != 0 {
            let mut c = vec![0x07, v.ch, id];
            c.extend_from_slice(val);
            via_cmd(d, &c)?;
        }
        Ok(())
    };
    set(v.effect, &[m.hw])?;
    set(v.bright, &[via_level(l.bright)])?;
    set(v.speed, &[via_level(l.speed)])?;
    if m.color && (l.color as usize) < COLORS {
        let rgb = palettes.get(i).map_or(DEFAULT_PALETTE, |p| *p)[l.color as usize];
        set(v.color, &hue_sat(rgb))?;
    }
    if v.ch != 0 {
        via_cmd(d, &[0x09, v.ch])?;
    }
    Ok(())
}

/// RGB -> QMK hue, saturation (0-255).
fn hue_sat(rgb: u32) -> [u8; 2] {
    let (r, g, b) = (((rgb >> 16) & 255) as f32, ((rgb >> 8) & 255) as f32, (rgb & 255) as f32);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let c = mx - mn;
    let h = if c == 0.0 {
        0.0
    } else if mx == r {
        ((g - b) / c).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / c + 2.0
    } else {
        (r - g) / c + 4.0
    };
    let s = if mx == 0.0 { 0.0 } else { c / mx };
    [(h / 6.0 * 255.0).round() as u8, (s * 255.0).round() as u8]
}

/// One HidServ command and its answer (FUN_00440b60: up to 4 tries).
fn hs_cmd(d: &Device, cmd: u8, off: u16, len: u8, data: &[u8]) -> std::io::Result<Vec<u8>> {
    let pkt = hs_packet(cmd, off, len, data);
    for _ in 0..4 {
        while d.read_report(0)?.is_some() {}
        d.write_report(&pkt)?;
        for _ in 0..4 {
            match d.read_report(300)? {
                Some(r) if r.len() >= 8 && r[0] == 4 && r[3] == cmd => {
                    if r[7] == 0xff || r[7] == 0xfe {
                        return Err(std::io::Error::other(format!("keyboard refused command {cmd:02x} ({:02x})", r[7])));
                    }
                    return Ok(r);
                }
                Some(_) => continue,
                None => break,
            }
        }
    }
    Err(std::io::Error::other(format!("no answer to command {cmd:02x}")))
}

pub fn hs_packet(cmd: u8, off: u16, len: u8, data: &[u8]) -> [u8; 64] {
    let mut p = [0u8; 64];
    p[0] = 4;
    p[3] = cmd;
    p[4] = len;
    p[5..7].copy_from_slice(&off.to_le_bytes());
    let n = data.len().min(56);
    p[8..8 + n].copy_from_slice(&data[..n]);
    let sum: u32 = p[3..].iter().map(|&b| b as u32).sum();
    p[1..3].copy_from_slice(&(sum as u16).to_le_bytes());
    p
}

// ------------------------------------------------------------------ HidServ macros
//
// One library for the three profiles (K552RGB-1 build, FUN_004376f0 on Apply): the area command
// 0a writes from offset 0 (09 reads it), laid out by FUN_004398b0: `aa 55`, its size, the count,
// 1 when the names are kept, eight bytes not written (zero here), then an offset per macro. A
// macro is its event count (u16), cycles, its name's length in UTF-16 units (0 with no names),
// four bytes an event and the name. An event: u16 delay / 10 (12 bits, the wait before it, as
// the recorder takes it) | kind << 12 | 0x8000 pressed, then [02 usage] a key, [01 mask] a
// modifier (kind 2), [01 1/2/4] a mouse button, [05 01/ff] the wheel (kind 1), [usage 00] a
// system key (kind 4). The names go when the area would not fit the keyboard's size (config byte
// 3 * 128) with them, the area not at all when it would not fit without. A key plays macro n of
// the library with [05 01 n].

const HS_MACRO: u32 = 0x0105;

/// A macro of the area: name, cycles, its events as the area holds them.
#[derive(Clone, Debug, PartialEq)]
pub struct HsMacro {
    pub name: String,
    pub cycles: u8,
    pub events: Vec<[u8; 4]>,
}

/// An event from (delay ms, usage page, usage, released) as FUN_00402450 gives the recorder's
/// key code, FUN_004398b0's way.
pub fn hs_event(delay: u32, page: u8, usage: u8, released: bool) -> [u8; 4] {
    let (kind, data): (u16, [u8; 2]) = match (page, usage) {
        (7, 0xe0..=0xe7) => (2, [1, 1 << (usage - 0xe0)]),
        (7, _) => (2, [2, usage]),
        (1, _) => (4, [usage, 0]),
        (2, 0xf1) => (1, [1, 1]),
        (2, 0xf2) => (1, [1, 2]),
        (2, 0xf3) => (1, [1, 4]),
        (2, 0xf4) => (1, [5, 1]),
        (2, 0xf5) => (1, [5, 0xff]),
        _ => (0, [0, 0]),
    };
    let w = (delay / 10) as u16 & 0xfff | kind << 12 | if released { 0 } else { 0x8000 };
    let [a, b] = w.to_le_bytes();
    [a, b, data[0], data[1]]
}

/// The area's size with the names and without (FUN_00439c50).
pub fn hs_area_sizes(lib: &[HsMacro]) -> (usize, usize) {
    let bare = 0x10 + 2 * lib.len() + lib.iter().map(|m| 4 + 4 * m.events.len()).sum::<usize>();
    (bare + lib.iter().map(|m| 2 * m.name.encode_utf16().count()).sum::<usize>(), bare)
}

/// The area of `lib` (FUN_004398b0).
pub fn hs_area(lib: &[HsMacro], names: bool) -> Vec<u8> {
    let (full, bare) = hs_area_sizes(lib);
    let size = if names { full } else { bare };
    let mut a = vec![0u8; size];
    for (i, v) in [0x55aa, size as u16, lib.len() as u16, names as u16].iter().enumerate() {
        a[2 * i..2 * i + 2].copy_from_slice(&v.to_le_bytes());
    }
    let mut at = 0x10 + 2 * lib.len();
    for (i, m) in lib.iter().enumerate() {
        a[0x10 + 2 * i..0x12 + 2 * i].copy_from_slice(&(at as u16).to_le_bytes());
        let name: Vec<u16> = m.name.encode_utf16().collect();
        let len = if names { name.len() as u8 } else { 0 };
        a[at..at + 4].copy_from_slice(&[m.events.len() as u8, (m.events.len() >> 8) as u8, m.cycles, len]);
        at += 4;
        for e in &m.events {
            a[at..at + 4].copy_from_slice(e);
            at += 4;
        }
        for u in &name[..len as usize] {
            a[at..at + 2].copy_from_slice(&u.to_le_bytes());
            at += 2;
        }
    }
    a
}

/// The macros of an area (FUN_004396c0); nothing when it is not one.
pub fn hs_parse_area(a: &[u8]) -> Option<Vec<HsMacro>> {
    let u16_at = |i: usize| a.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    if u16_at(0)? != 0x55aa {
        return None;
    }
    let names = u16_at(6)? != 0;
    (0..u16_at(4)?)
        .map(|i| {
            let at = u16_at(0x10 + 2 * i)?;
            let n = u16_at(at)?;
            let (cycles, len) = (*a.get(at + 2)?, *a.get(at + 3)? as usize);
            let events = a.get(at + 4..at + 4 + 4 * n)?.chunks(4).map(|e| [e[0], e[1], e[2], e[3]]).collect();
            let name = if names {
                let w: Vec<u16> = a.get(at + 4 + 4 * n..at + 4 + 4 * n + 2 * len)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                String::from_utf16_lossy(&w)
            } else {
                String::new()
            };
            Some(HsMacro { name, cycles, events })
        })
        .collect()
}

const HS_BUTTONS: [(&str, u8); 3] = [("Mouse Left", 0xf1), ("Mouse Right", 0xf2), ("Mouse Middle", 0xf3)];

/// The keys the recorder can give (FUN_00402450 over its key codes, page 7).
fn hs_recordable(u: u8) -> bool {
    matches!(u, 0x04..=0x65 | 0x73 | 0x85 | 0x87..=0x8b | 0x90 | 0x91 | 0xe0..=0xe7)
}

/// The window's macro as the area holds it, or nothing when a step has no event there or it
/// plays other than N times (the cycles are all the area keeps).
pub fn hs_macro(m: &crate::model::Macro) -> Option<HsMacro> {
    use crate::model::{Action, PlayMode};
    if m.mode != PlayMode::Loop {
        return None;
    }
    let (mut events, mut wait) = (Vec::new(), 0u32);
    for s in &m.steps {
        let released = match s.action {
            Action::Delay => {
                wait = wait.saturating_add(s.ms);
                continue;
            }
            Action::Down => false,
            Action::Up => true,
        };
        let (page, usage) = match HS_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, u)) => (2, u),
            None => (7, crate::device::key_usage(&s.key).filter(|&u| hs_recordable(u))?),
        };
        events.push(hs_event(wait.min(40950), page, usage, released));
        wait = 0;
    }
    (events.len() <= 0xffff).then(|| HsMacro { name: m.name.clone(), cycles: m.loops.clamp(1, 255) as u8, events })
}

/// A macro of the area as the window's steps (keys, modifiers and mouse buttons; the wheel and
/// system keys have no step). Named as the driver names one with none.
pub fn hs_unmacro(n: usize, h: &HsMacro) -> crate::model::Macro {
    use crate::model::{Action, MacroStep};
    let name = if h.name.is_empty() { format!("Macro{}", n + 1) } else { h.name.clone() };
    let mut m = crate::model::Macro::new(&name);
    m.loops = h.cycles.max(1) as u32;
    for e in &h.events {
        let w = u16::from_le_bytes([e[0], e[1]]);
        let key = match ((w >> 12) & 7, e[2], e[3]) {
            (2, 2, u) => crate::device::usage_key(u),
            (2, 1, mask) if mask.count_ones() == 1 => crate::device::usage_key(0xe0 + mask.trailing_zeros() as u8),
            (1, 1, b @ (1 | 2 | 4)) => HS_BUTTONS[b.trailing_zeros() as usize].0.to_string(),
            _ => continue,
        };
        let ms = (w & 0xfff) as u32 * 10;
        if ms > 0 {
            m.steps.push(MacroStep { action: Action::Delay, key: String::new(), ms });
        }
        m.steps.push(MacroStep { action: if w & 0x8000 != 0 { Action::Down } else { Action::Up }, key, ms: 0 });
    }
    m
}

/// The library with the window's macros in it: one by the name of a macro already there takes
/// its place (left as it is when the window holds it unchanged), any other goes at the end. The
/// rest stay where they are, for the keys of the other profiles. Also the place of each.
pub fn hs_library(lib: &[HsMacro], macros: &[crate::model::Macro]) -> std::io::Result<(Vec<HsMacro>, Vec<u8>)> {
    let mut out = lib.to_vec();
    let mut ids = Vec::new();
    for m in macros {
        let h = hs_macro(m).ok_or_else(|| {
            std::io::Error::other(format!("macro \"{}\" plays only N times here, with keys and the left, right and middle buttons", m.name))
        })?;
        let at = match out.iter().enumerate().position(|(n, x)| hs_unmacro(n, x).name == m.name) {
            Some(i) => {
                if hs_macro(&hs_unmacro(i, &out[i])).map(|x| (x.events, x.cycles)) != Some((h.events.clone(), h.cycles)) {
                    out[i] = HsMacro { name: out[i].name.clone(), ..h };
                }
                i
            }
            None => {
                out.push(h);
                out.len() - 1
            }
        };
        ids.push(u8::try_from(at).map_err(|_| std::io::Error::other("more than 256 macros in the keyboard's library"))?);
    }
    Ok((out, ids))
}

/// The area as the keyboard holds it (09), when it holds one.
fn hs_area_read(d: &Device) -> std::io::Result<Option<Vec<u8>>> {
    let head = hs_cmds(d, 0x09, 0, 0x10)?;
    if head[..2] != [0xaa, 0x55] {
        return Ok(None);
    }
    hs_cmds(d, 0x09, 0, u16::from_le_bytes([head[2], head[3]]) as usize).map(Some)
}

/// The place of each of the window's macros in the library, and the area to write, when it
/// changed. Nothing to do when no key plays a macro.
fn hs_macros(d: &Device, new: &KbConfig) -> std::io::Result<(Vec<u8>, Option<Vec<u8>>)> {
    if !new.matrix.iter().any(|&c| macro_index(c).is_some()) {
        return Ok((Vec::new(), None));
    }
    let old = hs_area_read(d)?;
    let lib = old.as_deref().and_then(hs_parse_area).unwrap_or_default();
    let (lib, ids) = hs_library(&lib, &new.macros)?;
    let max = hs_cmd(d, 0x03, 0, 0x2c, &[])?.get(8 + 3).copied().unwrap_or(0) as usize * 128;
    let area = hs_fit(&lib, max)?;
    Ok((ids, (old.as_ref() != Some(&area)).then_some(area)))
}

/// The area that fits `max` bytes: with the names, else without, else none (FUN_004376f0).
pub fn hs_fit(lib: &[HsMacro], max: usize) -> std::io::Result<Vec<u8>> {
    let (full, bare) = hs_area_sizes(lib);
    if bare > max {
        return Err(std::io::Error::other(format!("the macros take {bare} bytes, the keyboard holds {max}")));
    }
    Ok(hs_area(lib, full <= max))
}

/// Light block offsets (FUN_004190b0, FUN_0041e010, FUN_00420290).
const HS_LIGHT: u16 = 0x2a;

fn hs_read(d: &Device, kb: &Kbd, h: &Hs) -> std::io::Result<KbConfig> {
    let cfg = hs_cmd(d, 0x03, 0, 0x2c, &[])?;
    let profile = cfg.get(8 + 0x0a).copied().unwrap_or(0).min(2);
    let l = hs_cmd(d, 0x05, profile as u16 * HS_LIGHT, HS_LIGHT as u8, &[])?;
    // the keyboard orders its table its own way (`hs_slot`): a key with no slot of its own is
    // left unset, which is "as the keyboard has it"
    let table = hs_table(d, h, profile)?;
    let mut matrix = vec![u32::MAX; MATRIX];
    let mut colours = Vec::new();
    if kb.custom_hw().is_some() {
        let c = hs_cmds(d, 0x05, HS_KEYCOLOR + profile as u16 * HS_KC_STRIDE, 3 * HS_ENTRIES)?;
        colours = vec![u32::MAX; MATRIX];
        for k in kb.keys {
            let Some(i) = hs_slot(k.matrix).map(hs_colour) else { continue };
            if let Some(b) = c.get(3 * i..3 * i + 3) {
                colours[k.matrix as usize] = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
            }
        }
    }
    for k in kb.keys {
        if let Some(v) = hs_slot(k.matrix).and_then(|i| table.get(i)) {
            matrix[k.matrix as usize] = *v;
        }
    }
    // keys playing a macro of the library: its steps, the key as `macro_code`
    let mut macros = Vec::new();
    if matrix.iter().any(|&v| v != u32::MAX && v & 0xffff == HS_MACRO) {
        if let Some(lib) = hs_area_read(d).ok().flatten().as_deref().and_then(hs_parse_area) {
            macros = lib.iter().enumerate().map(|(n, m)| hs_unmacro(n, m)).collect();
            for v in matrix.iter_mut().filter(|v| **v != u32::MAX && **v & 0xffff == HS_MACRO) {
                if ((*v >> 16) as usize) < macros.len() {
                    *v = macro_code((*v >> 16) as u8);
                }
            }
        }
    }
    let mut c = KbConfig::new(vec![0; kb.glen as usize], matrix);
    c.colours = colours;
    c.macros = macros;
    let b = &l[8..];
    c.general[..5].copy_from_slice(&[profile, b[5], b[6], b[7], b[4]]);
    if let Some(i) = kb.leds.iter().position(|m| m.hw == b[0]) {
        c.set_mode(kb, i, None);
        let colour = if b[4] == 1 && kb.leds[i].random { COLORS as u8 } else { 0 };
        let find = |t: &[u8], v: u8| t.iter().position(|&x| x == v).unwrap_or(0) as u8;
        let l = Light { color: colour, speed: find(kb.speed, b[2]), bright: find(kb.light, b[1]) };
        // the keyboard answers for the mode it is in and for no other, so every other mode would
        // read back as brightness 0, and picking one would write that 0 and put the lights out.
        // The brightness the keyboard is showing is the only one there is to carry over.
        for j in 0..kb.leds.len() {
            c.set_light(kb, j, Light { color: 0, ..l });
        }
        c.set_light(kb, i, l);
    }
    Ok(c)
}

/// What `--device-dump` prints for a keyboard: the lighting as the app reads it, and, for a
/// HidServ keyboard, the key table exactly as the keyboard holds it, which is the thing the
/// layouts have to be numbered against (`hs_slot`).
pub fn dump(d: &Device, kb: &Kbd, c: &KbConfig) -> String {
    use std::fmt::Write;
    let mut o = String::new();
    let m = crate::models::current();
    let _ = writeln!(o, "{} ({}, rev {:04x})  device {}", m.name, m.key, d.found.bcd, d.path.display());
    let i = c.mode(kb);
    let l = c.light(kb, i);
    let name = kb.leds.get(i).map_or("?", |o| o.name);
    let _ = writeln!(o, "lighting: mode {i} ({name}) colour {} brightness {} speed {}", l.color, l.bright, l.speed);
    if let Some(rgb) = reported_rgb(kb, c) {
        let _ = writeln!(o, "the keyboard reports colour #{rgb:06x}");
    }
    let _ = writeln!(o, "general: {}", c.general.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "));
    if let Some(h) = &kb.hs {
        let profile = c.general.first().copied().unwrap_or(0);
        match hs_table(d, h, profile) {
            Ok(t) => {
                let _ = writeln!(o, "key table of profile {profile}, {} entries as the keyboard orders them:", t.len());
                for (i, e) in t.iter().enumerate() {
                    let _ = write!(o, "{}{e:06x}", if i % 12 == 0 { "\n  " } else { " " });
                }
                let _ = writeln!(o);
            }
            Err(e) => {
                let _ = writeln!(o, "key table: {e}");
            }
        }
    }
    let painted: Vec<String> = kb
        .keys
        .iter()
        .filter_map(|k| {
            let v = c.colours.get(k.matrix as usize).copied().filter(|&v| v != u32::MAX && v != 0)?;
            Some(format!("{:06x}=#{v:06x}", k.default))
        })
        .collect();
    if !painted.is_empty() {
        let _ = writeln!(o, "per-key colours ({}): {}", painted.len(), painted.join(" "));
    }
    o
}

/// The key table exactly as the keyboard holds it, which is not the order the layout numbers
/// its keys in (`hs_slot`). `--device-dump` prints it, so the two can be compared.
/// `size` bytes from `off`, in the 0x38 the protocol carries at a time.
pub fn hs_cmds(d: &Device, cmd: u8, off: u16, size: usize) -> std::io::Result<Vec<u8>> {
    let mut t = Vec::with_capacity(size);
    while t.len() < size {
        let n = (size - t.len()).min(0x38);
        let r = hs_cmd(d, cmd, off + t.len() as u16, n as u8, &[])?;
        t.extend_from_slice(r.get(8..8 + n).ok_or_else(|| std::io::Error::other("short answer"))?);
    }
    Ok(t)
}

pub fn hs_table(d: &Device, h: &Hs, profile: u8) -> std::io::Result<Vec<u32>> {
    let t = hs_cmds(d, 0x07, profile as u16 * h.stride, HS_ENTRIES * 3)?;
    Ok(t.chunks(3).map(|e| e[0] as u32 | (e[1] as u32) << 8 | (e[2] as u32) << 16).collect())
}

/// The writes of an Apply, inside 01 / 02 as the driver does: the active mode's lighting bytes
/// (06), and the key table (08) in the keyboard's own order (`hs_slot`).
/// `table` is the key table as the keyboard answered it, which is the only thing that may be
/// written back over: a chunk carries the slots around the changed one too, and the app knows
/// where only nine in ten of them belong (`hs_slot`).
/// `ids` gives each of the window's macros its place in the library, and `area` is the macro
/// area to write first (FUN_004376f0), when it changed.
#[allow(clippy::too_many_arguments)]
pub fn hs_packets(kb: &Kbd, h: &Hs, table: &[u32], kcol: &[u8], new: &KbConfig, current: &KbConfig, palettes: &[[u32; COLORS]], ids: &[u8], area: Option<&[u8]>) -> Vec<[u8; 64]> {
    let profile = current.general.first().copied().unwrap_or(0).min(2) as u16;
    let mut out = vec![hs_packet(0x01, 0, 0, &[])];
    if let Some(a) = area {
        for off in (0..a.len()).step_by(0x38) {
            let end = (off + 0x38).min(a.len());
            out.push(hs_packet(0x0a, off as u16, (end - off) as u8, &a[off..end]));
        }
    }
    // the keyboard's own order (`hs_slot`), not the layout's: a key with no slot of its own
    // is one the keyboard answers elsewhere and is left exactly as it holds it
    let old: Vec<u8> = (0..HS_ENTRIES)
        .map(|i| table.get(i).copied().unwrap_or(0))
        .flat_map(|v| [v as u8, (v >> 8) as u8, (v >> 16) as u8])
        .collect();
    let mut t = old.clone();
    for k in kb.keys {
        let (Some(s), v) = (hs_slot(k.matrix), new.matrix[k.matrix as usize]) else { continue };
        let v = match macro_index(v) {
            Some(i) => ids.get(i as usize).map_or(u32::MAX, |&n| HS_MACRO | (n as u32) << 16),
            None => v,
        };
        if v != u32::MAX && 3 * s + 3 <= t.len() {
            t[3 * s..3 * s + 3].copy_from_slice(&[v as u8, (v >> 8) as u8, (v >> 16) as u8]);
        }
    }
    for off in (0..t.len()).step_by(0x38) {
        let end = (off + 0x38).min(t.len());
        if t[off..end] != old[off..end] {
            out.push(hs_packet(0x08, profile * h.stride + off as u16, (end - off) as u8, &t[off..end]));
        }
    }
    // the per-key colours, in the other table's order (`hs_colour`), with the same rule: only
    // the chunks that changed, over what the keyboard answered with
    if kb.custom_hw().is_some() && kcol.len() == 3 * HS_ENTRIES {
        let mut c = kcol.to_vec();
        for k in kb.keys {
            let i = match (hs_slot(k.matrix).map(hs_colour), new.colours.get(k.matrix as usize)) {
                (Some(i), Some(&v)) if v != u32::MAX => {
                    c[3 * i..3 * i + 3].copy_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8]);
                    i
                }
                _ => continue,
            };
            debug_assert!(3 * i + 3 <= c.len());
        }
        for off in (0..c.len()).step_by(0x38) {
            let end = (off + 0x38).min(c.len());
            if c[off..end] != kcol[off..end] {
                out.push(hs_packet(0x06, HS_KEYCOLOR + profile * HS_KC_STRIDE + off as u16, (end - off) as u8, &c[off..end]));
            }
        }
    }
    let i = new.mode(kb);
    if let Some(m) = kb.leds.get(i) {
        let l = new.light(kb, i);
        let base = profile * HS_LIGHT;
        let speed = kb.speed.get(l.speed as usize).copied().unwrap_or(0);
        let bright = kb.light.get(l.bright as usize).copied().unwrap_or(0);
        out.push(hs_packet(0x06, base, 3, &[m.hw, bright, speed]));
        if m.color {
            if l.color as usize >= COLORS && m.random {
                out.push(hs_packet(0x06, base + 4, 1, &[1]));
            } else {
                let rgb = palettes.get(i).map_or(DEFAULT_PALETTE, |p| *p)[(l.color as usize).min(COLORS - 1)];
                out.push(hs_packet(0x06, base + 4, 4, &[0, (rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]));
            }
        }
    }
    out.push(hs_packet(0x02, 0, 0, &[]));
    out
}

/// duilib light block: 0x2d bytes at profile * 0x19 (CEevisionKeyboardDevice FUN_0049cb30 /
/// FUN_0049e770): 01 mode, 02 brightness 0-5, 03 4 - speed, 04 direction, 05 colourful, 06-08 RGB.
const DU_LIGHT: usize = 0x2d;

fn du_read(d: &Device, kb: &Kbd) -> std::io::Result<KbConfig> {
    let (_, n) = crate::du::info(d)?;
    let profile = crate::du::read(d, 5, 0, 1)?[0];
    let l = crate::du::read(d, 5, profile as u16 * 0x19, DU_LIGHT)?;
    let t = crate::du::read(d, 7, 0, 3 * n.min(MATRIX))?;
    let mut matrix = vec![0u32; MATRIX];
    for (i, e) in t.chunks(3).enumerate() {
        matrix[i] = e[0] as u32 | (e[1] as u32) << 8 | (e[2] as u32) << 16;
    }
    let mut c = KbConfig::new(vec![0; kb.glen as usize], matrix);
    c.general[..5].copy_from_slice(&[profile, l[6], l[7], l[8], l[5]]);
    let raw = kb.glen as usize - DU_LIGHT;
    c.general[raw..].copy_from_slice(&l);
    if let Some(i) = kb.leds.iter().position(|m| m.hw == l[1]) {
        c.set_mode(kb, i, None);
        let colour = if l[5] != 0 && kb.leds[i].random { COLORS as u8 } else { 0 };
        let find = |t: &[u8], v: u8| t.iter().position(|&x| x == v).unwrap_or(0) as u8;
        let lt = Light { color: colour, speed: find(kb.speed, 4u8.wrapping_sub(l[3])), bright: find(kb.light, l[2]) };
        // as in `hs_read`: this keyboard answers for the mode it is in and no other, so the rest
        // would read as brightness 0 and picking one would write that 0 out to the lights
        for j in 0..kb.leds.len() {
            c.set_light(kb, j, Light { color: 0, ..lt });
        }
        c.set_light(kb, i, lt);
    }
    Ok(c)
}

/// The keys' macros as CEevisionKeyboardDevice writes them (K719-RGB-PRO.exe): FUN_004a0060
/// numbers them over the key table by first appearance, each key then holding `70 n mode` (0
/// once, 1 while held, 2 until pressed again) or `71 n times`, and FUN_004a0670 (vtable slot
/// 166) lays out the image as the mouse's (`du::macro_image`), written with command 0x15 from 0
/// before the key table. Keys with a macro that does not fit (`du::macro_events`) are an error.
pub fn du_macros(new: &KbConfig, keys: usize) -> std::io::Result<(Vec<(usize, [u8; 3])>, Option<Vec<u8>>)> {
    use crate::model::PlayMode;
    let (mut entries, mut order, mut images) = (Vec::new(), Vec::<u8>::new(), Vec::new());
    for (k, &c) in new.matrix.iter().enumerate().take(keys) {
        let Some(i) = macro_index(c) else { continue };
        let m = new.macros.get(i as usize).ok_or_else(|| std::io::Error::other("a key plays a macro the profile does not hold"))?;
        let n = match order.iter().position(|&x| x == i) {
            Some(n) => n,
            None => {
                let ev = crate::du::macro_events(m).ok_or_else(|| {
                    std::io::Error::other(format!("macro \"{}\" does not fit: up to {} events of keys and mouse buttons", m.name, crate::du::MACRO_EVENTS))
                })?;
                order.push(i);
                images.push(ev);
                order.len() - 1
            }
        } as u8;
        entries.push((k, match m.mode {
            PlayMode::Loop if m.loops > 1 => [0x71, n, m.loops.min(255) as u8],
            PlayMode::Loop => [0x70, n, 0],
            PlayMode::WhileHeld => [0x70, n, 1],
            PlayMode::Toggle => [0x70, n, 2],
        }));
    }
    let img = (!images.is_empty()).then(|| crate::du::macro_image(&images));
    Ok((entries, img))
}

/// The writes of an Apply as (command, offset, data), each inside 01 / 02 like the driver:
/// the macro image (15) when a key plays one, the key table (09) when it changed, then the
/// light block (06) with the active mode.
pub fn du_packets(kb: &Kbd, new: &KbConfig, current: &KbConfig, palettes: &[[u32; COLORS]], keys: usize) -> std::io::Result<Vec<(u8, u16, Vec<u8>)>> {
    let (macros, img) = du_macros(new, keys)?;
    let entry = |c: &KbConfig, i: usize| -> [u8; 3] {
        if std::ptr::eq(c, new) {
            if let Some(e) = macros.iter().find(|m| m.0 == i) {
                return e.1;
            }
        }
        let v = if c.matrix[i] == u32::MAX || macro_index(c.matrix[i]).is_some() { current.matrix[i] } else { c.matrix[i] };
        [v as u8, (v >> 8) as u8, (v >> 16) as u8]
    };
    let mut out = Vec::new();
    if let Some(img) = img {
        out.push((0x15, 0, img));
    }
    let t: Vec<u8> = (0..keys).flat_map(|i| entry(new, i)).collect();
    if t != (0..keys).flat_map(|i| entry(current, i)).collect::<Vec<u8>>() {
        out.push((9, 0, t));
    }
    let raw = kb.glen as usize - DU_LIGHT;
    let mut l = current.general[raw..].to_vec();
    let i = new.mode(kb);
    let (ci, lt) = (current.mode(kb), new.light(kb, i));
    let cl = current.light(kb, ci);
    // only what the UI changed: the block keeps the keyboard's own colour otherwise
    if let Some(m) = kb.leds.get(i).filter(|_| i != ci || lt != cl) {
        l[1] = m.hw;
        l[2] = kb.light.get(lt.bright as usize).copied().unwrap_or(0);
        l[3] = 4u8.wrapping_sub(kb.speed.get(lt.speed as usize).copied().unwrap_or(0));
        if m.color && (i != ci || lt.color != cl.color) {
            if lt.color as usize >= COLORS && m.random {
                l[5] = 1;
            } else {
                let rgb = palettes.get(i).map_or(DEFAULT_PALETTE, |p| *p)[(lt.color as usize).min(COLORS - 1)];
                l[5] = 0;
                l[6..9].copy_from_slice(&[(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]);
            }
        }
    }
    if l != current.general[raw..] {
        let profile = current.general[0] as u16;
        out.push((6, profile * 0x19, l));
    }
    Ok(out)
}

/// The key table of a CDevG5KB keyboard, which is the one block of that protocol whose layout
/// is known: `Key::matrix` of this family counts in the keyboard's own slots already (0 Esc,
/// 1 backtick, 6 F1, six to a column of the matrix), so an entry goes straight to its key.
///
/// The lighting is not read, because none of its bytes mean anything here yet. The settings
/// this returns are therefore the key table and nothing else, and writing is still refused.
fn g5_read(d: &Device, kb: &Kbd) -> std::io::Result<KbConfig> {
    let id = crate::g5::of(&d.found).ok_or_else(|| std::io::Error::other("no CDevG5KB interface"))?;
    let b = crate::g5::read_block(d, id, crate::g5::Cmd::Matrix, 0, 0x200)?;
    let mut matrix = vec![u32::MAX; MATRIX];
    for k in kb.keys {
        let i = 4 * k.matrix as usize;
        if let Some(e) = b.get(i..i + 4) {
            matrix[k.matrix as usize] = crate::g5::entry(e);
        }
    }
    let mut c = KbConfig::new(vec![0; kb.glen as usize], matrix);
    g5_read_macros(d, id, kb, &b, &mut c);
    // the lighting the keyboard is showing, so the window says what is on it rather than what
    // the saved file last held.
    //
    // A block that cannot be read used to be passed over, on the grounds that the keys are
    // worth showing on their own. What that actually produced was a window reporting the
    // lighting as off, because an untouched KbConfig reads as mode 0, and then an apply that
    // wrote nothing and said nothing (issue #2, over the dongle). A reading that failed is not
    // a keyboard with its lights off, so it is passed on.
    if let Ok(led) = crate::g5::read_block(d, id, crate::g5::Cmd::Led, 0, crate::g5::LED_BLOCK) {
        crate::g5::into_config(kb, &led, &mut c);
    }
    // the per-key colours: the first colour group of the Game block, the one every package's
    // KB.ini that was read has (GaoshouGroupNum=1, K762-RGB-PRO)
    g5_read_colours(d, kb, &mut c);
    Ok(c)
}

/// The keys' colours, group 0 of the Game block (by cable: `g5::read_game`).
fn g5_read_colours(d: &Device, kb: &Kbd, c: &mut KbConfig) {
    if let Ok(game) = crate::g5::read_game(d, 0) {
        c.colours = crate::g5::game_colours(kb, &game);
        c.game = true;
    }
}

/// How much of the Macro block is asked for: the driver never reads it back (GetMacro has no
/// caller), so this is the size `dump` has had answered on hardware, which holds any block the
/// driver can write (`MACRO_BUFFER` of records plus their directory).
const G5_MACRO_READ: usize = 0x900;

/// The macros the keys of layer `b` are bound to, out of the keyboard's Macro block, as macros
/// of the window. A binding whose macro cannot be read stays as the raw entry it is.
fn g5_read_macros(d: &Device, id: u8, kb: &Kbd, b: &[u8], c: &mut KbConfig) {
    let bound = |e: &[u8]| <[u8; 4]>::try_from(e).ok().and_then(crate::g5::macro_of_key);
    if !b.chunks(4).any(|e| bound(e).is_some()) {
        return;
    }
    let Ok(blk) = crate::g5::read_block(d, id, crate::g5::Cmd::Macro, 0, G5_MACRO_READ) else { return };
    let Some(recs) = crate::g5::macro_unblock(&blk) else { return };
    let mut macros: Vec<crate::model::Macro> = recs
        .iter()
        .map(|r| {
            let (name, acts) = crate::g5::macro_unrecord(r).unwrap_or_default();
            let mut m = crate::model::Macro::new(&name);
            m.steps = crate::g5::macro_steps(&acts);
            m
        })
        .collect();
    for k in kb.keys {
        let at = 4 * k.matrix as usize;
        let Some((mode, loops, n)) = b.get(at..at + 4).and_then(bound) else { continue };
        let Some(m) = macros.get_mut(n as usize - 1) else { continue };
        (m.mode, m.loops) = (mode, loops);
        c.matrix[k.matrix as usize] = macro_code(n - 1);
    }
    c.macros = std::mem::take(&mut macros);
}

/// A keyboard on its 2.4 GHz dongle, which carries the blocks of the cable over the packets of
/// `dg.rs`. The driver fills its Cfg block with the same function as the cable's Led block
/// (FUN_0048c760), so the lighting reads the same way, and its Matrix block is laid out as the
/// cable's is.
fn dg_read(d: &Device, kb: &Kbd, kind: crate::dg::Dongle) -> std::io::Result<KbConfig> {
    // 0x200, the same as the cable, since 0x80 is four bytes for each of only thirty-two keys
    // and these keyboards have three times that.
    //
    // Asked for, not required. The dongle does not always deliver the whole table, and making
    // the lighting depend on the keys having arrived is how a keyboard whose colours read
    // perfectly well showed none of them: the matrix read failed and took the config with it
    // (issue #2, 1.1.25). Keys that did not arrive stay unknown, which is what u32::MAX means
    // here, and the lighting is read either way.
    let mut matrix = vec![u32::MAX; MATRIX];
    if let Ok(b) = crate::dg::read_block(d, kind, crate::dg::Cmd::Matrix, 0, 0x200) {
        for k in kb.keys {
            let i = 4 * k.matrix as usize;
            if let Some(e) = b.get(i..i + 4) {
                matrix[k.matrix as usize] = crate::g5::entry(e);
            }
        }
    }
    let mut c = KbConfig::new(vec![0; kb.glen as usize], matrix);
    if let Ok(cfg) = crate::dg::read_block(d, kind, crate::dg::Cmd::Cfg, 0, crate::g5::LED_BLOCK) {
        crate::g5::into_config(kb, &cfg, &mut c);
    }
    Ok(c)
}

pub fn read_config(d: &Device, kb: &Kbd) -> std::io::Result<KbConfig> {
    if let Some(kind) = d.found.dongle() {
        return dg_read(d, kb, kind);
    }
    // a CDevG5KB keyboard keeps its settings in the blocks of g5.rs. Only one of them is
    // decoded, the key table, and that one is read so the layout can be checked against the
    // keyboard by whoever has it; nothing is written back (`write_config`, issue #2)
    if d.found.g5().is_some() {
        return g5_read(d, kb);
    }
    if let Some(v) = &kb.via {
        return via_read(d, kb, v);
    }
    if kb.du {
        return du_read(d, kb);
    }
    if let Some(h) = &kb.hs {
        return hs_read(d, kb, h);
    }
    if kb.mk {
        return mk_read(d, kb);
    }
    if kb.mg {
        return mg_read(d, kb);
    }
    if kb.write_only() {
        return Err(std::io::Error::other("this keyboard does not report its settings"));
    }
    if kb.byk {
        // FUN_00403210 "SyncKB": GET feature report 9, 0x7e codes
        let r = d.get_feature(9, 1 + 4 * BYK_MATRIX)?;
        let mut matrix: Vec<u32> = r[1..].chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        matrix.resize(MATRIX, 0);
        let l = d.get_feature(10, 1 + BYK_LIGHT)?;
        let mut c = byk_config(kb, matrix, &l[1..]);
        // report 11 is never read: the game groups start from the driver's defaults
        c.colours = kd_default_colours(kb);
        return Ok(c);
    }
    let general = read(d, 0x83, kb.pro, kb.glen as usize)?;
    let m = read(d, 0x84, kb.key, MATRIX * 4)?;
    let matrix = m.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let mut c = KbConfig::new(general, matrix);
    // the LED matrix is never read back, by the driver either: it starts from its defaults
    c.colours = kd_default_colours(kb);
    Ok(c)
}

/// The Gaoshou groups' colours as KeyboardDrv starts them (FUN_004429xx): in a group that lists
/// keys, those keys in the Cfg colour and the rest of the layout black; one listing none, black.
/// One set of MATRIX a group, u32::MAX off the layout; empty when the keyboard has none.
pub fn kd_default_colours(kb: &Kbd) -> Vec<u32> {
    let mut v = vec![u32::MAX; MATRIX * kb.gaoshou_keys.len()];
    for (g, lit) in kb.gaoshou_keys.iter().enumerate() {
        for k in kb.keys {
            let on = matches!(kb.func(k.default), KFunc::Key { usage, mods: 0 } if lit.contains(&usage));
            v[g * MATRIX + k.matrix as usize] = if on { kb.gaoshou_colour } else { 0 };
        }
    }
    v
}

/// The LED matrix FUN_004110e0 sends (SetLedMatrix): for each Gaoshou group three planes of 0x7e
/// bytes, the colours' components at (gaoshou_planes[k] + 3 * group) * 0x7e + the key's
/// matrix index; 0x800 bytes, written as the halves `06 09 bc` and `06 09 c0`. A key whose
/// colour the window does not hold is black, as in a group of the driver's that lists no key.
pub fn kd_led_matrix(kb: &Kbd, c: &KbConfig) -> Vec<u8> {
    let mut b = vec![0u8; 0x800];
    for g in 0..kb.gaoshou_keys.len() {
        for k in kb.keys {
            let m = k.matrix as usize;
            let v = c.colours.get(g * MATRIX + m).copied().filter(|&v| v != u32::MAX).unwrap_or(0);
            if m < 0x7e {
                for (j, x) in [(v >> 16) as u8, (v >> 8) as u8, v as u8].into_iter().enumerate() {
                    b[(kb.gaoshou_planes[j] as usize % 3 + 3 * g) * 0x7e + m] = x;
                }
            }
        }
    }
    b
}

/// Writes what changed (matrix, colour table, general block, in the drivers' order).
/// The lighting of a keyboard whose settings live in the blocks of `g5.rs`, on the cable or on
/// its dongle: the two carry the same 0x80 block and the driver fills both with the same
/// function, so one path writes either.
///
/// Read the block, move the lighting into it, write it back. Every byte that is not the mode or
/// a mode's own pair is left as the keyboard gave it, which is what makes this safe while 125
/// of the 128 are still unread, and the block it replaces is kept first so the write can be
/// undone.
///
/// The key table is not written. A keyboard whose keys have been changed is told so rather than
/// having the lighting applied and the keys quietly dropped.
/// The keys of a keyboard whose settings live in the blocks of `g5.rs`.
///
/// Read the layer the window holds, put the changed keys into it, write it back. Only the keys
/// that differ are touched; the rest of the block, including the two entries of this product
/// that nothing decodes, goes back as the keyboard gave it.
///
/// A key the registry holds in a shape whose block bytes cannot be known is refused by name
/// rather than guessed at, because `g5::entry` folds several shapes onto one value and the fold
/// cannot always be undone. The block being replaced is kept first, so `--kbd-undo` restores it.
fn g5_write_keys(d: &Device, kb: &Kbd, new: &KbConfig, current: &KbConfig) -> std::io::Result<()> {
    let was = crate::g5::read_keys(d)?;
    if was.len() < crate::g5::MATRIX_BLOCK {
        return Err(std::io::Error::other(format!(
            "the keyboard answered {} bytes of the {} of its key table, so nothing was written",
            was.len(),
            crate::g5::MATRIX_BLOCK
        )));
    }
    let mut now = was.clone();
    let mut ours = vec![false; now.len() / 4];
    for k in kb.keys {
        let at = 4 * k.matrix as usize;
        let (Some(&want), Some(&have)) =
            (new.matrix.get(k.matrix as usize), current.matrix.get(k.matrix as usize))
        else {
            continue;
        };
        if at + 4 > now.len() {
            continue;
        }
        if let Some(i) = macro_index(want) {
            // the binding carries the macro's play mode, which can change with the key unchanged
            let Some(m) = new.macros.get(i as usize) else {
                return Err(std::io::Error::other(format!("nothing was written: the key at slot {} is bound to a macro that is not there", k.matrix)));
            };
            now[at..at + 4].copy_from_slice(&crate::g5::macro_key(m.mode, m.loops, i + 1));
            ours[k.matrix as usize] = true;
            continue;
        }
        ours[k.matrix as usize] = true;
        if want == have || want == u32::MAX {
            continue;
        }
        let Some(bytes) = crate::g5::unentry(want) else {
            return Err(std::io::Error::other(format!(
                "nothing was written: what this keyboard would have to hold for the key at \
                 slot {} is not something this app can work out ({want:#010x}). Put that key \
                 back as it was and the rest will apply",
                k.matrix
            )));
        };
        now[at..at + 4].copy_from_slice(&bytes);
    }
    let block = g5_macro_block(d, new, &now, &ours)?;
    if now == was && block.is_none() {
        return Ok(());
    }
    let keep = crate::g5::kept_keys(d.found.model);
    if let Some(dir) = keep.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&keep, &was).map_err(|e| {
        std::io::Error::other(format!(
            "the key table could not be kept at {}, so nothing was written: {e}",
            keep.display()
        ))
    })?;
    // the driver's order: the key layers first, then the macros (`CDevG5KB::ApplySetting`)
    if now != was {
        crate::g5::write_keys(d, &now)?;
    }
    if let (Some(block), Some(id)) = (&block, crate::g5::of(&d.found)) {
        crate::g5::write_block(d, id, crate::g5::Cmd::Macro, 0, block)?;
        let back = crate::g5::read_block(d, id, crate::g5::Cmd::Macro, 0, G5_MACRO_READ)?;
        if back.get(..block.len()) != Some(&block[..]) {
            return Err(std::io::Error::other("the keyboard holds macros other than the ones written"));
        }
    }
    let back = crate::g5::read_keys(d)?;
    match back == now {
        true => Ok(()),
        false => Err(std::io::Error::other(format!(
            "the keyboard holds keys other than what was written; the table it had is kept at {}",
            keep.display()
        ))),
    }
}

/// The Macro block `new` needs, or nothing when the keyboard already holds it or no key of
/// `new` is bound to a macro.
///
/// Its buffer ids are the ones `order_macros` numbered, which is how the driver numbers them,
/// but only over the keys of layer 0, the one the window edits. A macro bound anywhere else (a
/// key of another layer, or an entry of this one outside the layout) keeps the id it had, so a
/// new block would leave it playing another macro: that is refused, as is the dongle, whose
/// packets for this block nobody has seen.
fn g5_macro_block(d: &Device, new: &KbConfig, now: &[u8], ours: &[bool]) -> std::io::Result<Option<Vec<u8>>> {
    if !new.matrix.iter().any(|&c| macro_index(c).is_some()) {
        return Ok(None);
    }
    let Some(id) = crate::g5::of(&d.found).filter(|_| d.found.dongle().is_none()) else {
        return Err(std::io::Error::other("nothing was written: macros are written to this keyboard over its cable"));
    };
    if let Some(m) = new.macros.iter().find(|m| m.steps.is_empty()) {
        return Err(std::io::Error::other(format!(
            "nothing was written: the macro {:?} has no steps; it is not in the macro list any more",
            m.name
        )));
    }
    let recs: Vec<Vec<u8>> = new
        .macros
        .iter()
        .map(|m| crate::g5::macro_acts(m).map(|a| crate::g5::macro_record(&m.name, &a)))
        .collect::<Result<_, _>>()
        .map_err(|e| std::io::Error::other(format!("nothing was written: {e}")))?;
    let block = crate::g5::macro_block(&recs).map_err(|e| std::io::Error::other(format!("nothing was written: {e}")))?;
    let had = crate::g5::read_block(d, id, crate::g5::Cmd::Macro, 0, G5_MACRO_READ)?;
    if had.get(..block.len()) == Some(&block[..]) {
        return Ok(None);
    }
    let elsewhere = |b: &[u8], mine: &dyn Fn(usize) -> bool| b.chunks(4).enumerate().any(|(i, e)| e[0] == 3 && !mine(i));
    if elsewhere(now, &|i| ours.get(i).copied().unwrap_or(false)) {
        return Err(std::io::Error::other(
            "nothing was written: an entry of the key table outside this layout plays a macro, and a new macro list would renumber it",
        ));
    }
    for layer in 1..4u8 {
        if let Ok(b) = crate::g5::read_block(d, id, crate::g5::Cmd::Matrix, layer, crate::g5::MATRIX_BLOCK) {
            if elsewhere(&b, &|_| false) {
                return Err(std::io::Error::other(format!(
                    "nothing was written: a key of layer {layer} plays a macro, and a new macro list would renumber it"
                )));
            }
        }
    }
    let keep = crate::g5::kept_macros(d.found.model);
    if let Some(dir) = keep.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&keep, &had).map_err(|e| {
        std::io::Error::other(format!("the macros could not be kept at {}, so nothing was written: {e}", keep.display()))
    })?;
    Ok(Some(block))
}

fn g5_write(d: &Device, kb: &Kbd, new: &KbConfig, current: &KbConfig) -> std::io::Result<()> {
    if new.matrix != current.matrix || new.matrix.iter().any(|&c| macro_index(c).is_some()) {
        g5_write_keys(d, kb, new, current)?;
    }
    g5_write_light(d, kb, new)?;
    // the key colours go last and stop nothing. They went before the lighting in 1.1.46 and a
    // failure there returned early, so the lighting was never written; and since the window kept
    // the painted colours, every apply after it failed the same way, which left a keyboard nothing
    // could be changed on (issue #2). The driver writes the colour group before the lighting, but
    // it does not read it back either.
    if new.game && new.colours != current.colours {
        g5_write_colours(d, kb, new).map_err(|e| std::io::Error::other(format!("everything else was written, but not the key colours: {e}")))?;
    }
    Ok(())
}

/// The lighting block of a CDevG5KB keyboard: read, kept for `--kbd-undo`, the window's lighting
/// laid over it, written and read back.
fn g5_write_light(d: &Device, kb: &Kbd, new: &KbConfig) -> std::io::Result<()> {
    if !new.light_read {
        return Err(std::io::Error::other(
            "the lighting of this keyboard was never read, so it will not be written. The \
             keyboard did not answer its lighting block on this connection, and writing what \
             the window happens to hold would put settings on it that never came off it",
        ));
    }
    let was = crate::g5::read_cfg(d)?;
    if was.len() < crate::g5::LED_BLOCK {
        return Err(std::io::Error::other(format!(
            "the keyboard answered {} bytes of its {}",
            was.len(),
            crate::g5::LED_BLOCK
        )));
    }
    let keep = crate::g5::kept_block(d.found.model);
    if let Some(dir) = keep.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&keep, &was).map_err(|e| {
        std::io::Error::other(format!(
            "the block could not be kept at {}, so nothing was written: {e}",
            keep.display()
        ))
    })?;

    let mut now = was.clone();
    crate::g5::from_config(kb, new, &mut now);
    if now == was {
        return Ok(());
    }
    crate::g5::write_cfg(d, &now)?;
    let back = crate::g5::read_cfg(d)?;
    match back == now {
        true => Ok(()),
        false => Err(std::io::Error::other(format!(
            "the keyboard holds something other than what was written; --kbd-undo puts back what it had, from {}",
            keep.display()
        ))),
    }
}

/// The per-key colours of a CDevG5KB keyboard: SetGame with colour group 0 and the group's three
/// planes, as `CDevG5KB::ApplySetting` sends a group whose dirty bit is set (command 6, by cable;
/// the dongle's CDev3632 sends none). The group is read first and only the keys the window holds a colour for
/// are laid over it, then read back.
fn g5_write_colours(d: &Device, kb: &Kbd, new: &KbConfig) -> std::io::Result<()> {
    let was = crate::g5::read_game(d, 0)?;
    let now = crate::g5::game_block(kb, &new.colours, &was);
    if was.len() >= now.len() && now[..] == was[..now.len()] {
        return Ok(());
    }
    crate::g5::write_game(d, 0, &now)?;
    let back = crate::g5::read_game(d, 0)?;
    if back.get(..now.len()) != Some(&now[..]) {
        return Err(std::io::Error::other("the keyboard holds other key colours than were written"));
    }
    Ok(())
}

pub fn write_config(d: &Device, kb: &Kbd, new: &KbConfig, current: &KbConfig, palettes: &[[u32; COLORS]]) -> std::io::Result<()> {
    // both of these keep their settings in the blocks of g5.rs, and the lighting is the part of
    // them that is decoded
    if d.found.dongle().is_some() || d.found.g5().is_some() {
        return g5_write(d, kb, new, current);
    }
    if !kb.takes_macros() && new.matrix.iter().any(|&c| macro_index(c).is_some()) {
        return Err(std::io::Error::other("nothing was written: this keyboard does not take macros from this app"));
    }
    if let Some(v) = &kb.via {
        return via_write(d, kb, v, new, current, palettes);
    }
    if let Some(h) = &kb.hs {
        let profile = current.general.first().copied().unwrap_or(0).min(2);
        let table = hs_table(d, h, profile)?;
        let kcol = match kb.custom_hw() {
            Some(_) => hs_cmds(d, 0x05, HS_KEYCOLOR + profile as u16 * HS_KC_STRIDE, 3 * HS_ENTRIES)?,
            None => Vec::new(),
        };
        let (ids, area) = hs_macros(d, new)?;
        for p in hs_packets(kb, h, &table, &kcol, new, current, palettes, &ids, area.as_deref()) {
            hs_cmd(d, p[3], u16::from_le_bytes([p[5], p[6]]), p[4], &p[8..])?;
        }
        return Ok(());
    }
    if kb.du {
        let (info, keys) = crate::du::info(d)?;
        for (c, off, data) in du_packets(kb, new, current, palettes, keys.min(MATRIX))? {
            let room = info.macro_room as usize * 0x80;
            if c == 0x15 && data.len() > room {
                return Err(std::io::Error::other(format!("the macros take {} bytes, the keyboard holds {room}", data.len())));
            }
            crate::du::cmd(d, 1, 0, 0, &[])?;
            crate::du::write(d, c, off, &data)?;
            crate::du::cmd(d, 2, 0, 0, &[])?;
        }
        return Ok(());
    }
    if kb.mk {
        return mk_write(d, kb, new, current);
    }
    if kb.mg {
        return mg_write(d, kb, new, current);
    }
    if kb.jl.is_some() {
        let mut ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u16);
        // the per-key mode (FUN_004e1cd0): the colours, 5 ms, then the lighting without the time
        if kb.custom_index() == Some(new.mode(kb)) {
            for p in jl_custom(new) {
                d.write_report(&p)?;
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            ms = 0;
        }
        if let Some(p) = jl_light(kb, new, palettes, ms) {
            d.write_report(&p)?;
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        if let Some(p) = jl_side_light(kb, new, ms) {
            d.write_report(&p)?;
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        if !kb.keys.is_empty() {
            jl_write_tables(d, kb, new)?;
        }
        let zones = jl_dz_packets(new, None);
        let zones = if zones.is_empty() { zones } else { jl_dz_packets(new, jl_ask_table(d, 0x26, 0, 2 * JL_ROWS * JL_COLS).as_deref()) };
        let axials = jl_axial_packets(new, None);
        let axials = if axials.is_empty() { axials } else { jl_axial_packets(new, jl_ask_table(d, 0x25, 2, JL_ROWS * JL_COLS).as_deref()) };
        for p in jl_perf_packets(kb, new).into_iter().chain(zones).chain(axials).chain(jl_snap_packets(new)).chain(jl_kbd_packets(new)) {
            d.write_report(&p)?;
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        return Ok(());
    }
    if kb.xy {
        for p in xy_packets(kb, new, palettes) {
            d.set_feature(&p, p.len())?;
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if !kb.st {
            xy_macros(d, kb, new)?;
        }
        return Ok(());
    }
    if kb.byk {
        if let Some(pkt) = byk_light(kb, new, current) {
            d.set_feature(&pkt, pkt.len())?;
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // ApplySetting: after the lighting, the game group's keys
        if let Some(pkt) = byk_game(kb, new) {
            d.set_feature(&pkt, pkt.len())?;
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let (area, matrix) = byk_macros(kb, new)?;
        if let Some(area) = area {
            // ApplySetting FUN_00403210: the macro buffers before the key matrix
            let mut pkt = vec![12u8];
            pkt.extend_from_slice(&area);
            d.set_feature(&pkt, pkt.len())?;
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        if matrix[..BYK_MATRIX] != current.matrix[..BYK_MATRIX] {
            let mut pkt = vec![9u8];
            pkt.extend(matrix[..BYK_MATRIX].iter().flat_map(|c| c.to_le_bytes()));
            d.set_feature(&pkt, pkt.len())?;
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        return Ok(());
    }
    let custom = new.p(kb.led_off as usize) != 0;
    if !kb.gaoshou_keys.is_empty() && new.colours != current.colours && (custom || !kb.gaoshou_custom_only) {
        // ApplySetting sends the LED matrix first
        let b = kd_led_matrix(kb, new);
        write(d, 0x09, 0xbc, 0x40, &b[..0x400])?;
        write(d, 0x09, 0xc0, 0x40, &b[0x400..])?;
    }
    let (blocks, matrix) = kd_macros(kb, new)?;
    for (addr, b) in &blocks {
        write(d, 0x05, *addr, 0x40, b)?;
    }
    if new.matrix != current.matrix || !blocks.is_empty() {
        let m: Vec<u8> = matrix.iter().flat_map(|c| c.to_le_bytes()).collect();
        write(d, 0x04, kb.key, 0x40, &m)?;
    }
    if !custom {
        write(d, 0x08, kb.rgb, 0x40, &rgb_table(kb, palettes))?;
    }
    if new.general != current.general {
        write(d, 0x03, kb.pro, 0, &new.general)?;
    }
    Ok(())
}

// ------------------------------------------------------------------ KeyboardDrv macros
//
// The KeyboardDrv builds (and the OemDrv ones of the same 0x88-byte general block) on Apply
// (FUN_0040d3b0, FillMatrix FUN_0040ce80, K652RGB-PRO build): walking the keys in the layout's
// order, each macro a key plays gets the next buffer id from 1 (up to Cfg [OPT] MacroBufferNum,
// 32 when absent) and its record, StMacro_To_HdMacro (FUN_0040c9d0), in the next 0x80 bytes;
// the key holds `10 00 MODE ID-1` (keyinfo_to_hardware_code: macro type 0 / 1 / 2 -> MODE 1 N
// times, 2 while held, 4 until another key, the G5 keyboards' modes). The records go out eight to a 0x400-byte block, `06 05 ADDR 00 40 ..` with ADDR
// dc, e0, e4, e8, before the key matrix. A record: the play count, big-endian (0 sent as 1),
// then two bytes an event, `0x80 when released | delay, usage` for a delay under 0x80 ms (under 4
// sent as 3), else `.. | delay % 100 (at least 3), usage, 00 03, delay / 100 big-endian`; no
// event goes past the record's last two bytes (six for a long one). The CDev916KB class of
// OemDrv assigns no buffer and writes no record (K686-RGB-PRO build 90bd18e7).

const KD_RECORD: usize = 0x80;
const KD_ADDR: [u8; 4] = [0xdc, 0xe0, 0xe4, 0xe8];
const KD_BUTTONS: [(&str, u8); 3] = [("Mouse Left", 0xf0), ("Mouse Right", 0xf1), ("Mouse Middle", 0xf2)];

/// StMacro_To_HdMacro: the record of a play count and events (usage, or f0..f2 for the mouse
/// buttons, 0 for a key the driver does not know; pressed; delay ms), and whether every event
/// went in.
pub fn kd_record(count: u16, events: &[(u8, bool, u32)], left: bool) -> ([u8; KD_RECORD], bool) {
    let mut r = [0u8; KD_RECORD];
    r[..2].copy_from_slice(&if count == 0 { [0, 1] } else { count.to_be_bytes() });
    let mut at = 2;
    for &(usage, pressed, delay) in events {
        if KD_RECORD - if delay > 0x7f { 6 } else { 2 } <= at {
            return (r, false);
        }
        r[at] = if pressed { 0 } else { 0x80 };
        let u = match usage {
            0xe4..=0xe7 if left => usage - 4,
            // the driver skips it, its flag left where the next event goes
            0 => continue,
            u => u,
        };
        if delay < 0x80 {
            r[at] |= delay.max(3) as u8;
            r[at + 1] = u;
            at += 2;
        } else {
            let h = (delay / 100) as u16;
            r[at] |= ((delay % 100) as u8).max(3);
            r[at + 1..at + 6].copy_from_slice(&[u, 0, 3, (h >> 8) as u8, h as u8]);
            at += 6;
        }
    }
    (r, true)
}

/// The usages the driver's table gives a key (VK_USAGE of the fixture) and the modifiers.
fn kd_recordable(u: u8) -> bool {
    matches!(u, 0x04..=0x31 | 0x33..=0x65 | 0x85 | 0x87 | 0x89 | 0xe0..=0xe7)
}

/// The window's macro as its record and the key's mode, or nothing when a step has no event in
/// the record or the record cannot hold them all. A delay belongs to the event before it.
pub fn kd_macro(m: &crate::model::Macro, left: bool) -> Option<([u8; KD_RECORD], u8)> {
    use crate::model::{Action, PlayMode};
    let mut ev: Vec<(u8, bool, u32)> = Vec::new();
    for s in &m.steps {
        let pressed = match s.action {
            Action::Delay => {
                if let Some(e) = ev.last_mut() {
                    e.2 = e.2.saturating_add(s.ms);
                }
                continue;
            }
            Action::Down => true,
            Action::Up => false,
        };
        let u = match KD_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, u)) => u,
            None => crate::device::key_usage(&s.key).filter(|&u| kd_recordable(u))?,
        };
        ev.push((u, pressed, 0));
    }
    let (count, mode) = match m.mode {
        PlayMode::Loop => (m.loops.clamp(1, 0xffff) as u16, 1),
        PlayMode::WhileHeld => (1, 2),
        PlayMode::Toggle => (1, 4),
    };
    let (r, all) = kd_record(count, &ev, left);
    all.then_some((r, mode))
}

/// The macro blocks to write and the key matrix that plays them, for the keys bound to a
/// macro (`order_macros` numbered them as FillMatrix does). Nothing to write without one.
pub fn kd_macros(kb: &Kbd, c: &KbConfig) -> std::io::Result<(Vec<(u8, Vec<u8>)>, Vec<u32>)> {
    let mut matrix = c.matrix.clone();
    if !c.matrix.iter().any(|&v| macro_index(v).is_some()) {
        return Ok((Vec::new(), matrix));
    }
    if kb.mbuf == 0 {
        return Err(std::io::Error::other("nothing was written: this keyboard's driver writes no macro"));
    }
    if c.macros.len() > kb.mbuf as usize {
        return Err(std::io::Error::other(format!("{} macros bound, the keyboard holds {}", c.macros.len(), kb.mbuf)));
    }
    let mut recs = Vec::new();
    let mut modes = Vec::new();
    for m in &c.macros {
        let (r, mode) = kd_macro(m, kb.mbuf_left).ok_or_else(|| {
            std::io::Error::other(format!("macro \"{}\" does not fit the keyboard's {KD_RECORD} bytes, or holds a key it cannot play", m.name))
        })?;
        recs.extend_from_slice(&r);
        modes.push(mode);
    }
    for v in matrix.iter_mut() {
        if let Some(i) = macro_index(*v) {
            *v = 0x10 | (modes[i as usize] as u32) << 16 | (i as u32) << 24;
        }
    }
    let blocks = recs.chunks(8 * KD_RECORD).zip(KD_ADDR).map(|(b, a)| {
        let mut v = b.to_vec();
        v.resize(8 * KD_RECORD, 0);
        (a, v)
    });
    Ok((blocks.collect(), matrix))
}

// ------------------------------------------------------------------ BYK901 lighting
//
// ApplySetting (FUN_00403210 of c755de9a) reads feature report 10 (0x29 bytes), puts four bytes
// over it and writes it back: the mode's Cfg [OPT] LedOpt<n> number, Cfg ColorGroupHw of the
// game-mode key group (left as the keyboard has it: the app does not edit the groups), the speed
// as 6 - the slider's 1..5 (FUN_004031d0) and the brightness, the slider's 0..5 (LightVal). A
// mode's LedOpt is `number, has speed, has brightness`; the keyboards pick no colour.

const BYK_LIGHT: usize = 0x29;

/// The settings read from a BYK901 keyboard: its key matrix and report 10, kept as the last
/// bytes of `general` with the mode and its speed / brightness in their places.
fn byk_config(kb: &Kbd, matrix: Vec<u32>, l: &[u8]) -> KbConfig {
    let mut c = KbConfig::new(vec![0; kb.glen as usize], matrix);
    let Some(raw) = (kb.glen as usize).checked_sub(BYK_LIGHT) else { return c };
    c.general[raw..].copy_from_slice(&l[..BYK_LIGHT]);
    if let Some(i) = kb.leds.iter().position(|m| m.hw == l[0]) {
        c.set_mode(kb, i, None);
        let find = |t: &[u8], v: u8| t.iter().position(|&x| x == v).unwrap_or(t.len()) as u8;
        let lt = Light { color: 0, speed: find(kb.speed, l[2]), bright: find(kb.light, l[3]) };
        // the keyboard holds the speed and brightness of the mode it is in only
        for j in 0..kb.leds.len() {
            c.set_light(kb, j, lt);
        }
    }
    c
}

/// Report 11 as ApplySetting sends it (flag 4) in the game mode (the LedOpt at Cfg
/// GaoshouIndex) on a custom group: the group's ColorGroupHw, then for matrix index m at
/// byte 1 + m 7 when the key is lit in that group, else 0 (0x7d keys; FUN_00403210).
fn byk_game(kb: &Kbd, new: &KbConfig) -> Option<Vec<u8>> {
    let hw = kb.leds.get(new.mode(kb))?.hw;
    if Some(hw) != kb.custom_hw() || kb.gaoshou_keys.is_empty() || !new.paints_group(kb) {
        return None;
    }
    let base = new.colour_base(kb);
    let mut pkt = vec![0u8; 1 + BYK_MATRIX];
    pkt[0] = 11;
    pkt[1] = new.group(kb) as u8 + 1;
    for m in 0..BYK_MATRIX - 1 {
        let c = new.colours.get(base + m).copied().unwrap_or(0);
        pkt[2 + m] = if c != 0 && c != u32::MAX { 7 } else { 0 };
    }
    Some(pkt)
}

/// Report 10 as ApplySetting sends it, if it differs from what the keyboard has.
fn byk_light(kb: &Kbd, new: &KbConfig, current: &KbConfig) -> Option<Vec<u8>> {
    let raw = (kb.glen as usize).checked_sub(BYK_LIGHT)?;
    let i = new.mode(kb);
    let m = kb.leds.get(i)?;
    let lt = new.light(kb, i);
    let mut l = current.general.get(raw..)?.to_vec();
    l[0] = m.hw;
    if !kb.gaoshou_keys.is_empty() {
        // nCurGameGroup + 1 (6fccdd79), ColorGroupHw[nCurGameGroup] in the other builds, the
        // same 1..15 in every package
        l[1] = new.group(kb) as u8 + 1;
    }
    if let Some(&s) = kb.speed.get(lt.speed as usize) {
        l[2] = s;
    }
    if let Some(&b) = kb.light.get(lt.bright as usize) {
        l[3] = b;
    }
    (l != current.general[raw..]).then(|| [&[10u8][..], &l].concat())
}

// ------------------------------------------------------------------ BYK901 macros
//
// ApplySetting (FUN_00403210 of the K552-KR build c755de9a): walking the 0x7e keys of the layout,
// each macro a key plays gets the next buffer id from 1 (up to Cfg [OPT] MacroBufferNum, 10 when
// absent, 4 on the 258a:013b keyboards) and its record, StMacro_To_HdMacro (FUN_00402e90), at the
// next 0xc0 bytes (MacroBufferSize); the 0x780 bytes go out as feature report 12 before the key
// matrix, and only when a key plays a macro. The key's code is keyinfo_to_hardware_code's
// (FUN_00402b30: `02 00 MODE 00`, macro type 0 / 1 / 2 -> 1 / 2 / 4) with the id - 1 in byte 1
// and, for type 0, the play count's low byte in byte 3. A record has no header: three bytes an
// event, `0x80 when released | delay / 10 & 0x7f, delay / 10 >> 7 & 0xf | 0xf0 for a modifier,
// usage` (a modifier's byte is its bit, 1 << (usage - e0); f0..f2 the mouse buttons), as long as
// the next event leaves three bytes free.

const BYK_RECORD: usize = 0xc0;
const BYK_AREA: usize = 0x780;

/// StMacro_To_HdMacro: the record of events (usage, e0..e7 a modifier, f0..f2 a mouse button, 0
/// a key the driver does not know; pressed; delay ms), and whether every event went in.
pub fn byk_record(events: &[(u8, bool, u32)]) -> ([u8; BYK_RECORD], bool) {
    let mut r = [0u8; BYK_RECORD];
    let mut at = 0;
    for &(usage, pressed, delay) in events {
        if BYK_RECORD - 3 <= at {
            return (r, false);
        }
        if !pressed {
            r[at] |= 0x80;
        }
        // the driver skips it, its flag left where the next event goes
        if usage == 0 {
            continue;
        }
        let d = delay / 10;
        let (high, value) = match usage {
            0xe0..=0xe7 => (0xf0, 1 << (usage - 0xe0)),
            u => (0, u),
        };
        r[at] |= d as u8 & 0x7f;
        r[at + 1] = (d >> 7) as u8 & 0xf | high;
        r[at + 2] = value;
        at += 3;
    }
    (r, true)
}

/// The usages the driver's table gives a key (USAGES of the fixture) but F13-F24, which the
/// table of the K718 and K636GLR-R build (6fccdd79) lacks.
fn byk_recordable(u: u8) -> bool {
    matches!(u, 0x04..=0x57 | 0x59..=0x65 | 0x85 | 0x87..=0x8b | 0xe0..=0xe7)
}

const BYK_BUTTONS: [(&str, u8); 3] = [("Mouse Left", 0xf0), ("Mouse Right", 0xf1), ("Mouse Middle", 0xf2)];

/// The window's macro as its record, the key's mode and play count, or nothing when a step has
/// no event in the record, a delay passes the record's 11 bits of tens of ms, or the record
/// cannot hold them all. A delay belongs to the event before it.
pub fn byk_macro(m: &crate::model::Macro) -> Option<([u8; BYK_RECORD], u8, u8)> {
    use crate::model::{Action, PlayMode};
    let mut ev: Vec<(u8, bool, u32)> = Vec::new();
    for s in &m.steps {
        let pressed = match s.action {
            Action::Delay => {
                let e = ev.last_mut()?;
                e.2 = e.2.saturating_add(s.ms);
                if e.2 > 20479 {
                    return None;
                }
                continue;
            }
            Action::Down => true,
            Action::Up => false,
        };
        let u = match BYK_BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, u)) => u,
            None => crate::device::key_usage(&s.key).filter(|&u| byk_recordable(u))?,
        };
        ev.push((u, pressed, 0));
    }
    let (mode, count) = match m.mode {
        PlayMode::Loop => (1, m.loops.clamp(1, 255) as u8),
        PlayMode::WhileHeld => (2, 0),
        PlayMode::Toggle => (4, 0),
    };
    let (r, all) = byk_record(&ev);
    (!ev.is_empty() && all).then_some((r, mode, count))
}

/// The macro buffers to write, if a key plays a macro, and the key matrix that plays them
/// (`order_macros` numbered the macros as the driver hands out its ids).
pub fn byk_macros(kb: &Kbd, c: &KbConfig) -> std::io::Result<(Option<Vec<u8>>, Vec<u32>)> {
    let mut matrix = c.matrix.clone();
    if !c.matrix.iter().any(|&v| macro_index(v).is_some()) {
        return Ok((None, matrix));
    }
    if c.macros.len() > kb.mbuf as usize {
        return Err(std::io::Error::other(format!("{} macros bound, the keyboard holds {}", c.macros.len(), kb.mbuf)));
    }
    let mut area = vec![0u8; BYK_AREA];
    let mut keys = Vec::new();
    for (i, m) in c.macros.iter().enumerate() {
        let (r, mode, count) = byk_macro(m).ok_or_else(|| {
            std::io::Error::other(format!("macro \"{}\" does not fit the keyboard's {BYK_RECORD} bytes, or holds a key it cannot play", m.name))
        })?;
        area[i * BYK_RECORD..(i + 1) * BYK_RECORD].copy_from_slice(&r);
        keys.push(u32::from_le_bytes([2, i as u8, mode, count]));
    }
    for v in matrix.iter_mut() {
        if let Some(i) = macro_index(*v) {
            *v = keys[i as usize];
        }
    }
    Ok((Some(area), matrix))
}

// ------------------------------------------------------------------ MosArt (K598-KNS / K599)

const MK_A0: usize = 0x18;
const MK_A1: usize = 0x6a;

/// Offset of the two areas in the general block (after the lighting pairs of every mode).
fn mk_base(kb: &Kbd) -> usize {
    PROFILE + PAIRS + 2 * kb.leds.len()
}

/// u16 checksum of an area (FUN_00437d9c), stored in its last two bytes.
pub fn mk_sum(a: &mut [u8]) {
    let n = a.len() - 2;
    let s = a[..n].iter().fold(0x8032u16, |s, &b| s.wrapping_add(b as u16));
    a[n..].copy_from_slice(&s.to_le_bytes());
}

/// Output report 8 with command `c`; waits for the echo (FUN_004371a8). Read replies carry the data
/// from byte 5.
fn mk_cmd(d: &Device, c: u8, addr: u16, data: &[u8], len: u8) -> std::io::Result<Vec<u8>> {
    let mut p = [0u8; 64];
    p[..5].copy_from_slice(&[8, c, addr as u8, (addr >> 8) as u8, len]);
    p[5..5 + data.len()].copy_from_slice(data);
    while d.read_report(0)?.is_some() {}
    d.write_report(&p)?;
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(1500) {
        if let Some(r) = d.read_report(300)? {
            if r.len() > 5 && r[0] == 8 && r[1] == c {
                return Ok(r);
            }
        }
    }
    Err(std::io::Error::other(format!("no answer to command {c}")))
}

fn mk_area(d: &Device, id: u8, addr: u16, n: usize) -> std::io::Result<Vec<u8>> {
    // FUN_00438ea0: the feature report, else command 3 in pieces of up to 0x3b bytes
    if let Ok(r) = d.get_feature(id, n + 1) {
        if r[0] == id && r[1..].iter().any(|&b| b != 0) {
            return Ok(r[1..].to_vec());
        }
    }
    let mut out = Vec::new();
    while out.len() < n {
        let k = (n - out.len()).min(0x3b);
        let r = mk_cmd(d, 3, addr + out.len() as u16, &[], k as u8)?;
        out.extend_from_slice(&r[5..5 + k]);
    }
    Ok(out)
}

/// Area 0 -> the general block's lighting (one setting for every mode).
pub fn mk_general(kb: &Kbd, a0: &[u8], a1: &[u8]) -> Vec<u8> {
    let mut c = KbConfig::new(vec![0; kb.glen as usize], vec![0; MATRIX]);
    let g = (a0[8] as usize).min(5);
    let i = (g * 3 + (a0[9 + g] as usize).min(2)).min(kb.leds.len().saturating_sub(1));
    let find = |t: &[u8], v: u8| t.iter().position(|&x| x == v).unwrap_or(t.len().saturating_sub(1)) as u8;
    let color = if a0[5] >= kb.random { COLORS as u8 } else { a0[5].min(COLORS as u8 - 1) };
    let l = Light { color, speed: find(kb.speed, a0[6]), bright: find(kb.light, a0[2].min(*kb.light.last().unwrap_or(&0))) };
    for m in 0..kb.leds.len() {
        c.set_light(kb, m, l);
    }
    c.set_mode(kb, i, None);
    let b = mk_base(kb);
    c.general[b..b + MK_A0].copy_from_slice(a0);
    c.general[b + MK_A0..b + MK_A0 + MK_A1].copy_from_slice(a1);
    c.general
}

/// The area 0 the keyboard is sent for `c`.
pub fn mk_area0(kb: &Kbd, c: &KbConfig) -> Vec<u8> {
    let b = mk_base(kb);
    let mut a = c.general[b..b + MK_A0].to_vec();
    let i = c.mode(kb);
    let l = c.light(kb, i);
    let (g, v) = (i / 3, i % 3);
    let old = (a[8] as usize).min(5) * 3 + (a[9 + (a[8] as usize).min(5)] as usize).min(2);
    if old != i {
        a[0xf] = 0; // a lighting effect replaces the custom mode
    }
    a[8] = g as u8;
    a[9 + g] = v as u8;
    // keep a fixed colour the menu cannot show (white)
    let shown = if a[5] >= kb.random { COLORS as u8 } else { a[5].min(COLORS as u8 - 1) };
    if l.color != shown {
        a[5] = if l.color as usize >= COLORS { kb.random } else { l.color };
    }
    a[6] = kb.speed.get(l.speed as usize).copied().unwrap_or(a[6]);
    let shown = kb.light.iter().position(|&x| x == a[2].min(*kb.light.last().unwrap_or(&0))).unwrap_or(0) as u8;
    if l.bright != shown {
        a[2] = kb.light.get(l.bright as usize).copied().unwrap_or(a[2]);
    }
    a[4] = 1;
    mk_sum(&mut a);
    a
}

fn mk_read(d: &Device, kb: &Kbd) -> std::io::Result<KbConfig> {
    mk_cmd(d, 1, 0, &[], 0)?;
    let a0 = mk_area(d, 0x14, 0, MK_A0)?;
    let a1 = mk_area(d, 0x15, 0x100, MK_A1)?;
    Ok(KbConfig::new(mk_general(kb, &a0, &a1), vec![0; MATRIX]))
}

/// FUN_0043a9e4: 1, 2, area 0 with command 5, 7, 1.
fn mk_write(d: &Device, kb: &Kbd, new: &KbConfig, current: &KbConfig) -> std::io::Result<()> {
    let a = mk_area0(kb, new);
    let b = mk_base(kb);
    if a[..MK_A0 - 2] == current.general[b..b + MK_A0 - 2] {
        return Ok(());
    }
    mk_cmd(d, 1, 0, &[], 0)?;
    mk_cmd(d, 2, 0, &[], 0)?;
    mk_cmd(d, 5, 0, &a, MK_A0 as u8)?;
    mk_cmd(d, 7, 0, &[], 0)?;
    mk_cmd(d, 1, 0, &[], 0)?;
    Ok(())
}

// ------------------------------------------------------------------ magnetic (K729RGB-M)

const MG: usize = 0x20;
/// Brightness byte of each UI level (the driver's slider: 0..100).
const MG_BRIGHT: [u8; 5] = [20, 40, 60, 80, 100];

fn mg_base(kb: &Kbd) -> usize {
    PROFILE + PAIRS + 2 * kb.leds.len()
}

/// The 65-byte report for command `c`, with its checksum.
pub fn mg_packet(c: u8, off: u16, data: &[u8], len: u8) -> [u8; 65] {
    let mut p = [0u8; 65];
    p[1] = 0x55;
    p[2] = c;
    p[5] = len;
    p[6..8].copy_from_slice(&off.to_le_bytes());
    p[9..9 + data.len()].copy_from_slice(data);
    p[4] = p[5..].iter().fold(0u8, |s, &b| s.wrapping_add(b));
    p
}

/// Sends `c`; with `answer`, waits for the keyboard's echo (FUN_00468890) and returns its data.
fn mg_cmd(d: &Device, c: u8, off: u16, data: &[u8], len: u8, answer: bool) -> std::io::Result<Vec<u8>> {
    while d.read_report(0)?.is_some() {}
    d.write_report(&mg_packet(c, off, data, len))?;
    if !answer {
        std::thread::sleep(std::time::Duration::from_millis(2));
        return Ok(Vec::new());
    }
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(1000) {
        if let Some(r) = d.read_report(50)? {
            if r.len() >= 8 + len as usize && r[0] == 0xaa && r[1] == c && r[4] == len && r[5..7] == off.to_le_bytes() {
                return Ok(r[8..8 + len as usize].to_vec());
            }
        }
    }
    Err(std::io::Error::other(format!("no answer to command {c}")))
}

fn mg_light(kb: &Kbd, a: &[u8]) -> (Option<usize>, Light) {
    let near = |t: &[u8], v: u8| (0..t.len()).min_by_key(|&i| (t[i] as i32 - v as i32).abs()).unwrap_or(0) as u8;
    let rgb = (a[14] as u32) << 16 | (a[15] as u32) << 8 | a[16] as u32;
    let color = if a[12] != 0 { COLORS as u8 } else { kb.default_palette().iter().position(|&c| c == rgb).unwrap_or(0) as u8 };
    let i = kb.leds.iter().position(|l| l.hw == a[8]);
    (i, Light { color, speed: near(kb.speed, a[10]), bright: near(&MG_BRIGHT, a[9]) })
}

/// The keyboard's settings block -> the general block (one setting for every mode).
pub fn mg_general(kb: &Kbd, a: &[u8], profile: u8) -> Vec<u8> {
    let mut c = KbConfig::new(vec![0; kb.glen as usize], vec![0; MATRIX]);
    let (i, l) = mg_light(kb, a);
    for m in 0..kb.leds.len() {
        c.set_light(kb, m, l);
    }
    c.set_mode(kb, i.unwrap_or(0), None);
    let b = mg_base(kb);
    c.general[b..b + MG].copy_from_slice(a);
    c.general[b + MG] = profile;
    c.general
}

/// The settings block the keyboard is sent for `c` (what the UI did not change keeps its bytes).
pub fn mg_block(kb: &Kbd, c: &KbConfig) -> Vec<u8> {
    let b = mg_base(kb);
    let mut a = c.general[b..b + MG].to_vec();
    let (old_i, old) = mg_light(kb, &a);
    let i = c.mode(kb);
    let l = c.light(kb, i);
    if old_i != Some(i) {
        a[8] = kb.leds[i].hw;
    }
    if l.color != old.color || old_i != Some(i) {
        a[12] = (l.color as usize >= COLORS) as u8;
        if (l.color as usize) < COLORS {
            let rgb = kb.default_palette()[l.color as usize];
            a[14..17].copy_from_slice(&[(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]);
        }
    }
    if l.speed != old.speed {
        a[10] = kb.speed[l.speed as usize];
    }
    if l.bright != old.bright {
        a[9] = MG_BRIGHT[(l.bright as usize).min(MG_BRIGHT.len() - 1)];
    }
    a
}

/// A key table: 0x90 entries of 3 bytes (`mg_code`) in 0x200, one per key layer, layer `n` at `n
/// << 9`; a profile's keys are its first layer, profile * 4 (0x9b4 = 0x9b8 * 4, FUN_00435000).
const MG_TABLE: usize = 0x200;
const MG_SLOTS: usize = 0x90;
/// The macro image (`mg_image`) is written once a profile, 0x800 apart.
const MG_MACROS: usize = 0x800;
/// The per-key mode's colours: R G B for the first 0x80 slots, at profile << 9, read with 0a and
/// written with 0b, six reports of 0x38 and the last 0x30 (FUN_0042b460 / FUN_0042d540).
const MG_COLOURS: usize = 0x180;

/// The general block past the settings and the profile: the table the keys are written over, then
/// the slot of each key of the layout (0xff: none).
fn mg_keys_base(kb: &Kbd) -> usize {
    mg_base(kb) + MG + 1
}

/// The key a table entry stands for, as FUN_0042a060 files it: [10 bit ..] the modifier of that
/// bit, [10 .. usage] the usage (none for 00 and ff), [f0 ff n] n << 8 | 0xff (the layouts' Fn is
/// 0x1ff).
fn mg_id(e: &[u8]) -> Option<u32> {
    match (e[0], e[1], e[2]) {
        (0x10, b, _) if b.count_ones() == 1 => Some(0xe0 + b.trailing_zeros()),
        (0x10, _, 0 | 0xff) => None,
        (0x10, _, u) => Some(u as u32),
        (0xf0, 0xff, n) => Some((n as u32) << 8 | 0xff),
        _ => None,
    }
}

/// The slot of each key of the layout (0xff: none), found as the driver finds it: the driver keeps
/// no slot numbers (the layouts' key_index are parsed and dropped), it reads layer 0 and files every
/// entry under the key it stands for (FUN_0042a060, the map at +0x9d4; a later entry wins).
pub fn mg_slots(kb: &Kbd, t0: &[u8]) -> Vec<u8> {
    let mut at = std::collections::HashMap::new();
    for (s, e) in t0.chunks(3).take(MG_SLOTS).enumerate() {
        if let Some(id) = mg_id(e) {
            at.insert(id, s as u8);
        }
    }
    kb.keys.iter().map(|k| mg_id(&k.default.to_le_bytes()).and_then(|id| at.get(&id).copied()).unwrap_or(0xff)).collect()
}

/// What the keyboard holds, from its settings block, profile, layer 0 (`t0`) and the profile's own
/// layer (`tp`).
pub fn mg_config(kb: &Kbd, a: &[u8], profile: u8, t0: &[u8], tp: &[u8]) -> KbConfig {
    let mut general = mg_general(kb, a, profile);
    let slots = mg_slots(kb, t0);
    let b = mg_keys_base(kb);
    // FUN_0042bab0 lays the keys over layer 0 as read for profile 0, and over zeros for the others
    if profile == 0 {
        general[b..b + MG_TABLE].copy_from_slice(&tp[..MG_TABLE]);
    }
    general[b + MG_TABLE..b + MG_TABLE + slots.len()].copy_from_slice(&slots);
    let mut matrix = vec![u32::MAX; MATRIX];
    for (k, &s) in kb.keys.iter().zip(&slots) {
        if s != 0xff {
            let e = &tp[3 * s as usize..];
            matrix[k.matrix as usize] = e[0] as u32 | (e[1] as u32) << 8 | (e[2] as u32) << 16;
        }
    }
    KbConfig::new(general, matrix)
}

/// Each profile has four key layers, profile * 4 + n: the keys, then the three Fn layers the
/// driver's layer tabs show (FUN_00435000 adds layer ids p * 4 .. p * 4 + 3) and an `f0 ff n`
/// key switches to. `matrix` holds them one after the other, MATRIX entries each; this appends
/// the next one from its table `t`, by the same slots as layer 0.
pub const MG_LAYERS: usize = 4;

pub fn mg_add_layer(kb: &Kbd, c: &mut KbConfig, t: &[u8]) {
    let b = mg_keys_base(kb) + MG_TABLE;
    let at = c.matrix.len();
    c.matrix.resize(at + MATRIX, u32::MAX);
    for (k, &s) in kb.keys.iter().zip(&c.general[b..b + kb.keys.len()]) {
        if s != 0xff {
            let e = &t[3 * s as usize..];
            c.matrix[at + k.matrix as usize] = e[0] as u32 | (e[1] as u32) << 8 | (e[2] as u32) << 16;
        }
    }
}

/// The switch performance table (commands a0 / a1, FUN_0042afe0 / FUN_00430750): 0x400 bytes at
/// profile * 0x400, read and written 0x38 at a time and the last 0x10, 8 bytes a slot (the key
/// table's slot, 0x80 of them): [0] switch type & 0x1f (written | 0xa0 on these ids, 0x8fc), [1]
/// key mode (1 rapid trigger: the driver's presets), [2..4] actuation - 1 (9 bits), [4] and bit 0
/// of [5] rapid-trigger press distance - 1, bits 1.. of [5] the press dead zone, [6] / [7] the
/// same for release. Distances in 0.01 mm, the switches' travel 3.40 mm (DAT_00586e74). The
/// driver writes zeros with each key of the layout laid over.
pub const MG_PERF: usize = 0x400;

/// A key's switch settings: mode (1 rapid trigger), actuation and rapid-trigger press and
/// release distances in 0.01 mm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Perf {
    pub mode: u8,
    pub actuation: u16,
    pub press: u16,
    pub release: u16,
}

/// Where key `k` keeps its switch settings in `perf`, if it has a slot there.
fn mg_perf_slot(kb: &Kbd, c: &KbConfig, k: usize) -> Option<usize> {
    let s = *c.general.get(mg_keys_base(kb) + MG_TABLE + k)? as usize;
    (s < MG_PERF / 8 && 8 * s + 8 <= c.perf.len()).then_some(8 * s)
}

pub fn mg_perf(kb: &Kbd, c: &KbConfig, k: usize) -> Option<Perf> {
    let e = &c.perf[mg_perf_slot(kb, c, k)?..][..8];
    let d = |lo: u8, hi: u8| ((hi as u16 & 1) << 8 | lo as u16) + 1;
    Some(Perf { mode: e[1], actuation: (u16::from_le_bytes([e[2], e[3]]) & 0x1ff) + 1, press: d(e[4], e[5]), release: d(e[6], e[7]) })
}

pub fn mg_set_perf(kb: &Kbd, c: &mut KbConfig, k: usize, p: Perf) {
    let Some(s) = mg_perf_slot(kb, c, k) else { return };
    let e = &mut c.perf[s..s + 8];
    let (a, r, l) = (p.actuation.clamp(1, 0x200) - 1, p.press.clamp(1, 0x200) - 1, p.release.clamp(1, 0x200) - 1);
    e[1] = p.mode;
    e[2..4].copy_from_slice(&a.to_le_bytes());
    e[4] = r as u8;
    e[5] = e[5] & !1 | (r >> 8) as u8;
    e[6] = l as u8;
    e[7] = e[7] & !1 | (l >> 8) as u8;
}

/// The table FUN_00430750 writes: zeros, and at each key's slot its settings as the driver
/// holds them (read back with the dead zones on), [0] with 0xa0.
fn mg_perf_table(kb: &Kbd, c: &KbConfig) -> Vec<u8> {
    let mut t = vec![0u8; MG_PERF];
    for k in 0..kb.keys.len() {
        let (Some(s), Some(p)) = (mg_perf_slot(kb, c, k), mg_perf(kb, c, k)) else { continue };
        let e = &c.perf[s..s + 8];
        let (a, r, l) = (p.actuation - 1, p.press - 1, p.release - 1);
        let w = [e[0] & 0x1f | 0xa0, p.mode, a as u8, (a >> 8) as u8, r as u8, (r >> 8) as u8 | e[5] >> 1 << 1 & 0x3e, l as u8, (l >> 8) as u8 | e[7] >> 1 << 1 & 0x3e];
        t[s..s + 8].copy_from_slice(&w);
    }
    t
}

/// The per-key colours from the profile's colour table `kc`, by the keys' slots.
pub fn mg_set_colours(kb: &Kbd, c: &mut KbConfig, kc: &[u8]) {
    let b = mg_keys_base(kb) + MG_TABLE;
    c.colours = vec![u32::MAX; MATRIX];
    for (k, &s) in kb.keys.iter().zip(&c.general[b..b + kb.keys.len()]) {
        let s = 3 * s as usize;
        if s < MG_COLOURS {
            c.colours[k.matrix as usize] = (kc[s] as u32) << 16 | (kc[s + 1] as u32) << 8 | kc[s + 2] as u32;
        }
    }
}

/// The colour table FUN_0042d540 writes: zeros, each key's colour at its slot (one the window
/// does not know as the keyboard has it, else 0).
fn mg_colours(kb: &Kbd, c: &KbConfig, current: &KbConfig) -> Vec<u8> {
    let b = mg_keys_base(kb) + MG_TABLE;
    let mut t = vec![0u8; MG_COLOURS];
    for (k, &s) in kb.keys.iter().zip(&current.general[b..b + kb.keys.len()]) {
        let (i, s) = (k.matrix as usize, 3 * s as usize);
        if s < MG_COLOURS {
            let known = |c: &KbConfig| c.colours.get(i).copied().filter(|&v| v != u32::MAX);
            let v = known(c).or_else(|| known(current)).unwrap_or(0);
            t[s..s + 3].copy_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
    }
    t
}

/// The key table FUN_0042bab0 writes for `c`: the base `current` keeps, each key of the layout
/// at its slot, a key left unset as the keyboard has it.
fn mg_table(kb: &Kbd, c: &KbConfig, current: &KbConfig, macros: &[(usize, [u8; 3])], layer: usize) -> Vec<u8> {
    let b = mg_keys_base(kb);
    // FUN_0042bab0: layer 0 as read under the keys of layer id 0, zeros under any other
    let mut t = match layer {
        0 => current.general[b..b + MG_TABLE].to_vec(),
        _ => vec![0; MG_TABLE],
    };
    let slots = &current.general[b + MG_TABLE..b + MG_TABLE + kb.keys.len()];
    for (k, &s) in kb.keys.iter().zip(slots) {
        let (i, s) = (layer * MATRIX + k.matrix as usize, s as usize);
        if s == 0xff {
            continue;
        }
        let e = match macros.iter().find(|m| m.0 == i) {
            Some(m) => m.1,
            None => {
                let v = if c.matrix[i] == u32::MAX || macro_index(c.matrix[i]).is_some() { current.matrix[i] } else { c.matrix[i] };
                [v as u8, (v >> 8) as u8, (v >> 16) as u8]
            }
        };
        t[3 * s..3 * s + 3].copy_from_slice(&e);
    }
    t
}

const MG_MOUSE: [(&str, u8); 3] = [("Mouse Left", 1), ("Mouse Middle", 2), ("Mouse Right", 3)];

/// A macro as FUN_0042c3f0 lays out its events: [delay lo, delay hi, flags, code], the delay
/// being the time after the event (the recorder puts the interval on the event before it,
/// FUN_0043aeb0), at least 1. A key is [40 | 2, usage] pressed and [2, usage] released (its usage
/// one FUN_0046b3b0 can give), a modifier [40 | 1, bit] / [1, bit], a mouse button [c2, n] / [82,
/// n] with the recorder's 1 left, 2 middle, 3 right (its side buttons come out as 7 and 8 whichever
/// was pressed, so they are not offered); the last event, when a release of a key, gets 0x80.
fn mg_events(m: &crate::model::Macro) -> Option<Vec<[u8; 4]>> {
    use crate::model::Action;
    let mut v: Vec<(u32, u8, u8)> = Vec::new();
    for s in &m.steps {
        let press = match s.action {
            Action::Delay => {
                if let Some(e) = v.last_mut() {
                    e.0 = (e.0 + s.ms).min(0xffff);
                }
                continue;
            }
            Action::Down => true,
            Action::Up => false,
        };
        let (flags, code) = match MG_MOUSE.iter().find(|b| b.0 == s.key) {
            Some(&(_, n)) => (if press { 0xc2 } else { 0x82 }, n),
            None => match crate::device::key_usage(&s.key)? {
                u @ 0xe0..=0xe7 => (1 | (press as u8) << 6, 1 << (u - 0xe0)),
                u @ (0x04..=0x31 | 0x33..=0x65 | 0x68..=0x73) => (2 | (press as u8) << 6, u),
                _ => return None,
            },
        };
        v.push((0, flags, code));
    }
    if let Some(e) = v.last_mut().filter(|e| e.1 & 0xc0 == 0) {
        e.1 |= 0x80;
    }
    (!v.is_empty()).then(|| v.iter().map(|&(d, f, c)| [d.max(1) as u8, (d.max(1) >> 8) as u8, f, c]).collect())
}

/// The macro image: 32 offsets of 16 bits, then each macro's events from 0x40 (FUN_0042c3f0).
fn mg_image(macros: &[Vec<[u8; 4]>]) -> Option<Vec<u8>> {
    let mut v = vec![0u8; 0x40];
    for (i, m) in macros.iter().enumerate() {
        let off = (v.len() as u16).to_le_bytes();
        v.get_mut(2 * i..2 * i + 2)?.copy_from_slice(&off);
        v.extend(m.iter().flatten());
    }
    (v.len() <= MG_MACROS).then_some(v)
}

/// The keys' macros: numbered by first appearance over the keys, each key holding `70 n v`, v
/// being the driver's repeat field (FUN_0043a9d0): a count of 1..254 (above that 99), 0 while
/// held, ff until pressed again; and the image they are written as.
pub fn mg_macros(new: &KbConfig) -> std::io::Result<(Vec<(usize, [u8; 3])>, Option<Vec<u8>>)> {
    use crate::model::PlayMode;
    let (mut entries, mut order, mut images) = (Vec::new(), Vec::<u8>::new(), Vec::new());
    for (k, &c) in new.matrix.iter().enumerate() {
        let Some(i) = macro_index(c) else { continue };
        let m = new.macros.get(i as usize).ok_or_else(|| std::io::Error::other("a key plays a macro the profile does not hold"))?;
        let n = match order.iter().position(|&x| x == i) {
            Some(n) => n,
            None => {
                let ev = mg_events(m).ok_or_else(|| std::io::Error::other(format!(
                    "macro \"{}\" cannot be written: keys and the left, middle and right mouse buttons only", m.name)))?;
                order.push(i);
                images.push(ev);
                order.len() - 1
            }
        } as u8;
        entries.push((k, [0x70, n, match m.mode {
            PlayMode::Loop if m.loops > 254 => 99,
            PlayMode::Loop => m.loops.max(1) as u8,
            PlayMode::WhileHeld => 0,
            PlayMode::Toggle => 0xff,
        }]));
    }
    let img = match images.is_empty() {
        true => None,
        false => Some(mg_image(&images).ok_or_else(|| std::io::Error::other("the macros do not fit the keyboard's 2 KB"))?),
    };
    Ok((entries, img))
}

/// The writes of an Apply, each list inside its own 1 / 2 as the driver does: the macro image
/// (0d, every profile's copy, 0x38 at a time and the rest, an empty write when nothing is left),
/// the profile's key table (09, ten writes) and its per-key colours (0b, seven) when they changed.
/// The lighting follows (`mg_write`).
pub fn mg_packets(kb: &Kbd, new: &KbConfig, current: &KbConfig) -> std::io::Result<Vec<Vec<(u8, u16, Vec<u8>)>>> {
    let (macros, img) = mg_macros(new)?;
    let mut out = Vec::new();
    if let Some(img) = img {
        let n = img.len() / 0x38 + 1;
        out.push((0..4).flat_map(|p| {
            let img = &img;
            (0..n).map(move |i| (0xd, (p * MG_MACROS + i * 0x38) as u16, img[i * 0x38..(i * 0x38 + 0x38).min(img.len())].to_vec()))
        }).collect());
    }
    let layers = (new.matrix.len().min(current.matrix.len()) / MATRIX).clamp(1, MG_LAYERS);
    for layer in 0..layers {
        let t = mg_table(kb, new, current, &macros, layer);
        if t != mg_table(kb, current, current, &[], layer) {
            let off = (current.general[mg_base(kb) + MG] as usize * 4 + layer) << 9;
            out.push((0..10).map(|i| (9, (off + i * 0x38) as u16, t[i * 0x38..(i * 0x38 + 0x38).min(MG_TABLE)].to_vec())).collect());
        }
    }
    if !new.perf.is_empty() && current.perf.len() == MG_PERF && new.perf != current.perf {
        let t = mg_perf_table(kb, new);
        let off = (current.general[mg_base(kb) + MG] as usize) * MG_PERF;
        out.push((0..0x13).map(|i| (0xa1, (off + i * 0x38) as u16, t[i * 0x38..(i * 0x38 + 0x38).min(MG_PERF)].to_vec())).collect());
    }
    let kc = mg_colours(kb, new, current);
    if kb.paints_keys() && kc != mg_colours(kb, current, current) {
        let off = (current.general[mg_base(kb) + MG] as usize) << 9;
        out.push((0..7).map(|i| (0xb, (off + i * 0x38) as u16, kc[i * 0x38..(i * 0x38 + 0x38).min(MG_COLOURS)].to_vec())).collect());
    }
    Ok(out)
}

/// One layer of keys (7), ten reads of 0x38 and the last 8 (FUN_0042a060).
fn mg_table_read(d: &Device, layer: u16) -> std::io::Result<Vec<u8>> {
    let mut t = Vec::with_capacity(MG_TABLE);
    for i in 0..10u16 {
        t.extend(mg_cmd(d, 7, (layer << 9) + i * 0x38, &[], if i == 9 { 8 } else { 0x38 }, true)?);
    }
    Ok(t)
}

fn mg_read(d: &Device, kb: &Kbd) -> std::io::Result<KbConfig> {
    mg_cmd(d, 1, 0, &[], 0, false)?;
    let r = (|| {
        let p = mg_cmd(d, 4, 0, &[], 0x10, true)?[0].min(3);
        let a = mg_cmd(d, 5, (p as u16) << 6, &[], MG as u8, true)?;
        let t0 = mg_table_read(d, 0)?;
        let tp = if p == 0 { t0.clone() } else { mg_table_read(d, p as u16 * 4)? };
        let mut c = mg_config(kb, &a, p, &t0, &tp);
        for n in 1..MG_LAYERS as u16 {
            let t = mg_table_read(d, p as u16 * 4 + n)?;
            mg_add_layer(kb, &mut c, &t);
        }
        // FUN_0042afe0: the switch settings, 0x13 reads of 0x38 and the last 0x10. A keyboard
        // that does not answer them keeps the rest: no Travel view, and nothing of it written
        let perf: std::io::Result<Vec<u8>> = (0..0x13u16)
            .map(|i| mg_cmd(d, 0xa0, p as u16 * MG_PERF as u16 + i * 0x38, &[], if i == 0x12 { 0x10 } else { 0x38 }, true))
            .collect::<std::io::Result<Vec<_>>>()
            .map(|v| v.concat());
        c.perf = perf.ok().filter(|v| v.len() == MG_PERF).unwrap_or_default();
        if kb.paints_keys() {
            let mut kc = Vec::with_capacity(MG_COLOURS);
            for i in 0..7u16 {
                kc.extend(mg_cmd(d, 0xa, ((p as u16) << 9) + i * 0x38, &[], if i == 6 { 0x30 } else { 0x38 }, true)?);
            }
            mg_set_colours(kb, &mut c, &kc);
        }
        Ok(c)
    })();
    mg_cmd(d, 2, 0, &[], 0, false)?;
    r
}

/// The macros and keys (`mg_packets`), then FUN_0042cd50: 1, read the block (5), write it (6),
/// 400 ms, 2.
fn mg_write(d: &Device, kb: &Kbd, new: &KbConfig, current: &KbConfig) -> std::io::Result<()> {
    for s in mg_packets(kb, new, current)? {
        if s.first().is_some_and(|w| w.0 == 0xb) {
            // FUN_0042d540 waits before its colours
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        mg_cmd(d, 1, 0, &[], 0, false)?;
        let r = s.iter().try_for_each(|(c, off, data)| mg_cmd(d, *c, *off, data, data.len() as u8, false).map(|_| ()));
        mg_cmd(d, 2, 0, &[], 0, false)?;
        r?;
    }
    let b = mg_base(kb);
    let a = mg_block(kb, new);
    if a == current.general[b..b + MG] {
        return Ok(());
    }
    let p = current.general[b + MG] as u16;
    mg_cmd(d, 1, 0, &[], 0, false)?;
    let r = (|| {
        let mut cur = mg_cmd(d, 5, p << 6, &[], MG as u8, true)?;
        cur[8..17].copy_from_slice(&a[8..17]);
        mg_cmd(d, 6, p << 6, &cur, MG as u8, false)?;
        std::thread::sleep(std::time::Duration::from_millis(400));
        Ok(())
    })();
    mg_cmd(d, 2, 0, &[], 0, false)?;
    r
}

/// The firmware name a Jieli keyboard answers to `01 0d` (None: no answer).
pub fn jl_name(d: &Device) -> Option<String> {
    let mut pkt = [0u8; 64];
    (pkt[0], pkt[1]) = (1, 0x0d);
    for _ in 0..3 {
        while d.read_report(0).ok()?.is_some() {}
        d.write_report(&pkt).ok()?;
        for _ in 0..4 {
            match d.read_report(300).ok()? {
                Some(r) if r.len() > 6 && r[1] == 0x0d => {
                    let t: Vec<u8> = r[6..].iter().copied().take_while(|&b| b != 0).collect();
                    let t = String::from_utf8_lossy(&t);
                    let name = t.split(',').next().unwrap_or("").trim().to_string();
                    if !name.is_empty() && !name.contains(':') {
                        return Some(name);
                    }
                }
                Some(_) => continue,
                None => break,
            }
        }
    }
    None
}

/// What a Jieli keyboard reports of one lighting zone, parsed as FUN_00487cc0 does: from byte 6
/// the ledTypes it has, up to a5 or 5a, then the speed and the brightness counts, the intervals
/// the driver gives its two sliders (FUN_006238a0, positions 0 to the count; 0 changes nothing).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JlZone {
    pub types: Vec<u8>,
    pub speed: u8,
    pub bright: u8,
}

/// Steps 0 to 255: a Jieli keyboard's tables are slices of it (`Kbd::steps`).
static STEPS: [u8; 256] = {
    let mut a = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        a[i] = i as u8;
        i += 1;
    }
    a
};

/// The zones each Jieli firmware reported (name, keys, side strip), asked once (`jl_identify`).
static JL_ZONES: std::sync::Mutex<Vec<(String, Option<JlZone>, Option<JlZone>)>> = std::sync::Mutex::new(Vec::new());

pub fn jl_zone(r: &[u8]) -> JlZone {
    let mut z = JlZone::default();
    let mut marked = false;
    for (i, &b) in r.iter().enumerate().skip(6) {
        if b == 0xa5 || b == 0x5a {
            marked = true;
        } else if marked {
            (z.speed, z.bright) = (b, r.get(i + 1).copied().unwrap_or(0));
            break;
        } else {
            z.types.push(b);
        }
    }
    z
}

/// One zone's report: the keys answer `01 0a` (app command 9, FUN_00485bb0), the side strip
/// `01 02` (app command 1, FUN_00485cc0, which the driver sends on the keys' answer).
fn jl_ask(d: &Device, wire: u8) -> Option<JlZone> {
    let mut pkt = [0u8; 64];
    (pkt[0], pkt[1]) = (1, wire);
    while d.read_report(0).ok()?.is_some() {}
    d.write_report(&pkt).ok()?;
    for _ in 0..4 {
        match d.read_report(300).ok()? {
            Some(r) if r.len() > 6 && r[1] == wire => return Some(jl_zone(&r)),
            Some(_) => continue,
            None => break,
        }
    }
    None
}

/// `jl_name`, and the first time a firmware is seen, the zones it reports (`Kbd::steps`).
pub fn jl_identify(d: &Device) -> Option<String> {
    let name = jl_name(d)?;
    if JL_ZONES.lock().ok()?.iter().any(|(n, ..)| *n == name) {
        return Some(name);
    }
    let keys = jl_ask(d, 0x0a);
    let side = keys.as_ref().and_then(|_| jl_ask(d, 0x02));
    if keys.is_some() {
        JL_ZONES.lock().ok()?.push((name.clone(), keys, side));
    }
    if let Some(t) = jl_ask_travel(d) {
        JL_TRAVEL.lock().ok()?.push((name.clone(), t));
    }
    Some(name)
}

// ------------------------------------------------------------------ Jieli switch settings
//
// The magnetic switches' settings (app command 0x29 = wire 0x21, `01 21 00 00 00 18 SUB`).
// SUB 4 asks the travel (FUN_00486b00); the answer (FUN_00487cc0) has the travel in steps at
// [7] (low) and [10] (high), the size of a step in 0.01 mm at [8] (0 = 10) and the least
// trigger travel at [11]. The Apply of the trigger page (FUN_00515d30 -> FUN_0049b3c0) sends
// SUB = the key mode, the picked keys as 22 bytes from [7] (one a column, bit = row), then the
// trigger travel twice, the rapid-trigger press and release distances, low bytes at [29..33]
// and high at [33..37]. The mode is 0, | 1 for distinct press and release distances
// ("Secondary sensitivity"), | 0x0c for rapid trigger ("Quick trigger"). The driver keeps
// what it sent per key and sends it again key by key when a keyboard is opened (FUN_004a5b90).

/// Per key of the 6 x 22 table (`Key::matrix`): [set][mode][travel][press][release], the
/// distances little-endian in the keyboard's steps; `set` 0 = never given, not sent. Then the
/// report rate and the debounce (`JL_KBD`), the dead zones (`JL_DZ`).
pub const JL_PERF: usize = JL_ADV + JL_ROWS * JL_COLS * JL_ADV_LEN + 1;
/// The dead zones set here, top and bottom of each place of the table, each value + 1 (0 = not
/// set; values 0-10, the driver's sliders, FUN_00512260). The driver reads the table when it
/// opens a keyboard (`01 26 00 00 00 01`, app 0x92, answered in five packets, row by row 22 a
/// row, FUN_004ab0a0 / FUN_00487cc0) and sends it whole for its keys (FUN_0049e780): `01 26 01
/// 00 n len`, 4 x 0x3a bytes and 0x20.
const JL_DZ: usize = JL_KBD + 2;
/// The switch (axial) type set here for each place of the table, 0 = not set (`JL_AXIALS`).
/// Read and sent as the dead zones: `01 25 02 00 00 01` answered in three packets (0x3a, 0x3a,
/// 0x10 bytes, FUN_00487cc0), `01 25 01 00 n len` (app 0x91, FUN_0049e190).
const JL_AX: usize = JL_DZ + 2 * JL_ROWS * JL_COLS;
/// SnapTap: 1 once its pairs were set here, the function on / off (value + 1, 0x80 while to be
/// sent), then 20 pairs of four bytes [1 mode key key], the keys by their Dec, mode 0-3 (the
/// driver's "Model" list, DSnapTapEventListItem), unused pairs zero. The driver writes them all
/// on every Apply (FUN_004a0120): `01 24 00 00 n 28`, two packets of ten pairs; on / off is
/// `01 24 03 00 00 01 v` (app 0x90, FUN_0049e070).
const JL_SNAP: usize = JL_AX + JL_ROWS * JL_COLS;
pub const JL_SNAP_PAIRS: usize = 20;
pub const JL_SNAP_MODES: u8 = 4;
/// The advanced key of each place of the table (the driver's "senior keys", DSeniorKeysPage),
/// what its slot packet carries from [6] (`JlAdv::bytes`, type 0 = none), then 1 once any was
/// set here. On Apply each key given one takes the next of 40 slots, `01 22 SLOT 00 00 32` (app 0x2a) and
/// its bytes (FUN_004b2880), and its table entry is [17 SLOT 00 00]; the slots left are emptied
/// after the macros (FUN_004a0120).
const JL_ADV: usize = JL_SNAP + 2 + 4 * JL_SNAP_PAIRS;
const JL_ADV_LEN: usize = 37;
pub const JL_ADV_SLOTS: usize = 40;

/// An advanced key (FUN_004b2880). Keys are table entries ([00 usage], combinations [13 ..]),
/// 0 = none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JlAdv {
    /// DKS: four travel points in 0.1 mm (the press, the bottom, the lift from it, the release;
    /// slider 1-30, the driver's start 15 30 30 15) and four actions, each a key and what it does
    /// at each point: 0 nothing, 1 a tap, 2 held on to the next point (DDksShowWidget draws 2 and
    /// 3 as a bar). [1, points, then each action's key and its four stages].
    Dks { points: [u8; 4], keys: [u32; 4], stages: [[u8; 4]; 4] },
    /// MT: one key held, another tapped; how long counts as held, in ms (the driver's 150,
    /// sent / 10). [2, hold key, tap key, ms / 10].
    Mt { hold: u32, tap: u32, ms: u16 },
    /// TGL: the key toggled, held down by one press and let go by the next. [3, key].
    Tgl { key: u32 },
}

impl JlAdv {
    pub const DKS: JlAdv = JlAdv::Dks { points: [15, 30, 30, 15], keys: [0; 4], stages: [[0; 4]; 4] };
    pub const MT: JlAdv = JlAdv::Mt { hold: 0, tap: 0, ms: 150 };
    pub const TGL: JlAdv = JlAdv::Tgl { key: 0 };

    pub fn kind(&self) -> u8 {
        match self {
            JlAdv::Dks { .. } => 1,
            JlAdv::Mt { .. } => 2,
            JlAdv::Tgl { .. } => 3,
        }
    }

    /// The key of action `n` (DKS 0-3; MT 0 held, 1 tapped; TGL 0), 0 = none.
    pub fn key(&self, n: usize) -> u32 {
        match self {
            JlAdv::Dks { keys, .. } => keys.get(n).copied().unwrap_or(0),
            JlAdv::Mt { hold, tap, .. } => [*hold, *tap].get(n).copied().unwrap_or(0),
            JlAdv::Tgl { key } => if n == 0 { *key } else { 0 },
        }
    }

    pub fn set_key(&mut self, n: usize, code: u32) {
        match self {
            JlAdv::Dks { keys, .. } => {
                if let Some(k) = keys.get_mut(n) {
                    *k = code;
                }
            }
            JlAdv::Mt { hold, tap, .. } => *(if n == 0 { hold } else { tap }) = code,
            JlAdv::Tgl { key } => *key = code,
        }
    }

    fn bytes(&self) -> [u8; JL_ADV_LEN] {
        let mut b = [0u8; JL_ADV_LEN];
        b[0] = self.kind();
        match *self {
            JlAdv::Dks { points, keys, stages } => {
                b[1..5].copy_from_slice(&points);
                for i in 0..4 {
                    b[5 + 8 * i..9 + 8 * i].copy_from_slice(&keys[i].to_le_bytes());
                    b[9 + 8 * i..13 + 8 * i].copy_from_slice(&stages[i]);
                }
            }
            JlAdv::Mt { hold, tap, ms } => {
                b[1..5].copy_from_slice(&hold.to_le_bytes());
                b[5..9].copy_from_slice(&tap.to_le_bytes());
                b[9] = (ms / 10).min(255) as u8;
            }
            JlAdv::Tgl { key } => b[1..5].copy_from_slice(&key.to_le_bytes()),
        }
        b
    }

    fn from_bytes(b: &[u8]) -> Option<JlAdv> {
        let key = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        match b.first()? {
            1 => Some(JlAdv::Dks {
                points: [b[1], b[2], b[3], b[4]],
                keys: std::array::from_fn(|i| key(5 + 8 * i)),
                stages: std::array::from_fn(|i| [b[9 + 8 * i], b[10 + 8 * i], b[11 + 8 * i], b[12 + 8 * i]]),
            }),
            2 => Some(JlAdv::Mt { hold: key(1), tap: key(5), ms: b[9] as u16 * 10 }),
            3 => Some(JlAdv::Tgl { key: key(1) }),
            _ => None,
        }
    }
}

/// Key `k`'s advanced key.
pub fn jl_adv(kb: &Kbd, c: &KbConfig, k: usize) -> Option<JlAdv> {
    let m = kb.keys.get(k)?.matrix as usize;
    jl_adv_at(c, m)
}

fn jl_adv_at(c: &KbConfig, m: usize) -> Option<JlAdv> {
    if c.perf.len() != JL_PERF || m >= JL_ROWS * JL_COLS {
        return None;
    }
    JlAdv::from_bytes(&c.perf[JL_ADV + m * JL_ADV_LEN..JL_ADV + (m + 1) * JL_ADV_LEN])
}

pub fn jl_set_adv(kb: &Kbd, c: &mut KbConfig, k: usize, a: Option<JlAdv>) {
    let Some(m) = kb.keys.get(k).map(|k| k.matrix as usize).filter(|&m| m < JL_ROWS * JL_COLS && c.perf.len() == JL_PERF) else { return };
    c.perf[JL_ADV + m * JL_ADV_LEN..JL_ADV + (m + 1) * JL_ADV_LEN].copy_from_slice(&a.map_or([0; JL_ADV_LEN], |a| a.bytes()));
    c.perf[JL_PERF - 1] = 1;
}

/// The byte witmodSdk.dll puts on the wire for an app command (CWitmodHid_HidWriteBuff): n + 1
/// up to 0x1b, then 0x1c-0x25 -> 0x40-0x49, 0x26-0x2c -> 0x1e-0x24, 0x90-0x95 -> 0x24-0x29, and
/// 0x64 onwards the same as 0x00 onwards; anything else is not sent.
const fn jl_wire(app: u8) -> Option<u8> {
    let n = if app >= 0x64 && app <= 0x8f { app - 0x64 } else { app };
    match n {
        0..=0x1b => Some(n + 1),
        0x1c..=0x25 => Some(n - 0x1c + 0x40),
        0x26..=0x2c => Some(n - 0x26 + 0x1e),
        0x90..=0x95 => Some(n - 0x90 + 0x24),
        _ => None,
    }
}

/// App command 0x2a, the advanced keys (FUN_004b2880).
const JL_ADV_WIRE: u8 = match jl_wire(0x2a) {
    Some(w) => w,
    None => 0,
};

fn jl_adv_packet(slot: u8, b: &[u8; JL_ADV_LEN]) -> [u8; 64] {
    let mut p = [0u8; 64];
    p[..6].copy_from_slice(&[1, JL_ADV_WIRE, slot, 0, 0, 0x32]);
    p[6..6 + JL_ADV_LEN].copy_from_slice(b);
    p
}

/// The switch types the driver knows (FUN_0040daf0): id, travel in 0.1 mm, its short name.
pub const JL_AXIALS: [(u8, u8, &str); 17] = [
    (1, 34, "HM1"), (2, 34, "HH1"), (3, 34, "CY1"), (4, 34, "TW1"), (5, 34, "TC1"), (6, 34, "SL1"),
    (7, 39, "FZ1"), (8, 34, "GJP"), (9, 34, "HMZ"), (10, 39, "GW1"), (11, 34, "VA1"), (12, 34, "OTK"),
    (13, 34, "CN1"), (14, 34, "RY1"), (15, 34, "WCG"), (16, 36, "JY1"), (17, 34, "CS1"),
];
/// Where the keyboard-wide settings start in `KbConfig::perf`: the report rate (0-3 = 1, 2, 4,
/// 8 kHz, onBackCurrentPositionNum_RateOfReturn FUN_00514ae0) and the debounce (0-7, the
/// driver's control has 8 positions and sends the position, FUN_00514a50), each value + 1 (0 =
/// never set) with 0x80 while it is still to be sent.
const JL_KBD: usize = JL_ROWS * JL_COLS * 8;
const JL_SEND: u8 = 0x80;

/// A Jieli magnetic keyboard's travel (`jl_ask_travel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JlTravel {
    /// The full travel, in steps.
    pub steps: u16,
    /// A step in 0.01 mm.
    pub unit: u8,
    /// The least trigger travel, in steps.
    pub min: u8,
}

/// The travel each Jieli firmware reported (`jl_identify`).
static JL_TRAVEL: std::sync::Mutex<Vec<(String, JlTravel)>> = std::sync::Mutex::new(Vec::new());

fn jl_ask_travel(d: &Device) -> Option<JlTravel> {
    let mut pkt = [0u8; 64];
    pkt[..7].copy_from_slice(&[1, 0x21, 0, 0, 0, 0x18, 4]);
    while d.read_report(0).ok()?.is_some() {}
    d.write_report(&pkt).ok()?;
    for _ in 0..4 {
        match d.read_report(300).ok()? {
            Some(r) if r.len() > 11 && r[1] == 0x21 && r[6] == 4 => return Some(jl_travel_answer(&r)),
            Some(_) => continue,
            None => break,
        }
    }
    None
}

pub fn jl_travel_answer(r: &[u8]) -> JlTravel {
    JlTravel { steps: u16::from_le_bytes([r[7], r[10]]), unit: if r[8] == 0 { 10 } else { r[8] }, min: r[11] }
}

/// The travel the keyboard reported; before one has, 4.0 mm in steps of 0.1 mm (only shown,
/// the settings are kept in steps).
pub fn jl_travel(kb: &Kbd) -> JlTravel {
    let reported = JL_TRAVEL.lock().ok().and_then(|t| {
        kb.jl.and_then(|names| t.iter().find(|(n, _)| names.contains(&n.as_str())).map(|e| e.1))
    });
    reported.filter(|t| t.steps > 0).unwrap_or(JlTravel { steps: 40, unit: 10, min: 1 })
}

fn jl_perf_at(kb: &Kbd, k: usize) -> Option<usize> {
    let m = kb.keys.get(k)?.matrix as usize;
    (m < JL_ROWS * JL_COLS).then_some(8 * m)
}

/// Key `k`'s settings in steps; a key never given any shows the driver's slider defaults
/// (trigger at half the travel, FUN_00512260; rapid trigger at its least).
pub fn jl_perf(kb: &Kbd, c: &KbConfig, k: usize) -> Option<Perf> {
    let o = jl_perf_at(kb, k)?;
    let e = c.perf.get(o..o + 8)?;
    if e[0] == 0 {
        return Some(Perf { mode: 0, actuation: (jl_travel(kb).steps / 2).max(1), press: 1, release: 1 });
    }
    let v = |i: usize| u16::from_le_bytes([e[i], e[i + 1]]);
    Some(Perf { mode: (e[1] & 0x0c != 0) as u8, actuation: v(2), press: v(4), release: v(6) })
}

pub fn jl_set_perf(kb: &Kbd, c: &mut KbConfig, k: usize, p: Perf) {
    let Some(o) = jl_perf_at(kb, k) else { return };
    let Some(e) = c.perf.get_mut(o..o + 8) else { return };
    let mode = if p.mode == 1 { 0x0c } else { 0 } | (p.press != p.release) as u8;
    e[0] = 1;
    e[1] = mode;
    e[2..4].copy_from_slice(&p.actuation.to_le_bytes());
    e[4..6].copy_from_slice(&p.press.to_le_bytes());
    e[6..8].copy_from_slice(&p.release.to_le_bytes());
}

/// The trigger page's packets for every key given settings, one for the keys that share them.
pub fn jl_perf_packets(kb: &Kbd, c: &KbConfig) -> Vec<[u8; 64]> {
    if c.perf.len() != JL_PERF {
        return Vec::new();
    }
    let mut groups: Vec<([u8; 7], [u8; JL_COLS])> = Vec::new();
    for k in 0..kb.keys.len() {
        let Some(o) = jl_perf_at(kb, k) else { continue };
        let e = &c.perf[o..o + 8];
        if e[0] == 0 {
            continue;
        }
        let m = o / 8;
        let id: [u8; 7] = e[1..8].try_into().unwrap();
        let i = groups.iter().position(|g| g.0 == id).unwrap_or_else(|| {
            groups.push((id, [0; JL_COLS]));
            groups.len() - 1
        });
        groups[i].1[m % JL_COLS] |= 1 << (m / JL_COLS);
    }
    groups
        .into_iter()
        .map(|(id, mask)| {
            let mut p = [0u8; 64];
            p[..7].copy_from_slice(&[1, 0x21, 0, 0, 0, 0x18, id[0]]);
            p[7..7 + JL_COLS].copy_from_slice(&mask);
            let (t, a, r) = ([id[1], id[2]], [id[3], id[4]], [id[5], id[6]]);
            p[29..37].copy_from_slice(&[t[0], t[0], a[0], r[0], t[1], t[1], a[1], r[1]]);
            p
        })
        .collect()
}

/// The report rate (0-3) and debounce (0-7) last chosen, if ever.
pub fn jl_rate_debounce(c: &KbConfig) -> (Option<u8>, Option<u8>) {
    let v = |i: usize| c.perf.get(JL_KBD + i).map(|b| b & !JL_SEND).filter(|&b| b > 0).map(|b| b - 1);
    (v(0), v(1))
}

pub fn jl_set_rate_debounce(c: &mut KbConfig, rate: Option<u8>, debounce: Option<u8>) {
    if c.perf.len() != JL_PERF {
        return;
    }
    let now = jl_rate_debounce(c);
    for (i, v, old) in [(0, rate.map(|r| r.min(3)), now.0), (1, debounce.map(|d| d.min(7)), now.1)] {
        // a value chosen again is not sent again
        if let Some(v) = v.filter(|&v| Some(v) != old) {
            c.perf[JL_KBD + i] = (v + 1) | JL_SEND;
        }
    }
}

/// The debounce and report-rate packets still to be sent (SUB 10 / SUB 9 `1 n`,
/// FUN_0049bec0 / FUN_0049c0a0), the rate last: the keyboard restarts to take it.
pub fn jl_kbd_packets(c: &KbConfig) -> Vec<[u8; 64]> {
    if c.perf.len() != JL_PERF {
        return Vec::new();
    }
    [(1, 10u8), (0, 9)]
        .into_iter()
        .filter(|&(i, _)| c.perf[JL_KBD + i] & JL_SEND != 0)
        .map(|(i, sub)| {
            let v = (c.perf[JL_KBD + i] & !JL_SEND) - 1;
            let mut p = [0u8; 64];
            p[..9].copy_from_slice(&[1, 0x21, 0, 0, 0, 0x18, sub, 1, if sub == 9 { 1 << v } else { v }]);
            p
        })
        .collect()
}

/// Key `k`'s dead zones (top, bottom) as set here; 0 when never set (the keyboard's own stand).
pub fn jl_dead_zone(kb: &Kbd, c: &KbConfig, k: usize) -> Option<(u8, u8)> {
    let m = kb.keys.get(k)?.matrix as usize;
    let e = c.perf.get(JL_DZ + 2 * m..JL_DZ + 2 * m + 2).filter(|_| c.perf.len() == JL_PERF && m < JL_ROWS * JL_COLS)?;
    Some((e[0].saturating_sub(1), e[1].saturating_sub(1)))
}

pub fn jl_set_dead_zone(kb: &Kbd, c: &mut KbConfig, k: usize, top: u8, bottom: u8) {
    let Some(m) = kb.keys.get(k).map(|k| k.matrix as usize).filter(|&m| m < JL_ROWS * JL_COLS && c.perf.len() == JL_PERF) else { return };
    c.perf[JL_DZ + 2 * m] = top.min(10) + 1;
    c.perf[JL_DZ + 2 * m + 1] = bottom.min(10) + 1;
}

/// A table the keyboard answers in packets of 0x3a bytes from [6], [4] = the packet (the dead
/// zones: wire 0x26, 264 bytes; the switch types: 0x25, 132), None without a whole answer.
fn jl_ask_table(d: &Device, wire: u8, ask: u8, len: usize) -> Option<Vec<u8>> {
    let mut pkt = [0u8; 64];
    pkt[..6].copy_from_slice(&[1, wire, ask, 0, 0, 1]);
    while d.read_report(0).ok()?.is_some() {}
    d.write_report(&pkt).ok()?;
    let mut t = vec![0u8; len];
    let n_all = len.div_ceil(0x3a);
    let mut got = 0u32;
    for _ in 0..3 * n_all {
        let Some(r) = d.read_report(300).ok()? else { break };
        if r.len() < 6 || r[1] != wire || r[2] != ask || r[4] as usize >= n_all {
            continue;
        }
        let n = r[4] as usize;
        let k = (len - n * 0x3a).min(0x3a);
        t[n * 0x3a..n * 0x3a + k].copy_from_slice(r.get(6..6 + k)?);
        got |= 1 << n;
        if got == (1 << n_all) - 1 {
            return Some(t);
        }
    }
    None
}

/// Key `k`'s switch type as set here (0 = not set).
pub fn jl_axial(kb: &Kbd, c: &KbConfig, k: usize) -> Option<u8> {
    let m = kb.keys.get(k)?.matrix as usize;
    c.perf.get(JL_AX + m).copied().filter(|_| c.perf.len() == JL_PERF && m < JL_ROWS * JL_COLS)
}

pub fn jl_set_axial(kb: &Kbd, c: &mut KbConfig, k: usize, ty: u8) {
    if let Some(m) = kb.keys.get(k).map(|k| k.matrix as usize).filter(|&m| m < JL_ROWS * JL_COLS && c.perf.len() == JL_PERF) {
        c.perf[JL_AX + m] = ty;
    }
}

/// The switch-type table's three packets once a type was set here, over `current` as the
/// keyboard answered it (type 1, the driver's start, without one).
pub fn jl_axial_packets(c: &KbConfig, current: Option<&[u8]>) -> Vec<[u8; 64]> {
    if c.perf.len() != JL_PERF || c.perf[JL_AX..JL_SNAP].iter().all(|&b| b == 0) {
        return Vec::new();
    }
    let mut t = current.filter(|t| t.len() == JL_ROWS * JL_COLS).map_or_else(|| vec![1u8; JL_ROWS * JL_COLS], |t| t.to_vec());
    for (i, &v) in c.perf[JL_AX..JL_SNAP].iter().enumerate() {
        if v > 0 {
            t[i] = v;
        }
    }
    t.chunks(0x3a)
        .enumerate()
        .map(|(n, d)| {
            let mut p = [0u8; 64];
            p[..6].copy_from_slice(&[1, 0x25, 1, 0, n as u8, d.len() as u8]);
            p[6..6 + d.len()].copy_from_slice(d);
            p
        })
        .collect()
}

/// The dead-zone table's five packets once a dead zone was set here: the table `current` (as the
/// keyboard answered it; zeros, the driver's start, without one) with the keys set here laid over.
pub fn jl_dz_packets(c: &KbConfig, current: Option<&[u8]>) -> Vec<[u8; 64]> {
    if c.perf.len() != JL_PERF || c.perf[JL_DZ..JL_AX].iter().all(|&b| b == 0) {
        return Vec::new();
    }
    let mut t = current.filter(|t| t.len() == 2 * JL_ROWS * JL_COLS).map_or_else(|| vec![0u8; 2 * JL_ROWS * JL_COLS], |t| t.to_vec());
    for (i, &v) in c.perf[JL_DZ..JL_AX].iter().enumerate() {
        if v > 0 {
            t[i] = v - 1;
        }
    }
    t.chunks(0x3a)
        .enumerate()
        .map(|(n, d)| {
            let mut p = [0u8; 64];
            p[..6].copy_from_slice(&[1, 0x26, 1, 0, n as u8, d.len() as u8]);
            p[6..6 + d.len()].copy_from_slice(d);
            p
        })
        .collect()
}

/// The SnapTap pairs set here: (mode, key, key) by the keys' index in the layout.
pub fn jl_snap_pairs(kb: &Kbd, c: &KbConfig) -> Vec<(u8, usize, usize)> {
    if c.perf.len() != JL_PERF {
        return Vec::new();
    }
    let at = |dec: u8| kb.keys.iter().position(|k| jl_dec(k.default) == dec);
    c.perf[JL_SNAP + 2..JL_ADV]
        .chunks(4)
        .filter(|e| e[0] == 1)
        .filter_map(|e| Some((e[1], at(e[2])?, at(e[3])?)))
        .collect()
}

/// Pairs keys `a` and `b` with `mode`, or with `None` unpairs them; a key is in one pair at most.
pub fn jl_snap_set(kb: &Kbd, c: &mut KbConfig, a: usize, b: usize, mode: Option<u8>) {
    if c.perf.len() != JL_PERF || a == b {
        return;
    }
    let (Some(da), Some(db)) = (kb.keys.get(a).map(|k| jl_dec(k.default)), kb.keys.get(b).map(|k| jl_dec(k.default))) else { return };
    let mut pairs: Vec<[u8; 4]> = c.perf[JL_SNAP + 2..JL_ADV]
        .chunks(4)
        .filter(|e| e[0] == 1 && ![e[2], e[3]].iter().any(|d| *d == da || *d == db))
        .map(|e| [e[0], e[1], e[2], e[3]])
        .collect();
    if let Some(m) = mode {
        pairs.push([1, m.min(JL_SNAP_MODES - 1), da, db]);
    }
    pairs.truncate(JL_SNAP_PAIRS);
    c.perf[JL_SNAP + 2..JL_ADV].fill(0);
    for (i, e) in pairs.iter().enumerate() {
        c.perf[JL_SNAP + 2 + 4 * i..JL_SNAP + 6 + 4 * i].copy_from_slice(e);
    }
    c.perf[JL_SNAP] = 1;
}

pub fn jl_snap_clear(c: &mut KbConfig) {
    if c.perf.len() == JL_PERF {
        c.perf[JL_SNAP + 2..JL_ADV].fill(0);
        c.perf[JL_SNAP] = 1;
    }
}

/// SnapTap on / off as set here, None when never set.
pub fn jl_snap_on(c: &KbConfig) -> Option<bool> {
    (c.perf.len() == JL_PERF && c.perf[JL_SNAP + 1] != 0).then(|| c.perf[JL_SNAP + 1] & !JL_SEND == 2)
}

pub fn jl_set_snap_on(c: &mut KbConfig, on: bool) {
    if c.perf.len() == JL_PERF {
        c.perf[JL_SNAP + 1] = (on as u8 + 1) | JL_SEND;
    }
}

/// The SnapTap packets: its two pairs packets once pairs were set here, then on / off if to be sent.
pub fn jl_snap_packets(c: &KbConfig) -> Vec<[u8; 64]> {
    if c.perf.len() != JL_PERF {
        return Vec::new();
    }
    let mut out = Vec::new();
    if c.perf[JL_SNAP] != 0 {
        for (n, d) in c.perf[JL_SNAP + 2..JL_ADV].chunks(0x28).enumerate() {
            let mut p = [0u8; 64];
            p[..6].copy_from_slice(&[1, 0x24, 0, 0, n as u8, 0x28]);
            p[6..6 + d.len()].copy_from_slice(d);
            out.push(p);
        }
    }
    if c.perf[JL_SNAP + 1] & JL_SEND != 0 {
        let mut p = [0u8; 64];
        p[..7].copy_from_slice(&[1, 0x24, 3, 0, 0, 1, (c.perf[JL_SNAP + 1] & !JL_SEND) - 1]);
        out.push(p);
    }
    out
}

/// The calibration (FUN_0049d160), sent at once, not on Apply. Every key: `01 21 00 00 00 18 08
/// 00` starts it, each key is then pressed to the bottom, `.. 08 01` ends it. Some keys (`all`
/// false, the driver's "Keys calibration"): `.. 0f` starts it, the keys to calibrate are pressed
/// to the bottom, `.. 10` ends it.
pub fn jl_calibrate(d: &Device, all: bool, start: bool) -> std::io::Result<()> {
    d.write_report(&jl_calibrate_packet(all, start))
}

fn jl_calibrate_packet(all: bool, start: bool) -> [u8; 64] {
    let mut p = [0u8; 64];
    p[..6].copy_from_slice(&[1, 0x21, 0, 0, 0, 0x18]);
    (p[6], p[7]) = match (all, start) {
        (true, _) => (8, !start as u8),
        (false, true) => (0x0f, 0),
        (false, false) => (0x10, 0),
    };
    p
}

/// A report rate chosen and not sent yet.
pub fn jl_rate_pending(c: &KbConfig) -> bool {
    c.perf.len() == JL_PERF && c.perf[JL_KBD] & JL_SEND != 0
}

/// `c` once its packets went out: nothing left to send.
pub fn jl_sent(c: &mut KbConfig) {
    if c.perf.len() == JL_PERF {
        c.perf[JL_KBD] &= !JL_SEND;
        c.perf[JL_KBD + 1] &= !JL_SEND;
        c.perf[JL_SNAP + 1] &= !JL_SEND;
    }
}

/// Key `k`'s switch settings, on a keyboard that has them (K729RGB-M, Jieli).
pub fn key_perf(kb: &Kbd, c: &KbConfig, k: usize) -> Option<Perf> {
    if c.perf.len() == JL_PERF && kb.jl_he() { jl_perf(kb, c, k) } else { mg_perf(kb, c, k) }
}

pub fn set_key_perf(kb: &Kbd, c: &mut KbConfig, k: usize, p: Perf) {
    if c.perf.len() == JL_PERF && kb.jl_he() { jl_set_perf(kb, c, k, p) } else { mg_set_perf(kb, c, k, p) }
}

/// The range of a switch setting (0 trigger travel, 1 / 2 rapid-trigger press / release) and
/// the size of one of its units in 0.01 mm: the K729RGB-M's 0.01 mm up to 3.40 mm, a Jieli
/// keyboard's steps as its sliders take them (FUN_00512260: trigger from the least, rapid
/// trigger up to half the travel).
pub fn perf_range(kb: &Kbd, field: usize) -> (u16, u16, u16) {
    if !kb.jl_he() {
        return (1, 340, 1);
    }
    let t = jl_travel(kb);
    if field == 0 { ((t.min as u16).max(1), t.steps.max(1), t.unit as u16) } else { (1, (t.steps / 2).max(1), t.unit as u16) }
}

/// The step a level is sent as: past the table, its last (a keyboard reporting fewer).
fn step(t: &[u8], i: u8) -> u8 {
    t.get(i as usize).or(t.last()).copied().unwrap_or(0)
}

/// The keyboard lighting packet of the active mode (FUN_004e3af0, wire command 7). Brightness
/// and speed are the slider positions (`Kbd::steps`); colourful only for the animated modes
/// (Static sends 0).
pub fn jl_light(kb: &Kbd, c: &KbConfig, palettes: &[[u32; COLORS]], ms: u16) -> Option<[u8; 64]> {
    let i = c.mode(kb);
    let m = kb.leds.get(i)?;
    let l = c.light(kb, i);
    let (bright, speed) = kb.steps(false);
    let mut p = [0u8; 64];
    p[..6].copy_from_slice(&[1, 7, 0, 0, 0, 0x0e]);
    let rgb = palettes.get(i).map_or(DEFAULT_PALETTE, |p| *p)[(l.color as usize).min(COLORS - 1)];
    let colourful = (l.color as usize >= COLORS && m.random) as u8;
    p[6..17].copy_from_slice(&[
        // LedOpt.hw = ledType + 1 (gen_jieli.py)
        m.hw.saturating_sub(1),
        step(bright, l.bright),
        step(speed, l.speed),
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
        0,
        0,
        1,
        0,
        colourful,
    ]);
    p[62..].copy_from_slice(&ms.to_be_bytes());
    Some(p)
}

/// The per-key colours (FUN_004e1cd0 -> FUN_004e2380, app command 8 = wire 9): the 6 x 22 key
/// table's positions in order, R G B each, 18 a packet `01 09 SLOT 00 N LEN`, the eighth with the
/// last 6. SLOT is the driver's custom scheme (0-4, its XML customLed index); this sends 0.
pub fn jl_custom(c: &KbConfig) -> Vec<[u8; 64]> {
    let rgb: Vec<u8> = (0..JL_ROWS * JL_COLS)
        .flat_map(|i| {
            let v = c.colours.get(i).copied().filter(|&v| v != u32::MAX).unwrap_or(0);
            [(v >> 16) as u8, (v >> 8) as u8, v as u8]
        })
        .collect();
    rgb.chunks(18 * 3)
        .enumerate()
        .map(|(n, d)| {
            let mut p = [0u8; 64];
            p[..6].copy_from_slice(&[1, 9, 0, 0, n as u8, d.len() as u8]);
            p[6..6 + d.len()].copy_from_slice(d);
            p
        })
        .collect()
}

/// The Jieli layouts with a side strip (their KeyInfo has an EveryKeyInfo_Row00).
const JL_SIDE: [&str; 2] = ["7259DUSXYXRECPHERGB", "7554KUSHEXYXHJARGB"];
pub const JL_SIDE_LEN: usize = 4;
/// The side strip's modes as the driver lists them (FUN_004e5db0): ledType, name.
pub const JL_SIDE_MODES: [(u8, &str); 6] = [(0, "Static"), (4, "Neon"), (1, "Breath"), (2, "Wave"), (3, "Collision"), (5, "Close")];

/// The side strip's lighting packet (FUN_004e3e50, app command 7 = wire 8): the keyboard's with
/// LEN 0x0d, colourful forced off for Static. None until the side was set.
pub fn jl_side_light(kb: &Kbd, c: &KbConfig, ms: u16) -> Option<[u8; 64]> {
    let (m, l) = c.jl_side(kb)?;
    let t = JL_SIDE_MODES.get(m)?.0;
    let (bright, speed) = kb.steps(true);
    let rgb = DEFAULT_PALETTE[(l.color as usize).min(COLORS - 1)];
    let mut p = [0u8; 64];
    p[..6].copy_from_slice(&[1, 8, 0, 0, 0, 0x0d]);
    p[6..17].copy_from_slice(&[
        t,
        step(bright, l.bright),
        step(speed, l.speed),
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
        0,
        0,
        1,
        0,
        (l.color as usize >= COLORS && t != 0) as u8,
    ]);
    p[62..].copy_from_slice(&ms.to_be_bytes());
    Some(p)
}

/// Everything an xyui keyboard is sent on Apply: the lighting of the active mode, then the
/// 10 key slots (changed keys first, the rest emptied).
/// Shinetek: the colour radio (1-based) as FUN_00420520 sends it in modes 0 and 4.
fn st_colour(mode: u8, c: u8) -> u8 {
    let map: &[(u8, u8)] = match mode {
        0 => &[(1, 7), (3, 4)],
        4 => &[(1, 7), (2, 4), (3, 2), (4, 1), (6, 3), (7, 6)],
        _ => &[],
    };
    map.iter().find(|m| m.0 == c).map_or(c, |m| m.1)
}

// ------------------------------------------------------------------ Jieli key table and macros
//
// FUN_004a0120, the app's Apply. The key table is 6 rows of 22 entries (`Key::matrix` = row * 22 +
// column, from EveryKeyInfo_Row01..06 of the KeyInfo layout), four bytes each (`jl_code`), sent
// twice: the base layer (byte 2 of the packets 0) and the Fn layer (2), which this app sends as the
// driver does with nothing bound on it, every key its own Dec. App command 0x17, 0x18 on the wire
// (witmodSdk adds one to every command): `01 18 LAYER 00 N LEN` and fourteen entries a packet (LEN
// 0x38, the last packet the rest), with no answer waited for (FUN_004b1170).
//
// A key bound to a macro is [10 Dec slot 00], the slots numbered from 0 in the order of the table,
// and its macro goes out (FUN_004b19d0) the moment its entry is made: app command 0x18, `01 19 SLOT
// 00 N LEN` in five packets of a 0x100 block, an 8-byte header [00 mode-1 00 events*4 00 repeat 00 00]
// (modes 1 once, 2 `repeat` times, 3 until pressed again, 4 while held) and 62 events of four bytes:
// code (HID usage, or the mouse button 1 left 2 right 4 middle), type (pressed << 4 | mouse), the
// wait after it (FUN_004b26f0 waits for the answer to each packet, 100 ms, up to four sends).
// Then, 400 ms on, every slot left up to the tenth is emptied the same way. The driver goes on to
// empty the advanced keys and write SnapTap (magnetic keyboards), and so does this app: the
// advanced keys go out after the macros, the unused slots emptied (`jl_adv_packet`), then SnapTap
// (`jl_snap_packets`).

const JL_ROWS: usize = 6;
const JL_COLS: usize = 22;
pub const JL_MACRO_SLOTS: usize = 10;
const JL_MACRO_DATA: usize = 0xf8;
/// Events a macro block holds.
pub const JL_MACRO_EVENTS: usize = JL_MACRO_DATA / 4;

/// One step of a Jieli Apply.
#[derive(Clone, Debug, PartialEq)]
pub enum JlStep {
    /// a packet sent as it is
    Send([u8; 64]),
    /// a packet whose answer is waited for (FUN_004b26f0)
    Ack([u8; 64]),
    Sleep(u64),
}

/// A wait as the driver writes it (FUN_004b19d0): under 0x100 as it is, otherwise its decimal
/// digits read as hex, the first one or two then the last two (300 ms is `03 00`).
fn jl_delay(ms: u32) -> [u8; 2] {
    let ms = ms.min(9999);
    if ms < 0x100 {
        return [0, ms as u8];
    }
    let t = ms.to_string();
    let hex = |s: &str| u8::from_str_radix(s, 16).unwrap_or(0);
    [hex(&t[..t.len() - 2]), hex(&t[t.len() - 2..])]
}

/// The window's macro as the driver's events: a delay goes with the event before it.
pub fn jl_macro_events(m: &crate::model::Macro) -> Option<Vec<[u8; 4]>> {
    use crate::model::Action;
    const BUTTONS: [(&str, u8); 3] = [("Mouse Left", 1), ("Mouse Right", 2), ("Mouse Middle", 4)];
    let mut v: Vec<(u8, u8, u32)> = Vec::new();
    for s in &m.steps {
        let down = match s.action {
            Action::Delay => {
                v.last_mut()?.2 += s.ms;
                continue;
            }
            Action::Down => 0x10,
            Action::Up => 0,
        };
        v.push(match BUTTONS.iter().find(|b| b.0 == s.key) {
            Some(&(_, bit)) => (bit, down | 1, 0),
            None => (crate::device::key_usage(&s.key)?, down, 0),
        });
    }
    (!v.is_empty() && v.len() <= JL_MACRO_EVENTS).then(|| {
        v.iter()
            .map(|&(c, t, ms)| {
                let [h, l] = jl_delay(ms);
                [c, t, h, l]
            })
            .collect()
    })
}

/// The five packets of macro slot `slot`: `m`, or emptied with none.
pub fn jl_macro_packets(slot: u8, m: Option<&crate::model::Macro>) -> Option<Vec<[u8; 64]>> {
    use crate::model::PlayMode;
    let mut b = [0u8; 8 + JL_MACRO_DATA];
    if let Some(m) = m {
        let ev = jl_macro_events(m)?;
        let (mode, repeat) = match m.mode {
            PlayMode::Loop if m.loops > 1 => (2, m.loops.min(255) as u8),
            PlayMode::Loop => (1, 1),
            PlayMode::Toggle => (3, 1),
            PlayMode::WhileHeld => (4, 1),
        };
        b[..8].copy_from_slice(&[0, mode - 1, 0, (ev.len() * 4) as u8, 0, repeat, 0, 0]);
        for (i, e) in ev.iter().enumerate() {
            b[8 + 4 * i..12 + 4 * i].copy_from_slice(e);
        }
    }
    // packet 0 the header and the first 0x32 event bytes, 1-3 0x3a each, 4 the last 0x18; an
    // emptied slot is all zeros, its lengths the same
    let parts = [(0, 0x3a), (0x3a, 0x3a), (0x74, 0x3a), (0xae, 0x3a), (0xe8, 0x18)];
    Some(
        parts
            .iter()
            .enumerate()
            .map(|(n, &(at, len))| {
                let mut p = [0u8; 64];
                p[..6].copy_from_slice(&[1, 0x19, slot, 0, n as u8, len as u8]);
                if m.is_some() {
                    p[6..6 + len].copy_from_slice(&b[at..at + len]);
                }
                p
            })
            .collect(),
    )
}

/// The entry of table position `pos` with nothing bound on it (FUN_004a0120): the key's default,
/// or, off the layout, zeros (but the knob of the K714 / K721 family, positions 0x10-0x15).
fn jl_unbound(kb: &Kbd, pos: usize) -> u32 {
    if let Some(k) = kb.keys.iter().find(|k| k.matrix as usize == pos) {
        return k.default;
    }
    let knob = ["7272USXYXNCYHERGB", "7272USXYXNHJHERGB", "7272USZAXNHJHERGB", "7502USHEXYXREHJARGB"];
    let fixed = [0x1207, 0x1107, 0x1007, 0x0202, 0x0103, 0x0003];
    match kb.jl {
        Some(names) if names.iter().any(|n| knob.contains(n)) && (0x10..0x16).contains(&pos) => fixed[pos - 0x10],
        _ => 0,
    }
}

/// The key's Dec (capped at 0xff) back from its default entry, as a macro entry carries it.
fn jl_dec(unbound: u32) -> u8 {
    match unbound.to_le_bytes() {
        [7, 0x12, ..] => 0x7f,
        [7, 0x11, ..] => 0x81,
        [7, 0x10, ..] => 0x80,
        [7, 0x32, ..] => 0xd7,
        // the Fn key, Dec -10
        [1, ..] => 0xf6,
        [_, d, ..] => d,
    }
}

/// Everything an Apply sends a Jieli keyboard after its lighting, in the driver's order.
pub fn jl_tables(kb: &Kbd, c: &KbConfig) -> std::io::Result<Vec<JlStep>> {
    let mut steps = Vec::new();
    let mut slot = 0u8;
    let mut adv_slot = 0u8;
    for (layer, base) in [(0u8, true), (2, false)] {
        let mut data = Vec::new();
        let mut n = 0u8;
        for pos in 0..JL_ROWS * JL_COLS {
            let unbound = jl_unbound(kb, pos);
            let key = kb.keys.iter().find(|k| k.matrix as usize == pos);
            let code = match key.map(|k| c.matrix[k.matrix as usize]) {
                Some(v) if base && v != u32::MAX => v,
                _ => unbound,
            };
            let adv = jl_adv_at(c, pos).filter(|_| base && key.is_some());
            let e = match (adv, macro_index(code).filter(|_| key.is_some())) {
                (Some(a), _) => {
                    if adv_slot as usize >= JL_ADV_SLOTS {
                        return Err(std::io::Error::other(format!("more keys have an advanced function than the keyboard's {JL_ADV_SLOTS} slots")));
                    }
                    steps.push(JlStep::Send(jl_adv_packet(adv_slot, &a.bytes())));
                    adv_slot += 1;
                    [0x17, adv_slot - 1, 0, 0]
                }
                (None, Some(i)) => {
                    let m = c.macros.get(i as usize).ok_or_else(|| std::io::Error::other("a key plays a macro the profile does not hold"))?;
                    if slot as usize >= JL_MACRO_SLOTS {
                        return Err(std::io::Error::other(format!("more keys play a macro than the keyboard's {JL_MACRO_SLOTS} macro slots")));
                    }
                    let p = jl_macro_packets(slot, Some(m)).ok_or_else(|| std::io::Error::other(format!("the macro \"{}\" can not be sent to this keyboard", m.name)))?;
                    steps.extend(p.into_iter().map(JlStep::Ack));
                    let dec = jl_dec(unbound);
                    slot += 1;
                    [0x10, dec, slot - 1, 0]
                }
                (None, None) => code.to_le_bytes(),
            };
            data.extend_from_slice(&e);
            if data.len() == 0x38 || pos == JL_ROWS * JL_COLS - 1 {
                let mut p = [0u8; 64];
                p[..6].copy_from_slice(&[1, 0x18, layer, 0, n, data.len() as u8]);
                p[6..6 + data.len()].copy_from_slice(&data);
                steps.push(JlStep::Send(p));
                data.clear();
                n += 1;
            }
        }
    }
    steps.push(JlStep::Sleep(400));
    for s in slot..JL_MACRO_SLOTS as u8 {
        steps.extend(jl_macro_packets(s, None).into_iter().flatten().map(JlStep::Ack));
    }
    // the advanced-key slots left, once any was set here
    if c.perf.len() == JL_PERF && c.perf[JL_PERF - 1] != 0 {
        steps.extend((adv_slot..JL_ADV_SLOTS as u8).map(|s| JlStep::Send(jl_adv_packet(s, &[0; JL_ADV_LEN]))));
    }
    Ok(steps)
}

fn jl_write_tables(d: &Device, kb: &Kbd, c: &KbConfig) -> std::io::Result<()> {
    for st in jl_tables(kb, c)? {
        match st {
            JlStep::Send(p) => {
                d.write_report(&p)?;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            JlStep::Ack(p) => {
                'send: for _ in 0..4 {
                    while d.read_report(0)?.is_some() {}
                    d.write_report(&p)?;
                    let until = std::time::Instant::now() + std::time::Duration::from_millis(100);
                    while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
                        match d.read_report(left.as_millis().max(1) as i32)? {
                            Some(r) if r.len() > 1 && r[1] == p[1] => break 'send,
                            Some(_) => continue,
                            None => break,
                        }
                    }
                }
            }
            JlStep::Sleep(ms) => std::thread::sleep(std::time::Duration::from_millis(ms)),
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ xyui keyboard macros
//
// Twelve macro slots beside the ten simple ones (FUN_0040dfb0, the driver's Apply): `07 fb 01`
// and four GET feature 7 give 28 bytes, [1..=12] the key in each macro slot (0 = free). The
// driver empties every slot in use, then gives each key bound to a macro a slot of its own,
// numbered from 1 (FUN_0040e580): a block of 28 x 6 bytes, `01 SLOT KEY PLAY_TIMES` and two
// bytes an event (FUN_0040e7c0: HID usage, FUN_00422000(released, delay ms), the xyui mouse
// codec to the byte), sent as `07 f1 b0..b5` then 27 x `07 00 b..`. An emptied slot is the same
// with only `01 SLOT` in the block.

pub const XY_MACRO_SLOTS: usize = 12;
const XY_MACRO_BLOCK: usize = 28 * 6;
/// Events a block holds.
pub const XY_MACRO_EVENTS: usize = (XY_MACRO_BLOCK - 4) / 2;

/// The block of `slot` (1-based) playing `m` on `key`, or emptied with no macro.
pub fn xy_macro_block(slot: u8, key: u8, m: Option<&crate::model::Macro>) -> Option<[u8; XY_MACRO_BLOCK]> {
    let mut b = [0u8; XY_MACRO_BLOCK];
    b[..2].copy_from_slice(&[1, slot]);
    if let Some(m) = m {
        // the play count is the only mode the slot has
        if m.mode != crate::model::PlayMode::Loop {
            return None;
        }
        let ev = crate::xy::events(m, XY_MACRO_EVENTS)?;
        b[2..4].copy_from_slice(&[key, m.loops.clamp(1, 99) as u8]);
        for (j, &(u, up, ms)) in ev.iter().enumerate() {
            b[4 + 2 * j] = u;
            b[5 + 2 * j] = crate::xy::delay_byte(up, ms.min(i32::MAX as u32) as i32);
        }
    }
    Some(b)
}

/// A block as the feature reports that carry it.
pub fn xy_macro_reports(b: &[u8; XY_MACRO_BLOCK]) -> Vec<[u8; 8]> {
    b.chunks(6)
        .enumerate()
        .map(|(i, c)| {
            let mut p = [7, if i == 0 { 0xf1 } else { 0 }, 0, 0, 0, 0, 0, 0];
            p[2..].copy_from_slice(c);
            p
        })
        .collect()
}

/// The keys bound to a macro, in the order of the layout, with theirs.
pub fn xy_macro_keys<'a>(kb: &Kbd, c: &'a KbConfig) -> std::io::Result<Vec<(u8, &'a crate::model::Macro)>> {
    let mut v = Vec::new();
    for k in kb.keys {
        let Some(i) = macro_index(c.matrix[k.matrix as usize]) else { continue };
        let m = c.macros.get(i as usize).ok_or_else(|| std::io::Error::other("a key plays a macro the profile does not hold"))?;
        v.push((k.matrix as u8, m));
    }
    if v.len() > XY_MACRO_SLOTS {
        return Err(std::io::Error::other(format!("{} keys play a macro, the keyboard has {XY_MACRO_SLOTS} macro slots", v.len())));
    }
    Ok(v)
}

/// The driver's Apply for the macro slots: empty the ones in use, then fill one per macro key.
fn xy_macros(d: &Device, kb: &Kbd, c: &KbConfig) -> std::io::Result<()> {
    let keys = xy_macro_keys(kb, c)?;
    let mut fill = Vec::new();
    for (n, &(key, m)) in keys.iter().enumerate() {
        fill.push(xy_macro_block(n as u8 + 1, key, Some(m)).ok_or_else(|| {
            std::io::Error::other(format!("macro \"{}\" plays only N times here, with up to {XY_MACRO_EVENTS} key events", m.name))
        })?);
    }
    let used = match xy_macro_slots(d) {
        Ok(u) => u,
        // a keyboard that does not answer has nothing the app put there
        Err(_) if keys.is_empty() => return Ok(()),
        Err(e) => return Err(e),
    };
    let empty = (1..=XY_MACRO_SLOTS as u8).filter(|&s| used[s as usize - 1] != 0).filter_map(|s| xy_macro_block(s, 0, None));
    for b in empty.collect::<Vec<_>>().iter().chain(&fill) {
        for p in xy_macro_reports(b) {
            d.set_feature(&p, p.len())?;
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
    }
    Ok(())
}

/// The key in each macro slot (FUN_0043e750: `07 fb 01`, then four GET feature 7 of 7 bytes).
fn xy_macro_slots(d: &Device) -> std::io::Result<[u8; XY_MACRO_SLOTS]> {
    d.set_feature(&[7, 0xfb, 1, 0, 0, 0, 0, 0], 8)?;
    let mut st = Vec::with_capacity(28);
    for _ in 0..4 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        let r = d.get_feature(7, 8)?;
        st.extend_from_slice(r.get(1..8).ok_or_else(|| std::io::Error::other("short answer to 07 fb"))?);
    }
    let mut used = [0u8; XY_MACRO_SLOTS];
    used.copy_from_slice(&st[1..=XY_MACRO_SLOTS]);
    Ok(used)
}

pub fn xy_packets(kb: &Kbd, c: &KbConfig, palettes: &[[u32; COLORS]]) -> Vec<[u8; 8]> {
    let mut out = Vec::new();
    let i = c.mode(kb);
    if let Some(m) = kb.leds.get(i) {
        let l = c.light(kb, i);
        let speed = kb.speed.get(l.speed as usize).copied().unwrap_or(0);
        let bright = kb.light.get(l.bright as usize).copied().unwrap_or(0);
        if kb.st {
            // FUN_00420520: `07 f7 MODE COLOUR DIRECTION SPEED BRIGHT 0` (struct at 0x47c + 5 * mode)
            out.push([7, 0xf7, m.hw.saturating_sub(1), st_colour(m.hw.saturating_sub(1), (l.color as usize).min(COLORS - 1) as u8 + 1), 1, speed, bright, 0]);
        } else {
        // FUN_0040ecc0: `07 f7 MODE-1 colorindex direction speed-1 bright-1 combo`. The colorindex
        // is the place of the button picked in the mode's row (`XyLight`), else the record's 0;
        // the direction stays the record's 0
        let plain = kb.xy_light.is_some_and(|x| x.plain);
        let colour = match kb.xy_light {
            Some(_) => kb.xy_row(i).map_or(0, |_| l.color.min(7)),
            // no build to read the rows from (K525-RGB): the buttons in COLOUR order
            None => if l.color as usize >= COLORS { kb.random } else { l.color },
        };
        if m.hw == 8 && !plain {
            out.push([7, 0xf7, 0, 0, 0, 0, 0, 0]);
        }
        let mut p = [7, 0xf7, m.hw.saturating_sub(1), colour, 0, speed, bright, 0];
        if m.hw == 4 && (m.rgb || kb.xy_light.is_some()) {
            // every mode 4 carries color_value, low byte (red) first, in [4] [5] [7], brightness
            // staying in [6]: the RGB sliders' colour (attribute 0x10), else the record's 0xff
            let rgb = if m.rgb { palettes.get(i).map_or(XY_PALETTE, |p| *p)[(l.color as usize).min(COLORS - 1)] } else { 0xff0000 };
            (p[4], p[5], p[7]) = ((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
        }
        if m.hw == 9 && !plain {
            // the S155 builds send this mode's speed as stored (1-based)
            p[5] = speed + 1;
        }
        out.push(p);
        }
    }
    let changed: Vec<(u8, u8)> = kb
        .keys
        .iter()
        .filter_map(|k| {
            let v = c.matrix[k.matrix as usize];
            (v != k.default && v <= 0xff && macro_index(v).is_none()).then_some((k.matrix, v as u8))
        })
        .take(10)
        .collect();
    for slot in 0..10 {
        let (key, value) = changed.get(slot).copied().unwrap_or((0, 0));
        out.push([7, 0xfa, 1, slot as u8 + 1, key, 1, value, 1]);
    }
    out
}

#[cfg(test)]
mod tests {

    /// Every function the app can put on a key, through all six of the encodings the
    /// keyboards use, back to the same function.
    ///
    /// 215 products speak this protocol, more than half the registry, and `Kbd::code` picks
    /// between six encodings by the product's flags. Only the default one had been exercised.
    /// A key that encodes to the wrong code puts the wrong function in the keyboard: it
    /// obeys, and what it was told is wrong.
    ///
    /// The domain is what the app can actually produce, not every bit pattern:
    ///
    /// - usages `usage_key` names, because the assign dialog captures a key by name and a
    ///   usage with no name can never reach an encoder. Sweeping all 256 reports a collision
    ///   in `byk`, where `Fn` is `0xb00000` and usage 0xb0 encodes to the same thing, but
    ///   nothing names 0xb0 so no one can ask for it.
    /// - modifiers only as the combo builder makes them (CTRL 1, SHIFT 2, ALT 4, WIN 8), and
    ///   only for the encodings whose `Kbd::combos()` is true. `xy` and `hs` are offered no
    ///   combo at all, and `xy` does drop a modifier given one anyway.
    #[test]
    fn every_function_reads_back_through_all_six_encodings() {
        let pairs: [(&str, fn(&KFunc) -> u32, fn(u32) -> KFunc, bool); 6] = [
            ("default", |f| f.encode(), KFunc::decode, true),
            ("byk", byk_code, byk_func, true),
            ("xy", xy_code, xy_func, false),
            ("via", via_code, via_func, true),
            ("hs", hs_code, hs_func, false),
            ("du", du_code, du_func, true),
        ];
        for (name, enc, dec, combos) in pairs {
            let mut n = 0;
            let trip = |f: KFunc, n: &mut i32| {
                let c = enc(&f);
                // u32::MAX is the encoders' "this product cannot do that"
                if c == u32::MAX {
                    return;
                }
                assert_eq!(dec(c), f, "{name}: {f:?} wrote {c:#010x}");
                *n += 1;
            };
            for usage in 1..=0xffu8 {
                if crate::device::key_usage(&crate::device::usage_key(usage)) != Some(usage) {
                    continue;
                }
                for mods in 0..=if combos { 0x0f } else { 0 } {
                    trip(KFunc::Key { usage, mods }, &mut n);
                }
            }
            for m in 0..=4u8 {
                trip(KFunc::Mouse(m), &mut n);
            }
            for &(u, _) in MEDIA.iter() {
                trip(KFunc::Media(u), &mut n);
            }
            trip(KFunc::Fn, &mut n);
            trip(KFunc::Disabled, &mut n);
            assert!(n >= 100, "{name} only round-tripped {n} functions, a table must have shrunk");
        }
    }

    use super::*;

    /// Macros are numbered as the driver numbers them, in the order their keys come up, and a
    /// macro no key is bound to any more is dropped rather than written.
    #[test]
    fn macros_are_numbered_in_the_order_their_keys_come_up() {
        use crate::model::{Macro, PlayMode};
        let kb = crate::models::identify_kbds(0x258a, 0x010c, [3, 0, 0, 0, 1, 0x20])[0].kb.unwrap();
        let mut c = KbConfig::blank(kb);
        let (a, b, unused) = (Macro::new("a"), Macro::new("b"), Macro::new("unused"));
        let slot = |n: usize| kb.keys[n].matrix as usize;
        c.set_macro(slot(9), &a);
        c.set_macro(slot(3), &b);
        c.set_macro(slot(5), &unused);
        c.set_macro(slot(5), &a);
        let mut b2 = b.clone();
        b2.mode = PlayMode::Toggle;
        c.set_macro(slot(7), &b2);
        assert_eq!(c.macros.len(), 3);
        let current = KbConfig::blank(kb);
        let new = merged(kb, &current, &c);
        assert_eq!(new.macros.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(new.macros[0].mode, PlayMode::Toggle, "the last binding's copy of a macro is the one kept");
        assert_eq!(new.matrix[slot(3)], macro_code(0));
        assert_eq!(new.matrix[slot(7)], macro_code(0));
        assert_eq!(new.matrix[slot(5)], macro_code(1));
        assert_eq!(new.matrix[slot(9)], macro_code(1));
        assert_eq!(KFunc::decode(macro_code(1)), KFunc::Macro(1));
        assert_eq!(crate::g5::unentry(macro_code(1)), Some([3, 0, 0, 1]), "never sent as it is: g5_write_keys replaces it");
    }

    /// The families whose driver writes macros take them; the Shinetek keyboards (whose driver
    /// never does) turn them away, and the macro names survive the profile file.
    #[test]
    fn a_macro_binding_is_kept_by_name_and_refused_where_it_cannot_go() {
        let kb = crate::models::identify_kbds(0x258a, 0x010c, [3, 0, 0, 0, 1, 0x20])[0].kb.unwrap();
        assert_eq!(kb.code(&KFunc::Macro(2)), macro_code(2));
        for m in crate::models::MODELS {
            let Some(k) = m.kb else { continue };
            if k.st {
                assert_eq!(k.code(&KFunc::Macro(0)), u32::MAX, "{}", m.name);
            }
            if k.via.is_some() || k.xy && !k.st || k.hs.is_some() || k.byk || k.du {
                assert_eq!(k.func(k.code(&KFunc::Macro(3))), KFunc::Macro(3), "{}", m.name);
                assert!(k.takes_macros(), "{}: the write would refuse what the menu offers", m.name);
            }
        }
        let mut pr = KbProfile::blank(kb);
        pr.cfg.set_macro(kb.keys[4].matrix as usize, &crate::model::Macro::new("Burst, x3"));
        let dir = std::env::temp_dir().join(format!("dragonize-kbmacro-{}", std::process::id()));
        let f = dir.join("Keyboard.ini");
        pr.save(&f).unwrap();
        let back = KbProfile::load(&f, kb).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(back.cfg.macros.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Burst, x3"]);
        assert_eq!(back.cfg.matrix, pr.cfg.matrix);
    }

    /// A window holding nothing for a mode must not write anything into it.
    ///
    /// This is the bug twice over. In 1.1.3 choosing a light mode put out a HidServ keyboard,
    /// because the general block was built zeroed and only the mode just read was filled. In
    /// 1.1.27 applying one colour put out a CDevG5KB keyboard on every one of its twenty modes,
    /// for the same reason by another route: `merged` took the window's value for all of them
    /// and the window's value for a mode nobody looked at is zero.
    ///
    /// Zero is only safe where a product's brightness table does not start at zero. K686's
    /// does (`Light=0,1,2,3,4`), so it is the one to test with.
    #[test]
    fn merging_does_not_write_a_lighting_the_window_never_had() {
        let kb = crate::models::identify_kbds(0x258a, 0x010c, [3, 0, 0, 0, 1, 0x20])[0]
            .kb
            .expect("the product has a keyboard in the registry");
        assert_eq!(kb.light.first(), Some(&0), "this product's dimmest step is the raw value 0");

        // what the keyboard answered: every mode at full brightness
        let mut current = KbConfig::new(vec![0; kb.glen as usize], Vec::new());
        for i in 0..kb.leds.len() {
            current.set_light(kb, i, Light { color: 0, speed: 1, bright: kb.light.len() as u8 - 1 });
        }
        // what the window holds: nothing
        let want = KbConfig::new(vec![0; kb.glen as usize], vec![u32::MAX; MATRIX]);
        for i in 0..kb.leds.len() {
            assert!(!want.light_known(i), "mode {i} of a blank config holds nothing");
        }

        let new = merged(kb, &current, &want);
        for i in 0..kb.leds.len() {
            let (a, b) = (new.light(kb, i), current.light(kb, i));
            assert_eq!(
                (a.bright, a.speed, a.color),
                (b.bright, b.speed, b.color),
                "mode {i} was overwritten with what the window never had"
            );
        }
    }

    #[test]
    fn key_codes_match_the_driver_encoder() {
        // FUN_00489960: left button, Ctrl, consumer usages, plain key with modifiers
        assert_eq!(KFunc::Mouse(0).encode(), 0xf0000007);
        assert_eq!(KFunc::Mouse(2).encode(), 0xf2000007);
        assert_eq!(KFunc::Key { usage: 0xe0, mods: 0 }.encode(), 0xe0000006);
        assert_eq!(KFunc::Media(0x183).encode(), 0x83010004);
        assert_eq!(KFunc::Media(0xcd).encode(), 0xcd000004);
        // Ctrl+Z as the driver's "undo" (0x43 -> 0x1d010000)
        assert_eq!(KFunc::Key { usage: 0x1d, mods: 1 }.encode(), 0x1d010000);
        for c in [0xf0000007u32, 0xe0000006, 0x83010004, 0x1d010000, 0, 0x14000007, 0x10010] {
            assert_eq!(KFunc::decode(c).encode(), c, "{c:#x}");
        }
    }

    #[test]
    fn colour_table_layout() {
        static LEDS: [LedOpt; 2] = [
            LedOpt { hw: 1, name: "a", speed: true, light: true, color: true, random: true, rgb: false },
            LedOpt { hw: 2, name: "b", speed: true, light: true, color: true, random: true, rgb: false },
        ];
        let kb = Kbd { glen: 0x88, pro: 0xb6, key: 0xd4, rgb: 0xb8, led_off: 4, psd: [0; 6], keys: &[], leds: &LEDS,
            light: &[0, 1, 2, 3, 4], speed: &[0, 1, 2, 3, 4], rgbi: [2, 1, 0], random: 7, photo_w: 0, photo_h: 0, byk: false, xy: false, via: None, hs: None, jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        let t = rgb_table(&kb, &[DEFAULT_PALETTE; 2]);
        assert_eq!(t.len(), 63);
        assert!(t[..21].iter().all(|&b| b == 0));
        // RGBIndex 2,1,0: red's R byte goes to offset 2 of its triple
        assert_eq!(&t[21..24], &[0, 0, 0xff]);
        let mut c = KbConfig::new(vec![0; 0x88], vec![0; MATRIX]);
        c.set_mode(&kb, 1, None);
        c.set_light(&kb, 1, Light { color: COLORS as u8, speed: 2, bright: 4 });
        assert_eq!(c.mode(&kb), 1);
        assert_eq!(c.general[8 + 5], 2);
        assert_eq!(&c.general[8 + 0x18..8 + 0x1a], &[7, 0x24]);
        assert_eq!(c.light(&kb, 1), Light { color: COLORS as u8, speed: 2, bright: 4 });
    }

    /// A Jieli magnetic keyboard's switch settings go as the trigger page's Apply sends them
    /// (FUN_0049b3c0): one packet for the keys that share them, unset keys not at all.
    #[test]
    fn jl_perf_follows_the_driver() {
        let kb = crate::models::by_key("k701-rgb-m-k701w-rgb-m").unwrap().kb.unwrap();
        assert!(kb.jl_he());
        let mut c = KbConfig::blank(kb);
        assert_eq!(c.perf.len(), JL_PERF);
        assert!(jl_perf_packets(kb, &c).is_empty());
        // never given: half the (fallback) travel
        assert_eq!(jl_perf(kb, &c, 0), Some(Perf { mode: 0, actuation: 20, press: 1, release: 1 }));
        let rt = Perf { mode: 1, actuation: 0x123, press: 5, release: 8 };
        jl_set_perf(kb, &mut c, 0, rt);
        jl_set_perf(kb, &mut c, 1, rt);
        jl_set_perf(kb, &mut c, 2, Perf { mode: 0, actuation: 20, press: 3, release: 3 });
        assert_eq!(jl_perf(kb, &c, 1), Some(rt));
        let p = jl_perf_packets(kb, &c);
        assert_eq!(p.len(), 2);
        let mask = |ks: &[usize]| {
            let mut m = [0u8; JL_COLS];
            for &k in ks {
                let i = kb.keys[k].matrix as usize;
                m[i % JL_COLS] |= 1 << (i / JL_COLS);
            }
            m
        };
        assert_eq!(p[0][..7], [1, 0x21, 0, 0, 0, 0x18, 0x0d]);
        assert_eq!(p[0][7..29], mask(&[0, 1]));
        assert_eq!(p[0][29..37], [0x23, 0x23, 5, 8, 1, 1, 0, 0]);
        assert_eq!(p[1][6], 0);
        assert_eq!(p[1][7..29], mask(&[2]));
        assert_eq!(p[1][29..37], [20, 20, 3, 3, 0, 0, 0, 0]);
        assert!(p.iter().all(|p| p[37..].iter().all(|&b| b == 0)));
        // the dead zones: all 132 places, once one is set
        assert!(jl_dz_packets(&c, None).is_empty());
        jl_set_dead_zone(kb, &mut c, 1, 3, 12);
        assert_eq!(jl_dead_zone(kb, &c, 1), Some((3, 10)));
        // keys not set here keep what the keyboard answered
        let mut answered = vec![0u8; 264];
        answered[2 * kb.keys[2].matrix as usize] = 7;
        let kept = jl_dz_packets(&c, Some(&answered));
        let at2 = 2 * kb.keys[2].matrix as usize;
        assert_eq!(kept[at2 / 0x3a][6 + at2 % 0x3a], 7);
        let z = jl_dz_packets(&c, None);
        assert_eq!(z.iter().map(|p| p[..6].to_vec()).collect::<Vec<_>>(), (0..5u8).map(|n| vec![1, 0x26, 1, 0, n, if n == 4 { 0x20 } else { 0x3a }]).collect::<Vec<_>>());
        let at = 2 * kb.keys[1].matrix as usize;
        assert_eq!(z[at / 0x3a][6 + at % 0x3a..][..2], [3, 10]);
        assert_eq!(z.iter().map(|p| p[6..].iter().map(|&b| b as u32).sum::<u32>()).sum::<u32>(), 13);
        // SnapTap: nothing until set; two packets of ten pairs, keys by Dec; a key in one pair
        assert!(jl_snap_packets(&c).is_empty());
        let (q, w, e) = (1, 2, 3);
        jl_snap_set(kb, &mut c, q, w, Some(2));
        jl_snap_set(kb, &mut c, w, e, Some(9));
        assert_eq!(jl_snap_pairs(kb, &c), vec![(3, w, e)]);
        let sp = jl_snap_packets(&c);
        assert_eq!(sp.iter().map(|p| p[..6].to_vec()).collect::<Vec<_>>(), vec![vec![1, 0x24, 0, 0, 0, 0x28], vec![1, 0x24, 0, 0, 1, 0x28]]);
        assert_eq!(sp[0][6..10], [1, 3, jl_dec(kb.keys[w].default), jl_dec(kb.keys[e].default)]);
        assert!(sp[0][10..].iter().chain(&sp[1][6..]).all(|&b| b == 0));
        jl_set_snap_on(&mut c, true);
        assert_eq!(jl_snap_packets(&c)[2][..7], [1, 0x24, 3, 0, 0, 1, 1]);
        jl_sent(&mut c);
        assert_eq!(jl_snap_on(&c), Some(true));
        assert_eq!(jl_snap_packets(&c).len(), 2);
        jl_snap_set(kb, &mut c, e, w, None);
        assert!(jl_snap_pairs(kb, &c).is_empty());
        assert_eq!(jl_calibrate_packet(true, true)[..8], [1, 0x21, 0, 0, 0, 0x18, 8, 0]);
        assert_eq!(jl_calibrate_packet(false, true)[5..8], [0x18, 0x0f, 0]);
        assert_eq!(jl_calibrate_packet(false, false)[5..8], [0x18, 0x10, 0]);
        // every command this app sends, app command -> the byte the SDK writes
        for (app, wire) in [(6, 7), (7, 8), (8, 9), (0x17, 0x18), (0x18, 0x19), (0x29, 0x21), (0x2a, 0x22), (0x90, 0x24), (0x91, 0x25), (0x92, 0x26)] {
            assert_eq!(jl_wire(app), Some(wire), "app command {app:#x}");
        }
        assert_eq!((jl_wire(0x1c), jl_wire(0x25), jl_wire(0x8e), jl_wire(0x2d), jl_wire(0x96)), (Some(0x40), Some(0x49), Some(0x22), None, None));
        assert_eq!(jl_calibrate_packet(true, false)[6..8], [8, 1]);
        // advanced keys: a slot each in the table's order, [17 slot] in the base layer, the
        // slots left emptied
        let dks = JlAdv::Dks { points: [10, 30, 28, 12], keys: [kb.keys[3].default, 0, 0, 0], stages: [[1, 0, 2, 0], [0; 4], [0; 4], [0; 4]] };
        jl_set_adv(kb, &mut c, 2, Some(JlAdv::Mt { hold: kb.keys[4].default, tap: kb.keys[5].default, ms: 200 }));
        jl_set_adv(kb, &mut c, 1, Some(dks));
        assert_eq!(jl_adv(kb, &c, 1), Some(dks));
        let steps = jl_tables(kb, &c).unwrap();
        let sent: Vec<[u8; 64]> = steps.iter().filter_map(|s| match s { JlStep::Send(p) if p[1] == 0x22 => Some(*p), _ => None }).collect();
        assert_eq!(sent.len(), JL_ADV_SLOTS);
        let (m1, m2) = (kb.keys[1].matrix, kb.keys[2].matrix);
        let first = if m1 < m2 { 1 } else { 2 };
        let dks_slot = if first == 1 { 0 } else { 1 };
        assert_eq!(sent[dks_slot][..13], [1, 0x22, dks_slot as u8, 0, 0, 0x32, 1, 10, 30, 28, 12, 0, kb.keys[3].default.to_le_bytes()[1]]);
        assert_eq!(sent[dks_slot][15..19], [1, 0, 2, 0]);
        assert_eq!(sent[1 - dks_slot][6..16], [2, 0, kb.keys[4].default.to_le_bytes()[1], 0, 0, 0, kb.keys[5].default.to_le_bytes()[1], 0, 0, 20]);
        assert!(sent[2..].iter().all(|p| p[6..].iter().all(|&b| b == 0)));
        let table: Vec<u8> = steps.iter().filter_map(|s| match s { JlStep::Send(p) if p[1] == 0x18 && p[2] == 0 => Some(p[6..6 + p[5] as usize].to_vec()), _ => None }).flatten().collect();
        assert_eq!(table[4 * m1 as usize..4 * m1 as usize + 4], [0x17, dks_slot as u8, 0, 0]);
        jl_set_adv(kb, &mut c, 1, None);
        jl_set_adv(kb, &mut c, 2, None);
        // the switch types: three packets over what the keyboard answered
        assert!(jl_axial_packets(&c, None).is_empty());
        jl_set_axial(kb, &mut c, 1, 7);
        let mut types = vec![2u8; 132];
        types[0] = 3;
        let a = jl_axial_packets(&c, Some(&types));
        assert_eq!(a.iter().map(|p| p[..6].to_vec()).collect::<Vec<_>>(), (0..3u8).map(|n| vec![1, 0x25, 1, 0, n, if n == 2 { 0x10 } else { 0x3a }]).collect::<Vec<_>>());
        let m1 = kb.keys[1].matrix as usize;
        assert_eq!(a[m1 / 0x3a][6 + m1 % 0x3a], 7);
        assert_eq!(a[0][6], if m1 == 0 { 7 } else { 3 });
        assert_eq!(jl_axial_packets(&c, None)[0][6 + 1], if m1 == 1 { 7 } else { 1 });
        // debounce, then the report rate (8 kHz), each once
        jl_set_rate_debounce(&mut c, Some(3), Some(2));
        let k = jl_kbd_packets(&c);
        assert_eq!(k.len(), 2);
        assert_eq!(k[0][..9], [1, 0x21, 0, 0, 0, 0x18, 10, 1, 2]);
        assert_eq!(k[1][..9], [1, 0x21, 0, 0, 0, 0x18, 9, 1, 8]);
        jl_sent(&mut c);
        assert!(jl_kbd_packets(&c).is_empty());
        assert_eq!(jl_rate_debounce(&c), (Some(3), Some(2)));
        jl_set_rate_debounce(&mut c, Some(3), Some(4));
        assert_eq!(jl_kbd_packets(&c).iter().map(|p| p[6..9].to_vec()).collect::<Vec<_>>(), [vec![10, 1, 4]]);
        // the travel answer (FUN_00487cc0, SUB 4)
        let mut r = [0u8; 64];
        r[..12].copy_from_slice(&[1, 0x21, 0, 0, 0, 0x18, 4, 0x90, 0, 0, 1, 10]);
        assert_eq!(jl_travel_answer(&r), JlTravel { steps: 400, unit: 10, min: 10 });
    }

    #[test]
    fn xy_packets_follow_the_driver() {
        static LEDS: [LedOpt; 4] = [
            LedOpt { hw: 1, name: "a", speed: true, light: true, color: true, random: false, rgb: false },
            LedOpt { hw: 4, name: "b", speed: false, light: true, color: true, random: false, rgb: true },
            LedOpt { hw: 5, name: "c", speed: false, light: true, color: true, random: false, rgb: false },
            LedOpt { hw: 8, name: "d", speed: false, light: true, color: false, random: false, rgb: false },
        ];
        // mode 4 showing a row instead of the RGB sliders
        static ROWED: [LedOpt; 1] = [LedOpt { hw: 4, name: "b", speed: false, light: true, color: true, random: false, rgb: false }];
        static KEYS: [Key; 2] = [Key { x: 0, y: 0, w: 1, h: 1, matrix: 4, default: 4 }, Key { x: 0, y: 0, w: 1, h: 1, matrix: 5, default: 5 }];
        const C: u32 = XY_COLOURFUL;
        // the S155 build's rows
        let rows = [
            [C, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff, 0xffffff],
            [0, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff, 0xffffff],
            [C, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff, 0xffffff],
        ];
        let mut kb = Kbd { glen: 8 + 0x16 + 8, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6], keys: &KEYS, leds: &LEDS,
            light: &[0, 1, 2, 3], speed: &[0, 1, 2, 3], rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0, byk: false, xy: true, via: None, hs: None, jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0,
            xy_light: Some(XyLight { rows, leds: &[1, 0, 2, 0], plain: false }) };
        let mut c = KbConfig::blank(&kb);
        assert_eq!(c.mode(&kb), 0);
        // the colourful button, the first of the row: colorindex 0
        c.set_light(&kb, 0, Light { color: 0, speed: 2, bright: 3 });
        c.matrix[5] = kb.code(&KFunc::Media(0xcd));
        assert_eq!(kb.func(c.matrix[5]), KFunc::Media(0xcd));
        assert_eq!(kb.func(kb.code(&KFunc::Disabled)), KFunc::Disabled);
        let p = xy_packets(&kb, &c, &[XY_PALETTE; 4]);
        assert_eq!(p.len(), 11);
        assert_eq!(p[0], [7, 0xf7, 0, 0, 0, 2, 3, 0]);
        assert_eq!(p[1], [7, 0xfa, 1, 1, 5, 1, 0xee, 1]);
        assert_eq!(p[10], [7, 0xfa, 1, 10, 0, 1, 0, 1]);
        c.set_light(&kb, 0, Light { color: 2, speed: 2, bright: 3 });
        assert_eq!(xy_packets(&kb, &c, &[XY_PALETTE; 4])[0], [7, 0xf7, 0, 2, 0, 2, 3, 0]);
        // mode 4 with the RGB sliders: their colour, the colorindex left at 0
        c.set_mode(&kb, 1, None);
        c.set_light(&kb, 1, Light { color: 2, speed: 0, bright: 1 });
        assert_eq!(xy_packets(&kb, &c, &[XY_PALETTE; 4])[0], [7, 0xf7, 3, 0, 0, 0, 1, 0xff]);
        // mode 4 with a row: the button's place, and still the record's red
        let rowed = Kbd { leds: &ROWED, glen: 8 + 0x16 + 2, xy_light: Some(XyLight { rows, leds: &[2], plain: false }), ..kb };
        let mut c = KbConfig::blank(&rowed);
        c.set_light(&rowed, 0, Light { color: 3, speed: 0, bright: 1 });
        assert_eq!(xy_packets(&rowed, &c, &[XY_PALETTE; 4])[0], [7, 0xf7, 3, 3, 0xff, 0, 1, 0]);
        // mode 8: `07 f7 00` first, except on the K521-PRO builds
        let mut c = KbConfig::blank(&kb);
        c.set_mode(&kb, 3, None);
        assert_eq!(xy_packets(&kb, &c, &[XY_PALETTE; 4])[..2], [[7, 0xf7, 0, 0, 0, 0, 0, 0], [7, 0xf7, 7, 0, 0, 2, 3, 0]]);
        kb.xy_light = Some(XyLight { rows, leds: &[1, 0, 2, 0], plain: true });
        assert_eq!(xy_packets(&kb, &c, &[XY_PALETTE; 4])[0], [7, 0xf7, 7, 0, 0, 2, 3, 0]);
    }

    #[test]
    fn st_light_follows_the_driver() {
        static LEDS: [LedOpt; 2] = [
            LedOpt { hw: 1, name: "Ambilight", speed: true, light: true, color: true, random: false, rgb: false },
            LedOpt { hw: 5, name: "Breathing", speed: true, light: true, color: true, random: false, rgb: false },
        ];
        let kb = Kbd { glen: 8 + 0x16 + 4, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6], keys: &[], leds: &LEDS,
            light: &[0, 1, 2, 3], speed: &[0, 1, 2, 3], rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0, byk: false, xy: true, via: None, hs: None, jl: None, du: false, st: true, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        let mut c = KbConfig::blank(&kb);
        // FUN_00420520: mode 0 sends colour radio 1 as 7; mode 4 sends 3 as 2
        c.set_light(&kb, 0, Light { color: 0, speed: 3, bright: 2 });
        assert_eq!(xy_packets(&kb, &c, &[XY_PALETTE; 2])[0], [7, 0xf7, 0, 7, 1, 3, 2, 0]);
        c.set_mode(&kb, 1, None);
        c.set_light(&kb, 1, Light { color: 2, speed: 1, bright: 3 });
        assert_eq!(xy_packets(&kb, &c, &[XY_PALETTE; 2])[0], [7, 0xf7, 4, 2, 1, 1, 3, 0]);
        assert_eq!(kb.code(&KFunc::Media(0xcd)), u32::MAX);
    }

    #[test]
    fn via_keycodes_and_colour() {
        let kb = Kbd { glen: 8 + 0x16 + 2, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6], keys: &[], leds: &[],
            light: &[0, 1, 2, 3, 4], speed: &[0, 1, 2, 3, 4], rgbi: [0, 1, 2], random: 15, photo_w: 0, photo_h: 0, byk: false, xy: false,
            via: Some(Via { cols: 16, ch: 3, bright: 1, effect: 2, speed: 3, color: 4 }), hs: None, jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        // QMK: LCTL(KC_C) = 0x0106, RSFT(KC_A) = 0x1204, KC_MUTE = 0xa8, KC_NO = 0
        assert_eq!(kb.code(&KFunc::Key { usage: 6, mods: 1 }), 0x0106);
        assert_eq!(kb.code(&KFunc::Key { usage: 4, mods: 0x20 }), 0x1204);
        assert_eq!(kb.code(&KFunc::Media(0xe2)), 0xa8);
        assert_eq!(kb.code(&KFunc::Disabled), 0);
        for c in [0x0106u32, 0x1204, 0xa8, 0, 0x29, 0x7e00] {
            assert_eq!(kb.code(&kb.func(c)), c, "{c:#x}");
        }
        assert_eq!(hue_sat(0xff0000), [0, 255]);
        assert_eq!(hue_sat(0x0000ff), [170, 255]);
        assert_eq!((via_level(4), via_index(255), via_index(via_level(2))), (255, 4, 2));
    }

    /// A keyboard that answers for the mode it is in and no other: every other mode has to come
    /// back carrying the brightness it is showing, or picking one writes a 0 and puts it out.
    #[test]
    fn the_brightness_a_keyboard_shows_is_the_one_every_mode_reads_back() {
        static LEDS: [LedOpt; 3] = [
            LedOpt { hw: 1, name: "Stream", speed: true, light: true, color: false, random: false, rgb: false },
            LedOpt { hw: 6, name: "No trace", speed: true, light: true, color: false, random: false, rgb: false },
            LedOpt { hw: 20, name: "Coastal", speed: true, light: true, color: false, random: false, rgb: false },
        ];
        static NOKEYS: [Key; 0] = [];
        let kb = Kbd { glen: 8 + 0x16 + 2 * LEDS.len() as u16, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6],
            keys: &NOKEYS, leds: &LEDS, light: &[0, 1, 2, 3, 4, 5], speed: &[5, 4, 3, 2, 1, 0], rgbi: [0, 1, 2],
            random: 7, photo_w: 0, photo_h: 0, byk: false, xy: false, via: None, hs: Some(Hs { stride: 0x17a }),
            jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        // what the keyboard answers: mode 1, brightness 5, speed 3 (raw), which is the K552's
        let mut c = KbConfig::new(vec![0; kb.glen as usize], vec![u32::MAX; MATRIX]);
        let find = |t: &[u8], v: u8| t.iter().position(|&x| x == v).unwrap_or(0) as u8;
        let l = Light { color: 0, speed: find(kb.speed, 3), bright: find(kb.light, 5) };
        for j in 0..kb.leds.len() {
            c.set_light(&kb, j, Light { color: 0, ..l });
        }
        c.set_light(&kb, 0, l);
        for i in 0..kb.leds.len() {
            assert_eq!(c.light(&kb, i).bright, 5, "mode {i} reads back dark");
            assert_eq!(c.light(&kb, i).speed, l.speed, "mode {i} lost the speed");
        }
    }

    #[test]
    fn hs_colour_buttons_follow_each_build() {
        let colour = |key: &str, hw: u8| {
            let kb = crate::models::by_key(key).and_then(|m| m.kb).expect(key);
            kb.leds.iter().find(|l| l.hw == hw).map(|l| l.color)
        };
        // K580's function: mode 10 shows them, 11 and 12 not
        assert_eq!(colour("k580-rgb", 10), Some(true));
        for key in ["k550-rgb", "k551-n-k551rgb", "k556-rgb-tkl-k556-rk", "k570-rgb", "k571-rgb"] {
            assert_eq!(colour(key, 10), Some(false), "{key}");
        }
        assert_eq!((colour("k567-rgb", 11), colour("k567-rgb", 12)), (Some(true), Some(true)));
    }

    #[test]
    fn hs_packets_follow_the_driver() {
        static LEDS: [LedOpt; 2] = [
            LedOpt { hw: 5, name: "Breathing", speed: true, light: true, color: true, random: true, rgb: false },
            LedOpt { hw: 6, name: "Normally on", speed: false, light: true, color: true, random: false, rgb: false },
        ];
        static KEYS: [Key; 1] = [Key { x: 0, y: 0, w: 1, h: 1, matrix: 8, default: 0x290202 }];
        let kb = Kbd { glen: 8 + 0x16 + 4, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6], keys: &KEYS, leds: &LEDS,
            light: &[0, 1, 2, 3, 4, 5], speed: &[5, 4, 3, 2, 1, 0], rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0,
            byk: false, xy: false, via: None, hs: Some(Hs { stride: 0x17a }), jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        // entries: Esc, LShift, middle button, Play/Pause (K580's default table bytes)
        for (f, c) in [(KFunc::Key { usage: 0x29, mods: 0 }, 0x290202u32), (KFunc::Key { usage: 0xe1, mods: 0 }, 0x020102),
            (KFunc::Mouse(2), 0x040101), (KFunc::Media(0xcd), 0x00cd03)] {
            assert_eq!(kb.code(&f), c);
            assert_eq!(kb.func(c), f);
        }
        assert_eq!(kb.code(&KFunc::Key { usage: 6, mods: 1 }), u32::MAX);
        // begin: 04 sum 01 ..
        assert_eq!(hs_packet(1, 0, 0, &[])[..8], [4, 1, 0, 1, 0, 0, 0, 0]);
        let mut current = KbConfig::new(vec![0; kb.glen as usize], vec![0; MATRIX]);
        current.general[0] = 1; // profile 2
        current.matrix[8] = 0x290202;
        let mut want = KbConfig::blank(&kb);
        assert_eq!(want.matrix[0], u32::MAX);
        want.matrix[8] = kb.code(&KFunc::Disabled);
        want.set_mode(&kb, 1, None);
        want.set_light(&kb, 1, Light { color: 2, speed: 0, bright: 5 });
        let new = merged(&kb, &current, &want);
        // the keyboard's table: Esc at slot 0, where the layout numbers it 8
        let mut table = vec![0u32; HS_ENTRIES];
        table[0] = 0x290202;
        let p = hs_packets(&kb, kb.hs.as_ref().unwrap(), &table, &[], &new, &current, &[DEFAULT_PALETTE; 2], &[], None);
        // Esc is entry 8 of the layout and slot 0 of the keyboard, so the key table chunk
        // carries it first, not 24 bytes in
        assert_eq!(hs_slot(8), Some(0));
        assert_eq!((hs_slot(16), hs_slot(14), hs_slot(15)), (Some(6), None, None));
        assert_eq!(p.len(), 5);
        assert_eq!((p[1][3], p[1][4], u16::from_le_bytes([p[1][5], p[1][6]])), (8, 0x38, 0x17a));
        assert_eq!(p[1][8..11], [0, 0, 0], "Esc disabled at slot 0");
        // mode 6, brightness 5, speed byte 5, then colour 0 (single) + RGB at 0x2a + 4
        assert_eq!(p[2][3..11], [6, 3, 0x2a, 0, 0, 6, 5, 5]);
        assert_eq!(p[3][3..13], [6, 4, 0x2e, 0, 0, 0, 0, 0xff, 0, 0]);
        assert_eq!(p[4][3], 2);
        let sum: u32 = p[2][3..].iter().map(|&b| b as u32).sum();
        assert_eq!(u16::from_le_bytes([p[2][1], p[2][2]]), sum as u16);
    }

    /// A HidServ keyboard answers the colour it is lit in, not the palette slot the window
    /// offers, so the slot has to be recovered from it. Reading it as slot 0 showed red whatever
    /// the keyboard was in, and threw away the slot the user had picked.
    #[test]
    fn the_colour_the_keyboard_reports_picks_the_palette_slot() {
        static LEDS: [LedOpt; 2] = [
            LedOpt { hw: 1, name: "Static", speed: false, light: true, color: true, random: false, rgb: false },
            LedOpt { hw: 6, name: "On", speed: true, light: true, color: true, random: true, rgb: false },
        ];
        let kb = Kbd { glen: 8 + 0x16 + 4, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6], keys: &[], leds: &LEDS,
            light: &[0, 1, 2, 3, 4, 5], speed: &[5, 4, 3, 2, 1, 0], rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0,
            byk: false, xy: false, via: None, hs: Some(Hs { stride: 0x17a }), jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        // what hs_read builds: the mode's RGB at general[1..4], "colourful" at general[4]
        let read = |rgb: u32, colourful: u8| {
            let mut c = KbConfig::new(vec![0; kb.glen as usize], vec![u32::MAX; MATRIX]);
            c.general[..5].copy_from_slice(&[0, (rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, colourful]);
            c.set_mode(&kb, 1, None);
            c.set_light(&kb, 1, Light { color: 0, speed: 0, bright: 5 });
            c
        };
        let mut pr = KbProfile::blank(&kb);
        assert_eq!(reported_rgb(&kb, &read(0x0000ff, 0)), Some(0x0000ff));
        // blue is slot 1 of the default palette: the window follows the keyboard there
        let c = pr.adopt(&kb, read(0x0000ff, 0));
        assert_eq!(c.light(&kb, 1).color, 1);
        assert_eq!(pr.palettes[1], kb.default_palette(), "a colour the palette holds does not change it");
        // a colour no slot holds goes into the slot in use, which is the one just adopted
        pr.cfg = c;
        let c = pr.adopt(&kb, read(0x123456, 0));
        assert_eq!(c.light(&kb, 1).color, 1);
        assert_eq!(pr.palettes[1][1], 0x123456);
        // the slot the user had keeps its number when the keyboard still reports its colour
        pr.cfg = c;
        let c = pr.adopt(&kb, read(0x123456, 0));
        assert_eq!(c.light(&kb, 1).color, 1);
        // a mode cycling through the spectrum has no one colour, so nothing is adopted
        assert_eq!(reported_rgb(&kb, &read(0xffffff, 0xff)), None);
        let before = pr.palettes.clone();
        let c = pr.adopt(&kb, read(0xffffff, 0xff));
        assert_eq!(c.light(&kb, 1).color, 0);
        assert_eq!(pr.palettes, before);
    }

    /// The key table and the colour table hold the same matrix the other way round, so a key's
    /// colour is nowhere near its key table slot. Read off a K552 on 2026-12-03.
    #[test]
    fn a_key_colour_sits_across_the_table_its_key_sits_down() {
        // the "'", 1, 2, 3, 4, 5, 6 of one row: key table slots 6 apart, colours side by side
        for (n, slot) in [1usize, 7, 13, 19, 25, 31, 37].into_iter().enumerate() {
            assert_eq!(hs_colour(slot), 21 + n);
        }
        assert_eq!((hs_colour(0), hs_colour(8), hs_colour(60)), (0, 43, 10)); // Esc, Q, F10
        // every slot has its own place, and all of them fit the table
        let all: std::collections::BTreeSet<usize> = (0..HS_ENTRIES).map(hs_colour).collect();
        assert_eq!(all.len(), HS_ENTRIES);
        assert_eq!(all.iter().next_back(), Some(&(HS_ENTRIES - 1)));
    }

    /// Only the chunks that changed are sent, over the table the keyboard answered with: the
    /// app knows where nine in ten of those bytes belong, and a chunk carries the rest along.
    #[test]
    fn hs_writes_the_key_colours_of_the_per_key_mode() {
        static LEDS: [LedOpt; 2] = [
            LedOpt { hw: 6, name: "Normally on", speed: false, light: true, color: true, random: false, rgb: false },
            LedOpt { hw: 20, name: "Coastal", speed: false, light: true, color: false, random: false, rgb: false },
        ];
        // Q: layout entry 18, key table slot 8, colour 43, bytes 129..132 of the colour table
        static KEYS: [Key; 1] = [Key { x: 0, y: 0, w: 1, h: 1, matrix: 18, default: 0x140202 }];
        let kb = Kbd { glen: 8 + 0x16 + 4, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6], keys: &KEYS, leds: &LEDS,
            light: &[0, 1, 2, 3, 4, 5], speed: &[5, 4, 3, 2, 1, 0], rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0,
            byk: false, xy: false, via: None, hs: Some(Hs { stride: 0x17a }), jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        assert_eq!((kb.custom_hw(), hs_slot(18), hs_colour(8)), (Some(20), Some(8), 43));
        let current = KbConfig::new(vec![0; kb.glen as usize], vec![0x140202; MATRIX]);
        let mut want = KbConfig::blank(&kb);
        want.colours = vec![u32::MAX; MATRIX];
        want.colours[18] = 0x00ff00;
        let new = merged(&kb, &current, &want);
        assert_eq!(new.colours[18], 0x00ff00, "merged keeps the colours the window set");
        let kcol = vec![0u8; 3 * HS_ENTRIES];
        let p = hs_packets(&kb, kb.hs.as_ref().unwrap(), &vec![0x140202; HS_ENTRIES], &kcol, &new, &current, &[DEFAULT_PALETTE; 2], &[], None);
        let c: Vec<_> = p.iter().filter(|q| q[3] == 6 && u16::from_le_bytes([q[5], q[6]]) >= HS_KEYCOLOR).collect();
        assert_eq!(c.len(), 1, "one colour chunk, the one holding byte 129");
        let off = u16::from_le_bytes([c[0][5], c[0][6]]) - HS_KEYCOLOR;
        assert_eq!(off, 0x38 * 2, "129 falls in the third chunk");
        assert_eq!(c[0][8 + 129 - 0x70..8 + 132 - 0x70], [0x00, 0xff, 0x00]);
        // nothing to say when no colour was set
        let plain = merged(&kb, &current, &KbConfig::blank(&kb));
        let p = hs_packets(&kb, kb.hs.as_ref().unwrap(), &vec![0x140202; HS_ENTRIES], &kcol, &plain, &current, &[DEFAULT_PALETTE; 2], &[], None);
        assert!(!p.iter().any(|q| q[3] == 6 && u16::from_le_bytes([q[5], q[6]]) >= HS_KEYCOLOR));
    }

    #[test]
    fn jl_light_follows_the_driver() {
        static LEDS: [LedOpt; 2] = [
            LedOpt { hw: 1, name: "Static", speed: false, light: true, color: true, random: false, rgb: false },
            LedOpt { hw: 3, name: "Wave", speed: true, light: true, color: true, random: true, rgb: false },
        ];
        let kb = Kbd { glen: 8 + 0x16 + 4, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6], keys: &[], leds: &LEDS,
            light: &[0, 1, 2, 3, 4], speed: &[0, 1, 2, 3, 4], rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0,
            byk: false, xy: false, via: None, hs: None, jl: Some(&["7153USHEXYXCPARGB"]), du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        assert!(kb.write_only());
        let mut c = KbConfig::blank(&kb);
        // the driver's default: Wave, brightness 3, speed 3 (sent 2, 2), red
        c.set_mode(&kb, 1, None);
        c.set_light(&kb, 1, Light { color: 0, speed: 2, bright: 2 });
        let p = jl_light(&kb, &c, &[DEFAULT_PALETTE; 2], 0x1234).unwrap();
        assert_eq!(p[..17], [1, 7, 0, 0, 0, 0x0e, 2, 2, 2, 0xff, 0, 0, 0, 0, 1, 0, 0]);
        assert_eq!(p[62..], [0x12, 0x34]);
        c.set_light(&kb, 1, Light { color: COLORS as u8, speed: 4, bright: 4 });
        assert_eq!(jl_light(&kb, &c, &[DEFAULT_PALETTE; 2], 0).unwrap()[16], 1);
    }

    /// The answers to `01 0a` / `01 02` as FUN_00487cc0 reads them, and the slider positions
    /// they leave (FUN_004db900 / FUN_004e71b0 on the shared sliders).
    #[test]
    fn jl_zones_set_the_steps() {
        let mut r = [0u8; 64];
        r[..13].copy_from_slice(&[1, 0x0a, 0, 0, 0, 0, 0, 1, 2, 0xa5, 0x5a, 3, 4]);
        assert_eq!(jl_zone(&r), JlZone { types: vec![0, 1, 2], speed: 3, bright: 4 });
        static LEDS: [LedOpt; 1] = [LedOpt { hw: 3, name: "Wave", speed: true, light: true, color: true, random: true, rgb: false }];
        let kb = Kbd { glen: 8 + 0x16 + 2, pro: 0, key: 0, rgb: 0, led_off: 4, psd: [0; 6], keys: &[], leds: &LEDS,
            light: &[0, 1, 2, 3, 4, 5], speed: &[0, 1, 2, 3, 4, 5], rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0,
            byk: false, xy: false, via: None, hs: None, jl: Some(&["STEPS-TEST"]), du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        // nothing reported: the tables, the sliders as built
        assert_eq!(kb.steps(false), (kb.light, kb.speed));
        let mut c = KbConfig::blank(&kb);
        c.set_mode(&kb, 0, None);
        c.set_light(&kb, 0, Light { color: 0, speed: 5, bright: 5 });
        assert_eq!(jl_light(&kb, &c, &[DEFAULT_PALETTE; 1], 0).unwrap()[7..9], [5, 5]);
        let keys = JlZone { types: vec![0, 2], speed: 3, bright: 0 };
        let side = JlZone { types: vec![], speed: 0, bright: 2 };
        JL_ZONES.lock().unwrap().push(("STEPS-TEST".into(), Some(keys), Some(side)));
        // a 0 leaves the slider as it was: 5 as built, the keys' count on the side
        assert_eq!(kb.steps(false), (&STEPS[..=5], &STEPS[..=3]));
        assert_eq!(kb.steps(true), (&STEPS[..=2], &STEPS[..=3]));
        // a level past the keyboard's steps goes as its last
        assert_eq!(jl_light(&kb, &c, &[DEFAULT_PALETTE; 1], 0).unwrap()[7..9], [5, 3]);
    }

    /// The entries FUN_004a0120 writes for each kind of binding.
    #[test]
    fn jl_codes_are_the_drivers_entries() {
        let kb = crate::models::MODELS.iter().find(|m| m.key == "k617rgb-mp-k617ggb-rgb-mp").and_then(|m| m.kb).expect("K617RGB-MP");
        let e = |f: KFunc| kb.code(&f).to_le_bytes();
        assert_eq!(e(KFunc::Key { usage: 4, mods: 0 }), [0, 4, 0, 0]);
        // Ctrl+C and Ctrl+Shift+Esc (FUN_004b1580: the modifiers lowest bit first)
        assert_eq!(e(KFunc::Key { usage: 6, mods: 1 }), [0x13, 0xe0, 6, 0]);
        assert_eq!(e(KFunc::Key { usage: 0x29, mods: 3 }), [0x13, 0xe0, 0xe1, 0x29]);
        assert_eq!(kb.code(&KFunc::Key { usage: 4, mods: 7 }), u32::MAX, "three modifiers do not fit");
        assert_eq!(e(KFunc::Media(0xe9)), [7, 0x10, 0, 0]);
        assert_eq!(e(KFunc::Media(0x194)), [7, 0x32, 0, 0]);
        assert_eq!(kb.code(&KFunc::Media(0x224)), u32::MAX, "no Web back in the driver's list");
        assert_eq!(e(KFunc::Mouse(2)), [0x12, 0, 4, 0]);
        assert_eq!(e(KFunc::Mouse(4)), [0x12, 0, 0x10, 0]);
        assert_eq!(e(KFunc::Fn), [1, 0, 0, 0]);
        assert_eq!(e(KFunc::Disabled), [0, 0, 0, 0]);
        for f in [KFunc::Key { usage: 4, mods: 0 }, KFunc::Key { usage: 6, mods: 1 }, KFunc::Key { usage: 0x29, mods: 0x11 },
            KFunc::Media(0x70), KFunc::Mouse(3), KFunc::Fn, KFunc::Disabled, KFunc::Macro(2)] {
            assert_eq!(kb.func(kb.code(&f)), f);
        }
        // the layout's own defaults: Esc, the Fn key (Dec -10)
        let key = |pos: u8| kb.keys.iter().find(|k| k.matrix == pos).unwrap().default;
        assert_eq!(key(22), 0x29 << 8);
        assert_eq!(kb.func(key(5 * 22 + 10)), KFunc::Fn);
        assert!(kb.takes_macros());
    }

    #[test]
    fn jl_tables_follow_the_driver() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let kb = crate::models::MODELS.iter().find(|m| m.key == "k617rgb-mp-k617ggb-rgb-mp").and_then(|m| m.kb).expect("K617RGB-MP");
        let mut c = KbConfig::blank(kb);
        let sends = |st: &[JlStep]| st.iter().filter_map(|s| if let JlStep::Send(p) = s { Some(*p) } else { None }).collect::<Vec<_>>();
        let acks = |st: &[JlStep]| st.iter().filter_map(|s| if let JlStep::Ack(p) = s { Some(*p) } else { None }).collect::<Vec<_>>();
        let st = jl_tables(kb, &c).unwrap();
        let s = sends(&st);
        // 132 entries a layer: nine packets of fourteen and one of six, base layer then Fn layer
        assert_eq!(s.len(), 20);
        assert_eq!(s[0][..6], [1, 0x18, 0, 0, 0, 0x38]);
        assert_eq!(s[9][..6], [1, 0x18, 0, 0, 9, 0x18]);
        assert_eq!(s[10][..6], [1, 0x18, 2, 0, 0, 0x38]);
        assert!(s[0][6..].iter().all(|&b| b == 0), "row 1 of the 61-key layout is empty");
        // Esc, position 22: packet 1, entry 8
        assert_eq!(s[1][6 + 8 * 4..6 + 9 * 4], [0, 0x29, 0, 0]);
        assert_eq!(s[1][6..], s[11][6..], "the Fn layer as the driver leaves it");
        // nothing bound: 400 ms, then all ten macro slots emptied, five packets each
        assert_eq!(st.iter().position(|s| *s == JlStep::Sleep(400)), Some(20));
        let a = acks(&st);
        assert_eq!(a.len(), 50);
        assert_eq!(a[0][..6], [1, 0x19, 0, 0, 0, 0x3a]);
        assert_eq!(a[49][..6], [1, 0x19, 9, 0, 4, 0x18]);
        assert!(a.iter().all(|p| p[6..].iter().all(|&b| b == 0)));

        // a macro on A (position 3 * 22 + 2) and Esc remapped to B
        let st = |a: Action, k: &str, ms: u32| MacroStep { action: a, key: k.into(), ms };
        let mut m = Macro::new("m");
        m.steps = vec![st(Action::Down, "LCtrl", 0), st(Action::Delay, "", 300), st(Action::Down, "Mouse Right", 0),
            st(Action::Delay, "", 1234), st(Action::Up, "Mouse Right", 0), st(Action::Up, "LCtrl", 0), st(Action::Delay, "", 20)];
        m.mode = PlayMode::Loop;
        m.loops = 3;
        c.set_macro(3 * 22 + 2, &m);
        c.matrix[22] = kb.code(&KFunc::Key { usage: 5, mods: 0 });
        let steps = jl_tables(kb, &c).unwrap();
        let (s, a) = (sends(&steps), acks(&steps));
        // the macro goes out before the packet that carries its key
        assert!(matches!(steps[..6], [JlStep::Send(_), JlStep::Send(_), JlStep::Send(_), JlStep::Send(_), JlStep::Ack(_), JlStep::Ack(_)]));
        assert_eq!(s[1][6 + 8 * 4..6 + 9 * 4], [0, 5, 0, 0]);
        assert_eq!(s[4][6 + 12 * 4..6 + 13 * 4], [0x10, 4, 0, 0]);
        assert_eq!(s[14][6 + 12 * 4..6 + 13 * 4], [0, 4, 0, 0], "the Fn layer keeps A");
        assert_eq!(a[0][..14], [1, 0x19, 0, 0, 0, 0x3a, 0, 1, 0, 16, 0, 3, 0, 0]);
        assert_eq!(a[0][14..30], [0xe0, 0x10, 3, 0, 2, 0x11, 0x12, 0x34, 2, 1, 0, 0, 0xe0, 0, 0, 20]);
        assert_eq!(a[1][..6], [1, 0x19, 0, 0, 1, 0x3a]);
        // slots 1-9 emptied
        assert_eq!(a.len(), 50);
        assert_eq!(a[5][..6], [1, 0x19, 1, 0, 0, 0x3a]);
        assert_eq!(jl_delay(255), [0, 0xff]);
        assert_eq!(jl_delay(256), [2, 0x56]);
        assert_eq!(jl_delay(9999), [0x99, 0x99]);

        // eleven keys on a macro: one more than the slots
        for k in kb.keys.iter().take(11) {
            c.set_macro(k.matrix as usize, &m);
        }
        assert!(jl_tables(kb, &c).is_err());
    }

    /// The K714 / K721 knob, off the layout, holds fixed entries at 0x10-0x15.
    #[test]
    fn jl_side_follows_the_driver() {
        let kb = crate::models::by_key("k687sp-rgb-m").unwrap().kb.unwrap();
        assert!(kb.jl_side());
        assert!(!crate::models::by_key("k721wrb-rgb-m").unwrap().kb.unwrap().jl_side());
        let mut c = KbConfig::blank(kb);
        assert_eq!(c.general.len(), kb.glen as usize);
        assert!(jl_side_light(kb, &c, 0).is_none());
        c.set_jl_side(kb, 1, Light { color: COLORS as u8, bright: 4, speed: 2 });
        let p = jl_side_light(kb, &c, 0x1234).unwrap();
        assert_eq!(&p[..17], &[1, 8, 0, 0, 0, 0x0d, 4, 4, 2, 0xfa, 0, 0xfa, 0, 0, 1, 0, 1]);
        assert_eq!(&p[62..], &[0x12, 0x34]);
        c.set_jl_side(kb, 0, Light { color: COLORS as u8, bright: 0, speed: 0 });
        assert_eq!(jl_side_light(kb, &c, 0).unwrap()[16], 0);
        // the light pairs end where the side bytes start
        assert_eq!(PROFILE + PAIRS + 2 * kb.leds.len() + JL_SIDE_LEN, kb.glen as usize);
    }

    #[test]
    fn jl_custom_follows_the_driver() {
        let kb = crate::models::by_key("k721wrb-rgb-m").unwrap().kb.unwrap();
        assert!(kb.paints_keys());
        assert_eq!(kb.leds[kb.custom_index().unwrap()].hw, 11);
        let mut c = KbConfig::blank(kb);
        c.colours = vec![u32::MAX; MATRIX];
        c.colours[0] = 0x123456;
        c.colours[131] = 0xabcdef;
        let p = jl_custom(&c);
        assert_eq!(p.len(), 8);
        assert_eq!(&p[0][..9], &[1, 9, 0, 0, 0, 54, 0x12, 0x34, 0x56]);
        assert!(p[0][9..].iter().all(|&b| b == 0));
        assert_eq!(&p[7][..6], &[1, 9, 0, 0, 7, 18]);
        assert_eq!(&p[7][21..24], &[0xab, 0xcd, 0xef]);
        assert!(p[7][24..].iter().all(|&b| b == 0));
    }

    #[test]
    fn jl_knob_entries_are_the_drivers() {
        let kb = crate::models::MODELS.iter().find(|m| m.key == "k714wob-rgb-m").and_then(|m| m.kb).expect("K714WOB-RGB-M");
        let st = jl_tables(kb, &KbConfig::blank(kb)).unwrap();
        let JlStep::Send(p) = st[1] else { panic!() };
        // positions 14..27: 0x10 is entry 2
        assert_eq!(p[6 + 2 * 4..6 + 8 * 4], [7, 0x12, 0, 0, 7, 0x11, 0, 0, 7, 0x10, 0, 0, 2, 2, 0, 0, 3, 1, 0, 0, 3, 0, 0, 0]);
    }

    #[test]
    fn byk_codes_match_the_driver_encoder() {
        let kb = Kbd { glen: 0, pro: 0, key: 0, rgb: 0, led_off: 0, psd: [0; 6], keys: &[], leds: &[], light: &[], speed: &[],
            rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0, byk: true, xy: false, via: None, hs: None, jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        // FUN_00402b30: mouse 0x11 -> f010, 0x14 -> f410; media 0x21 -> 0x83010001; Fn
        assert_eq!(kb.code(&KFunc::Mouse(0)), 0xf010);
        assert_eq!(kb.code(&KFunc::Mouse(3)), 0xf410);
        assert_eq!(kb.code(&KFunc::Media(0x183)), 0x83010001);
        assert_eq!(kb.code(&KFunc::Fn), 0xb00000);
        assert_eq!(kb.code(&KFunc::Key { usage: 0x29, mods: 0 }), 0x290000);
        for c in [0xf010u32, 0xf310, 0x83010001, 0xb00000, 0x290000, 0x1d0100, 0, 0x130] {
            assert_eq!(kb.code(&kb.func(c)), c, "{c:#x}");
        }
    }

    #[test]
    fn merge_keeps_what_the_app_does_not_edit() {
        static LEDS: [LedOpt; 2] = [
            LedOpt { hw: 1, name: "a", speed: true, light: true, color: true, random: true, rgb: false },
            LedOpt { hw: 21, name: "custom", speed: false, light: false, color: false, random: false, rgb: false },
        ];
        let kb = Kbd { glen: 0x88, pro: 0xb6, key: 0xd4, rgb: 0xb8, led_off: 4, psd: [0; 6], keys: &[], leds: &LEDS,
            light: &[0, 1, 2, 3, 4], speed: &[0, 1, 2, 3, 4], rgbi: [0, 1, 2], random: 7, photo_w: 0, photo_h: 0, byk: false, xy: false, via: None, hs: None, jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], gaoshou_custom_only: false, paint_groups: 0, xy_light: None };
        let current = KbConfig::new((0..0x88).map(|i| i as u8).collect(), vec![7; MATRIX]);
        let mut want = KbConfig::blank(&kb);
        want.matrix[3] = 0x1d010000;
        want.set_mode(&kb, 1, kb.custom_index());
        let m = merged(&kb, &current, &want);
        assert_eq!(m.matrix[3], 0x1d010000);
        // custom mode: flag and code set, colour group (o+2) and the header kept
        assert_eq!(&m.general[8 + 4..8 + 7], &[1, 21, 14]);
        assert_eq!(&m.general[..8], &current.general[..8]);
        // high nibble of each colour byte kept
        assert_eq!(m.general[8 + 0x16] & 0xf0, current.general[8 + 0x16] & 0xf0);
        assert!(same_settings(&kb, &m, &merged(&kb, &m, &want)));
    }

    #[test]
    fn du_codes_and_packets_follow_the_driver() {
        // Keyboard.json defaults: Esc 20 00 29, Ctrl 20 01 00, Fn a0 01 00, left button 10 01
        assert_eq!(du_code(&KFunc::Key { usage: 0x29, mods: 0 }), 0x290020);
        assert_eq!(du_code(&KFunc::Key { usage: 0xe0, mods: 0 }), 0x0120);
        assert_eq!(du_code(&KFunc::Mouse(0)), 0x0110);
        for c in [0x290020u32, 0x0120, 0x01a0, 0x0110, 0x00e930, 0x1d0120, 0] {
            assert_eq!(du_code(&du_func(c)), c, "{c:#x}");
        }
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.du).unwrap();
        let mut cur = KbConfig::blank(kb);
        let raw = kb.glen as usize - DU_LIGHT;
        cur.general[raw + 1] = kb.leds[0].hw;
        let mut new = cur.clone();
        assert!(du_packets(kb, &new, &cur, &[], 4).unwrap().is_empty());
        new.matrix[1] = 0x290020;
        let i = kb.leds.iter().position(|l| l.random).unwrap();
        new.set_mode(kb, i, None);
        new.set_light(kb, i, Light { color: COLORS as u8, speed: 1, bright: 5 });
        let p = du_packets(kb, &new, &cur, &[], 4).unwrap();
        assert_eq!(p[0].0, 9);
        assert_eq!(&p[0].2[3..6], &[0x20, 0, 0x29]);
        assert_eq!((p[1].0, p[1].1, p[1].2.len()), (6, 0, DU_LIGHT));
        assert_eq!(&p[1].2[1..6], &[kb.leds[i].hw, 5, 3, 0, 1]);
    }

    /// K719-RGB-PRO: keys numbered by first appearance over the table (FUN_004a0060), image as
    /// the mouse's (FUN_004a0670), before the key table.
    #[test]
    fn du_keyboard_macros_follow_the_driver() {
        use crate::model::{Action, MacroStep, PlayMode};
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.du).unwrap();
        assert_eq!(du_func(kb.code(&KFunc::Macro(1))), KFunc::Macro(1));
        let cur = KbConfig::blank(kb);
        let mut new = cur.clone();
        let mac = |name: &str, key: &str, mode: PlayMode, loops: u32| {
            let mut m = crate::model::Macro::new(name);
            m.steps = vec![
                MacroStep { action: Action::Down, key: key.into(), ms: 0 },
                MacroStep { action: Action::Delay, key: String::new(), ms: 30 },
                MacroStep { action: Action::Up, key: key.into(), ms: 0 },
            ];
            m.mode = mode;
            m.loops = loops;
            m
        };
        new.macros = vec![mac("a", "A", PlayMode::Loop, 1), mac("b", "B", PlayMode::Loop, 3), mac("c", "C", PlayMode::Toggle, 1)];
        // key 2 plays macro 1 first, key 3 macro 0, key 0 macro 1 again
        new.matrix[2] = macro_code(1);
        new.matrix[3] = macro_code(0);
        new.matrix[0] = macro_code(1);
        let p = du_packets(kb, &new, &cur, &[], 4).unwrap();
        assert_eq!(p[0].0, 0x15);
        let ev = |u: u8| vec![
            crate::du::DuEvent { kind: 0x0a, value: u, press: true, delay: 0 },
            crate::du::DuEvent { kind: 0x0a, value: u, press: false, delay: 30 },
        ];
        // key 0 comes first in the table: macro "b" is number 0
        assert_eq!(p[0].2, crate::du::macro_image(&[ev(0x05), ev(0x04)]));
        assert_eq!(p[1].0, 9);
        assert_eq!(&p[1].2[..3], &[0x71, 0, 3]);
        assert_eq!(&p[1].2[6..12], &[0x71, 0, 3, 0x70, 1, 0]);
        new.matrix[1] = macro_code(2);
        let p = du_packets(kb, &new, &cur, &[], 4).unwrap();
        assert_eq!(&p[1].2[3..6], &[0x70, 1, 2], "toggle after the first");
    }

    #[test]
    fn mk_area0_follows_the_driver() {
        // FUN_00437d9c on the driver's default area 0 (effect group 3 variant 0, colourful)
        let mut a0 = vec![0, 0, 5, 0, 1, 8, 2, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 7, 1, 2, 1, 1, 0, 0];
        mk_sum(&mut a0);
        assert_eq!(&a0[0x16..], &(0x8032u16 + 0x1f).to_le_bytes());
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.mk).unwrap();
        let cur = KbConfig::new(mk_general(kb, &a0, &[0; 0x6a]), vec![0; MATRIX]);
        assert_eq!(cur.mode(kb), 9);
        assert_eq!(cur.light(kb, 9).color, COLORS as u8);
        let mut same = a0.clone();
        same[4] = 1;
        mk_sum(&mut same);
        assert_eq!(mk_area0(kb, &cur), same);
        let mut new = cur.clone();
        new.set_mode(kb, 13, None); // group 4, variant 1
        new.set_light(kb, 13, Light { color: 2, speed: 4, bright: 1 });
        let a = mk_area0(kb, &new);
        assert_eq!((a[8], a[9 + 4], a[5], a[6], a[2]), (4, 1, 2, 4, 1));
        assert_eq!(a[9 + 3], 0); // the other groups keep their variant
        let mut b = a.clone();
        mk_sum(&mut b);
        assert_eq!(a, b);
    }

    #[test]
    fn mg_block_follows_the_driver() {
        // FUN_00468680: 00 55 02 00 SUM .. (begin / end carry no data)
        let p = mg_packet(5, 0x40, &[], 0x20);
        assert_eq!(&p[..9], &[0, 0x55, 5, 0, 0x60, 0x20, 0x40, 0, 0]);
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.mg).unwrap();
        let mut a = vec![0u8; MG];
        a[4] = 1;
        a[8] = 4; // breathing
        a[9] = 100;
        a[10] = 0; // speed 4
        a[12] = 1;
        let cur = KbConfig::new(mg_general(kb, &a, 1), vec![0; MATRIX]);
        assert_eq!(kb.leds[cur.mode(kb)].hw, 4);
        assert_eq!(cur.light(kb, cur.mode(kb)).color, COLORS as u8);
        assert_eq!(mg_block(kb, &cur), a);
        let mut new = cur.clone();
        let i = kb.leds.iter().position(|l| l.hw == 3).unwrap(); // static
        new.set_mode(kb, i, None);
        new.set_light(kb, i, Light { color: 0, speed: 0, bright: 0 });
        let n = mg_block(kb, &new);
        let rgb = kb.default_palette()[0];
        assert_eq!((n[8], n[9], n[10], n[12]), (3, MG_BRIGHT[0], kb.speed[0], 0));
        assert_eq!(&n[14..17], &[(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]);
        assert_eq!(n[4], 1);
    }

    /// K729RGB-M keys and macros: the slots come off layer 0, a remap lands at its slot over the
    /// table as read (profile 0) or over zeros (the others, at profile * 0x800), and a macro is
    /// written into every profile's image before the keys.
    #[test]
    fn mg_keys_and_macros_follow_the_driver() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.mg).unwrap();
        let at = |name: u32| kb.keys.iter().position(|k| k.default == name).unwrap();
        let (esc, a_key, ctrl, fnk) = (at(0x290010), at(0x040010), at(0x0110), at(0x01fff0));
        // layer 0 with every key three slots on from its place, and an entry it cannot be filed under
        let mut t0 = vec![0u8; MG_TABLE];
        for (i, k) in kb.keys.iter().enumerate() {
            t0[3 * (i + 3)..3 * (i + 3) + 3].copy_from_slice(&k.default.to_le_bytes()[..3]);
        }
        t0[0..3].copy_from_slice(&[0x30, 0xe9, 0]);
        let slots = mg_slots(kb, &t0);
        assert_eq!((slots[esc], slots[ctrl], slots[fnk]), (esc as u8 + 3, ctrl as u8 + 3, fnk as u8 + 3));
        let a = vec![0u8; MG];
        let cur = mg_config(kb, &a, 0, &t0, &t0);
        assert_eq!(kb.func(cur.matrix[esc]), KFunc::Key { usage: 0x29, mods: 0 });
        assert_eq!(kb.func(cur.matrix[ctrl]), KFunc::Key { usage: 0xe0, mods: 0 });
        assert_eq!(kb.func(cur.matrix[fnk]), KFunc::Fn);
        assert!(mg_packets(kb, &cur, &cur).unwrap().is_empty(), "nothing changed, nothing written");

        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("copy");
        m.steps = vec![st(Action::Down, "LCtrl", 0), st(Action::Down, "C", 0), st(Action::Delay, "", 30),
                       st(Action::Up, "C", 0), st(Action::Up, "LCtrl", 0)];
        m.mode = PlayMode::Toggle;
        let mut new = cur.clone();
        new.macros = vec![m];
        new.matrix[esc] = kb.code(&KFunc::Key { usage: 0x06, mods: 1 });
        new.matrix[a_key] = kb.code(&KFunc::Macro(0));
        new.matrix[fnk] = kb.code(&KFunc::Mouse(2));
        let s = mg_packets(kb, &new, &cur).unwrap();
        assert_eq!(s.len(), 2);
        // FUN_0042c3f0: one offset, then [delay, flags, code] with the delay after the event
        let mut img = vec![0u8; 0x40];
        img[0] = 0x40;
        img.extend([1, 0, 0x41, 1, 30, 0, 0x42, 6, 1, 0, 2, 6, 1, 0, 0x81, 1]);
        let w: Vec<(u8, u16, usize)> = s[0].iter().map(|(c, o, d)| (*c, *o, d.len())).collect();
        assert_eq!(w, [(0xd, 0, 0x38), (0xd, 0x38, 0x18), (0xd, 0x800, 0x38), (0xd, 0x838, 0x18),
                       (0xd, 0x1000, 0x38), (0xd, 0x1038, 0x18), (0xd, 0x1800, 0x38), (0xd, 0x1838, 0x18)]);
        assert_eq!([s[0][0].2.clone(), s[0][1].2.clone()].concat(), img);
        assert_eq!(s[1].len(), 10);
        assert!(s[1].iter().enumerate().all(|(i, w)| w.0 == 9 && w.1 == i as u16 * 0x38 && w.2.len() == if i == 9 { 8 } else { 0x38 }));
        let t: Vec<u8> = s[1].iter().flat_map(|w| w.2.clone()).collect();
        let e = |k: usize| &t[3 * (k + 3)..3 * (k + 3) + 3];
        assert_eq!((e(esc), e(a_key), e(fnk)), (&[0x10, 1, 6][..], &[0x70, 0, 0xff][..], &[0x20, 4, 0][..]));
        assert_eq!(&t[0..3], &[0x30, 0xe9, 0], "profile 0 keeps what is not a key of the layout");
        assert_eq!(e(ctrl), &[0x10, 1, 0]);

        // profile 2: its own layer at 0x1000, laid over zeros
        let mut tp = t0.clone();
        tp[3 * (esc + 3)..3 * (esc + 3) + 3].copy_from_slice(&[0x30, 0xe2, 0]);
        let cur = mg_config(kb, &a, 2, &t0, &tp);
        assert_eq!(kb.func(cur.matrix[esc]), KFunc::Media(0xe2));
        let mut new = cur.clone();
        new.matrix[esc] = kb.code(&KFunc::Disabled);
        let s = mg_packets(kb, &new, &cur).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0][0].1, 0x1000);
        let t: Vec<u8> = s[0].iter().flat_map(|w| w.2.clone()).collect();
        assert_eq!((&t[0..3], e2(&t, esc)), (&[0u8; 3][..], &[0x10, 0, 0][..]));

        // its Fn layers follow at 0x1200, 0x1400, 0x1600, each laid over zeros, and a macro on
        // one is numbered after those of the layers before it
        let mut cur = mg_config(kb, &a, 2, &t0, &tp);
        let mut f2 = t0.clone();
        f2[3 * (esc + 3)..3 * (esc + 3) + 3].copy_from_slice(&[0x30, 0xcd, 0]);
        for f in [&t0, &f2, &t0] {
            mg_add_layer(kb, &mut cur, f);
        }
        assert_eq!(cur.matrix.len(), MG_LAYERS * MATRIX);
        assert_eq!(kb.func(cur.matrix[2 * MATRIX + esc]), KFunc::Media(0xcd));
        let mut new = cur.clone();
        new.matrix[2 * MATRIX + esc] = kb.code(&KFunc::Key { usage: 0x3a, mods: 0 });
        let s = mg_packets(kb, &new, &cur).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0][0].1, 0x1400);
        let t: Vec<u8> = s[0].iter().flat_map(|w| w.2.clone()).collect();
        assert_eq!((&t[0..3], e2(&t, esc), e2(&t, ctrl)), (&[0u8; 3][..], &[0x10, 0, 0x3a][..], &[0x10, 1, 0][..]));
        fn e2(t: &[u8], k: usize) -> &[u8] {
            &t[3 * (k + 3)..3 * (k + 3) + 3]
        }
    }

    /// FUN_00430750: zeros with each key's 8 bytes laid over, [0] | 0xa0, distances less one,
    /// the dead zones kept above bit 0, sent with a1 at profile * 0x400.
    #[test]
    fn mg_perf_follows_the_driver() {
        let m = crate::models::MODELS.iter().find(|m| m.key == "k729rgb-m").unwrap();
        let kb = m.kb.unwrap();
        let mut t0 = vec![0u8; MG_TABLE];
        for (i, k) in kb.keys.iter().enumerate() {
            let c = mg_code(&kb.func(k.default)).to_le_bytes();
            t0[3 * (i + 3)..3 * (i + 3) + 3].copy_from_slice(&c[..3]);
        }
        let mut cur = mg_config(kb, &[0u8; MG], 1, &t0, &t0);
        let mut perf = vec![0u8; MG_PERF];
        perf[8 * 3..8 * 4].copy_from_slice(&[0x03, 0, 0x95, 0, 0x04, 0x06, 0x04, 0x01]);
        perf[8 * 0x7f] = 0x55; // a slot no key has
        cur.perf = perf;
        assert_eq!(mg_perf(kb, &cur, 0), Some(Perf { mode: 0, actuation: 150, press: 5, release: 0x105 }));
        let mut new = cur.clone();
        mg_set_perf(kb, &mut new, 0, Perf { mode: 1, actuation: 75, press: 5, release: 5 });
        let s = mg_packets(kb, &new, &cur).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].len(), 0x13);
        assert!(s[0].iter().enumerate().all(|(i, w)| w.0 == 0xa1 && w.1 == 0x400 + i as u16 * 0x38 && w.2.len() == if i == 0x12 { 0x10 } else { 0x38 }));
        let t: Vec<u8> = s[0].iter().flat_map(|w| w.2.clone()).collect();
        assert_eq!(&t[8 * 3..8 * 4], &[0xa3, 1, 74, 0, 4, 0x06, 4, 0]);
        assert_eq!(t[8 * 0x7f], 0, "not a key of the layout: zero");
        assert!(mg_packets(kb, &cur, &cur).unwrap().is_empty());
    }

    /// The custom mode's LED matrix as KeyboardDrv lays it out: per group three planes of 0x7e
    /// in RGBIndex order, the defaults lighting GaoshouKey<g> in clrGaoshou, the window painting
    /// the group [o+2] - 0x20 names.
    #[test]
    fn kd_led_matrix_follows_the_driver() {
        let m = crate::models::MODELS.iter().find(|m| m.key == "k617-rgb").unwrap();
        let kb = m.kb.unwrap();
        assert_eq!(kb.gaoshou_keys.len(), 5);
        let d = kd_default_colours(kb);
        assert_eq!(d.len(), 5 * MATRIX);
        let w = kb.keys.iter().find(|k| matches!(kb.func(k.default), KFunc::Key { usage: 0x1a, mods: 0 })).unwrap();
        let q = kb.keys.iter().find(|k| matches!(kb.func(k.default), KFunc::Key { usage: 0x14, mods: 0 })).unwrap();
        // group 0 (GaoshouKey1 = 57,41,53,44,..): W lit, Q not; group 1 lists Q
        assert_eq!(d[w.matrix as usize], kb.gaoshou_colour);
        assert_eq!(d[q.matrix as usize], 0);
        assert_eq!(d[MATRIX + q.matrix as usize], kb.gaoshou_colour);
        let mut c = KbConfig::new(vec![0; kb.glen as usize], vec![0; MATRIX]);
        c.colours = d;
        let at = |hw| kb.leds.iter().position(|l| l.hw == hw).unwrap();
        c.set_mode(kb, at(21), kb.custom_index());
        assert_eq!(&c.general[8 + 4..8 + 7], &[1, 21, 0x20]);
        assert_eq!(c.colour_base(kb), 0);
        c.set_p(4 + 2, 0x22);
        assert_eq!(c.colour_base(kb), 2 * MATRIX);
        c.colours[2 * MATRIX + q.matrix as usize] = 0x123456;
        let b = kd_led_matrix(kb, &c);
        assert_eq!(b.len(), 0x800);
        let at = |k: usize, g: usize| b[(kb.gaoshou_planes[k] as usize + 3 * g) * 0x7e + q.matrix as usize];
        assert_eq!((at(0, 2), at(1, 2), at(2, 2)), (0x12, 0x34, 0x56));
        let (r, g, bl) = ((kb.gaoshou_colour >> 16) as u8, (kb.gaoshou_colour >> 8) as u8, kb.gaoshou_colour as u8);
        assert_eq!((at(0, 1), at(1, 1), at(2, 1)), (r, g, bl));
        assert_eq!((at(0, 0), at(1, 0), at(2, 0)), (0, 0, 0));
        assert!(b[15 * 0x7e..].iter().all(|&x| x == 0));
    }

    /// OemDrv de31fe08 (K607P-KBS) puts the COLORREF's byte 2 in a group's first plane and sends
    /// the matrix only in the custom mode; 6993c8ef (K618-RGB) follows RGBIndex every Apply.
    #[test]
    fn oem_led_matrix_planes_follow_each_build() {
        let find = |k: &str| crate::models::MODELS.iter().find(|m| m.key == k).unwrap().kb.unwrap();
        let (k607, k618) = (find("k607p-kbs"), find("k618-rgb"));
        assert_eq!((k607.gaoshou_planes, k607.gaoshou_custom_only), ([2, 1, 0], true));
        assert_eq!((k618.gaoshou_planes, k618.gaoshou_custom_only), ([0, 1, 2], false));
        let key = k607.keys[0].matrix as usize;
        let mut c = KbConfig::new(vec![0; k607.glen as usize], vec![0; MATRIX]);
        c.colours = vec![u32::MAX; 5 * MATRIX];
        c.colours[key] = 0x112233;
        let b = kd_led_matrix(k607, &c);
        assert_eq!((b[key], b[0x7e + key], b[0xfc + key]), (0x33, 0x22, 0x11));
    }

    /// KeyboardDrv sets the general block's [o] for the LedOpt at Cfg GaoshouIndex: the
    /// Self-define (21) almost everywhere, LedOpt19 (hw 19) on the K568RGB-2.
    #[test]
    fn the_custom_mode_flag_follows_gaoshou_index() {
        let m = crate::models::MODELS.iter().find(|m| m.key == "k568rgb-2").unwrap();
        let kb = m.kb.unwrap();
        assert_eq!(kb.custom_hw(), Some(19));
        let at = |hw| kb.leds.iter().position(|l| l.hw == hw).unwrap();
        let mut c = KbConfig::new(vec![0; kb.glen as usize], vec![0; MATRIX]);
        c.set_mode(kb, at(19), kb.custom_index());
        assert_eq!(&c.general[8 + 4..8 + 6], &[1, 19]);
        c.set_mode(kb, at(21), kb.custom_index());
        assert_eq!(&c.general[8 + 4..8 + 6], &[0, 21]);
        let other = crate::models::MODELS.iter().find(|m| m.key == "k617-rgb").unwrap().kb.unwrap();
        assert_eq!(other.custom_hw(), Some(21));
    }

    /// K729RGB-M per-key colours: R G B at each key's slot, the table written whole with 0b at
    /// profile << 9 once one changed.
    #[test]
    fn mg_key_colours_follow_the_driver() {
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.mg).unwrap();
        assert!(kb.paints_keys() && kb.leds[kb.custom_index().unwrap()].hw == 0 && kb.off_hw() == 0xff);
        let mut t0 = vec![0u8; MG_TABLE];
        for (i, k) in kb.keys.iter().enumerate() {
            t0[3 * i..3 * i + 3].copy_from_slice(&k.default.to_le_bytes()[..3]);
        }
        let mut kc = vec![0u8; MG_COLOURS];
        kc[3..6].copy_from_slice(&[0xff, 0x80, 0x01]);
        let mut cur = mg_config(kb, &[0u8; MG], 1, &t0, &t0);
        mg_set_colours(kb, &mut cur, &kc);
        assert_eq!((cur.colours[kb.keys[1].matrix as usize], cur.colours[kb.keys[0].matrix as usize]), (0xff8001, 0));
        assert!(mg_packets(kb, &cur, &cur).unwrap().is_empty());
        let mut new = cur.clone();
        new.colours[kb.keys[2].matrix as usize] = 0x112233;
        let s = mg_packets(kb, &new, &cur).unwrap();
        assert_eq!(s.len(), 1);
        let w: Vec<(u8, u16, usize)> = s[0].iter().map(|(c, o, d)| (*c, *o, d.len())).collect();
        assert_eq!(w, (0..7).map(|i| (0xb, 0x200 + i * 0x38, if i == 6 { 0x30 } else { 0x38 })).collect::<Vec<_>>());
        let t: Vec<u8> = s[0].iter().flat_map(|w| w.2.clone()).collect();
        assert_eq!(&t[..9], &[0, 0, 0, 0xff, 0x80, 1, 0x11, 0x22, 0x33]);
    }

    /// A macro in the VIA buffer as the VIA app writes it (send_string: 01 02 / 01 03 keycode,
    /// 01 04 "ms|"), read back, and the buffer cut in 28-byte writes.
    #[test]
    fn via_macros_are_send_strings() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("x");
        m.steps = vec![st(Action::Down, "LShift", 0), st(Action::Down, "A", 0), st(Action::Delay, "", 120),
                       st(Action::Up, "A", 0), st(Action::Up, "LShift", 0), st(Action::Down, "Mouse Left", 0), st(Action::Up, "Mouse Left", 0)];
        let v = via_macro(12, &m).unwrap();
        assert_eq!(v, [1, 2, 0xe1, 1, 2, 4, 1, 4, b'1', b'2', b'0', b'|', 1, 3, 4, 1, 3, 0xe1, 1, 2, 0xd1, 1, 3, 0xd1, 0]);
        assert_eq!(via_macro(9, &m).unwrap()[20], 0xf4, "the old mouse keycodes");
        let back = via_unmacro(12, &v, 1);
        assert_eq!(back[0].steps, m.steps);
        m.loops = 2;
        assert_eq!(via_macro(12, &m).unwrap().len(), 2 * (v.len() - 1) + 1);
        m.mode = PlayMode::Toggle;
        assert!(via_macro(12, &m).is_none());
        m.mode = PlayMode::Loop;
        let ps = via_macro_packets(12, &[m.clone(), m.clone()], 16, 1024).unwrap();
        let total: usize = ps.iter().map(|p| p[3] as usize).sum();
        assert_eq!(total, 2 * via_macro(12, &m).unwrap().len());
        assert_eq!(&ps[1][..4], &[0x0f, 0, 28, 28]);
        assert!(via_macro_packets(12, &[m.clone(), m.clone()], 1, 1024).is_err());
        assert!(via_macro_packets(12, &[m], 16, 10).is_err());
        assert_eq!((via_macro_base(12), via_macro_base(11)), (0x7700, 0x5f12));
    }


    /// The xyui keyboards' macro slot as FUN_0040e580 sends it: `01 SLOT KEY TIMES`, two bytes
    /// an event, 28 reports of six bytes, the first `07 f1`, the rest `07 00`.
    #[test]
    fn xy_macro_slots_follow_the_driver() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("x");
        m.loops = 3;
        m.steps = vec![st(Action::Down, "LShift", 0), st(Action::Delay, "", 20), st(Action::Down, "A", 0), st(Action::Delay, "", 400),
                       st(Action::Up, "A", 0), st(Action::Up, "LShift", 0)];
        let b = xy_macro_block(2, 0x1e, Some(&m)).unwrap();
        assert_eq!(b[..12], [1, 2, 0x1e, 3, 0xe1, 2, 4, 0x28, 4, 0x81, 0xe1, 0x81]);
        assert!(b[12..].iter().all(|&x| x == 0));
        let r = xy_macro_reports(&b);
        assert_eq!(r.len(), 28);
        assert_eq!((r[0], r[1], r[27]), ([7, 0xf1, 1, 2, 0x1e, 3, 0xe1, 2], [7, 0, 4, 0x28, 4, 0x81, 0xe1, 0x81], [7, 0, 0, 0, 0, 0, 0, 0]));
        assert_eq!(xy_macro_block(5, 0, None).unwrap()[..4], [1, 5, 0, 0]);
        m.mode = PlayMode::WhileHeld;
        assert!(xy_macro_block(1, 4, Some(&m)).is_none());
        m.mode = PlayMode::Loop;
        m.steps = (0..XY_MACRO_EVENTS + 1).map(|i| st(if i % 2 == 0 { Action::Down } else { Action::Up }, "B", 0)).collect();
        assert!(xy_macro_block(1, 4, Some(&m)).is_none());
        m.steps.pop();
        assert_eq!(xy_macro_block(1, 4, Some(&m)).unwrap()[XY_MACRO_BLOCK - 2], 5);
        // a key bound to a macro on an xyui keyboard, each with a slot of its own
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.xy && !k.st && k.keys.len() > 20).unwrap();
        let mut c = KbConfig::blank(kb);
        for k in kb.keys.iter().take(XY_MACRO_SLOTS) {
            c.set_macro(k.matrix as usize, &Macro::new("same"));
        }
        assert_eq!(xy_macro_keys(kb, &c).unwrap().len(), XY_MACRO_SLOTS);
        assert!(xy_packets(kb, &c, &[XY_PALETTE; 2]).iter().all(|p| p[1] != 0xfa || p[4] == 0), "a macro key is no simple slot");
        c.set_macro(kb.keys[XY_MACRO_SLOTS].matrix as usize, &Macro::new("one more"));
        assert!(xy_macro_keys(kb, &c).is_err());
    }


    include!("hs_driver_macros.in");

    /// FUN_004398b0 run on random libraries (keys, modifiers, mouse buttons, the wheel, system
    /// keys, delays past the 12 bits, names kept and dropped), against `hs_area`, and back.
    #[test]
    fn the_macro_area_is_the_drivers_own() {
        for (n, (names, lib, sizes, want)) in DRIVER_AREAS.iter().enumerate() {
            let lib: Vec<HsMacro> = lib
                .iter()
                .map(|(name, cycles, ev)| HsMacro { name: name.to_string(), cycles: *cycles, events: ev.iter().map(|&(d, p, u, r)| hs_event(d, p, u, r)).collect() })
                .collect();
            assert_eq!(hs_area_sizes(&lib), *sizes, "case {n}");
            let a = hs_area(&lib, *names);
            let hex: String = a.iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(hex, *want, "case {n}");
            let back = hs_parse_area(&a).unwrap();
            assert_eq!(back.len(), lib.len());
            for (x, y) in back.iter().zip(&lib) {
                assert_eq!((&x.events, x.cycles), (&y.events, y.cycles), "case {n}");
                if *names {
                    assert_eq!(x.name, y.name, "case {n}");
                }
            }
        }
    }

    /// A window macro into the library and back; one already there by name keeps its place, and
    /// its bytes when the window did not change it; the keys get [05 01 place].
    #[test]
    fn hidserv_macros_keep_the_library() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("Burst");
        m.loops = 3;
        m.steps = vec![st(Action::Down, "LShift", 0), st(Action::Delay, "", 120), st(Action::Down, "A", 0), st(Action::Up, "A", 0),
                       st(Action::Up, "LShift", 0), st(Action::Down, "Mouse Middle", 0), st(Action::Up, "Mouse Middle", 0)];
        let h = hs_macro(&m).unwrap();
        assert_eq!(h.events[..2], [[0x00, 0xa0, 1, 2], [0x0c, 0xa0, 2, 4]]);
        assert_eq!(h.events[4..], [[0x00, 0x90, 1, 4], [0x00, 0x10, 1, 4]]);
        assert_eq!(hs_unmacro(0, &h).steps, m.steps);
        // a wheel event the window has no step for: the macro is left byte for byte
        let other = HsMacro { name: String::new(), cycles: 0, events: vec![hs_event(30, 2, 0xf4, false), hs_event(0, 7, 4, false)] };
        let lib = vec![other.clone(), h.clone()];
        let read: Vec<Macro> = lib.iter().enumerate().map(|(n, x)| hs_unmacro(n, x)).collect();
        assert_eq!(read[0].name, "Macro1");
        let (out, ids) = hs_library(&lib, &[read[1].clone(), read[0].clone()]).unwrap();
        assert_eq!((out, ids), (lib.clone(), vec![1, 0]));
        let mut changed = m.clone();
        changed.loops = 5;
        let (out, ids) = hs_library(&lib, &[Macro::new("new one"), changed]).unwrap();
        assert_eq!((out.len(), ids), (3, vec![2, 1]));
        assert_eq!((out[0].clone(), out[1].cycles), (other, 5));
        m.mode = PlayMode::WhileHeld;
        assert!(hs_library(&lib, &[m]).is_err());
        let a = hs_fit(&lib, 1024).unwrap();
        assert_eq!(a[6], 1);
        let (full, bare) = hs_area_sizes(&lib);
        assert_eq!(hs_fit(&lib, full - 1).unwrap()[6], 0, "the names go first");
        assert!(hs_fit(&lib, bare - 1).is_err());
        // the key table entry
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.hs.is_some()).unwrap();
        assert_eq!(kb.func(kb.code(&KFunc::Macro(2))), KFunc::Macro(2));
        let mut c = KbConfig::blank(kb);
        let key = kb.keys.iter().find(|k| hs_slot(k.matrix).is_some()).unwrap();
        c.matrix[key.matrix as usize] = macro_code(0);
        let p = hs_packets(kb, kb.hs.as_ref().unwrap(), &vec![0; HS_ENTRIES], &[], &c, &c, &[DEFAULT_PALETTE; 2], &[7], Some(&a));
        assert_eq!(&p[1][3..8], &[0x0a, 0x38, 0, 0, 0]);
        assert!(p.iter().any(|q| q[3] == 8 && q[8..].chunks(3).any(|e| e == [5, 1, 7])), "the key plays library macro 7");
    }

    mod byk {
        use super::super::*;
        include!("byk_driver_macros.in");

        /// StMacro_To_HdMacro of the K552-KR build run on random macros (keys it knows and keys
        /// it does not, modifiers, mouse buttons, delays past the 11 bits, records that
        /// overflow), against `byk_record`; the K779 / S177 and K671 builds give the same bytes,
        /// the K718 one too but for F13-F24, which it lacks.
        #[test]
        fn the_byk_record_is_the_drivers_own() {
            for (n, (ev, want)) in DRIVER_RECORDS.iter().enumerate() {
                let hex: String = byk_record(ev).0.iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(hex, *want, "case {n}");
            }
            for u in (0..=0xffu8).filter(|&u| byk_recordable(u) && !(0xe0..=0xe7).contains(&u)) {
                assert!(USAGES.contains(&u), "{u:#04x} is not in the driver's table");
            }
            for &u in USAGES.iter().filter(|&&u| !(0x68..=0x73).contains(&u)) {
                assert!(byk_recordable(u), "{u:#04x}");
            }
        }

        /// Game mode on a custom group: report 11 is the group's number and 7 / 0 a key, and
        /// report 10 carries the group; on one of the firmware's groups nothing is painted.
        #[test]
        fn byk_game_groups_follow_the_driver() {
            let kb = crate::models::MODELS.iter().find(|m| m.name == "K718GB-R").and_then(|m| m.kb).unwrap();
            assert_eq!((kb.custom_hw(), kb.gaoshou_keys.len(), kb.paint_groups), (Some(2), 15, 0x7f00));
            let mut l = vec![0u8; BYK_LIGHT];
            l[..4].copy_from_slice(&[2, 1, 3, 5]);
            let mut c = byk_config(kb, vec![0; MATRIX], &l);
            c.colours = kd_default_colours(kb);
            assert_eq!(c.group(kb), 0);
            assert!(byk_game(kb, &c).is_none(), "group 1 is the firmware's");
            c.set_group(kb, 8);
            assert!(c.paints_group(kb));
            let k = kb.keys.iter().find(|k| k.matrix > 0).unwrap().matrix as usize;
            c.colours[8 * MATRIX + k] = 0x00ff00;
            let pkt = byk_game(kb, &c).unwrap();
            assert_eq!(pkt.len(), 1 + BYK_MATRIX);
            assert_eq!(&pkt[..2], &[11, 9]);
            assert_eq!(pkt[2 + k], 7);
            assert_eq!(pkt.iter().skip(2).filter(|&&b| b != 0).count(), 1);
            let cur = byk_config(kb, vec![0; MATRIX], &l);
            let pkt = byk_light(kb, &merged(kb, &cur, &c), &cur).unwrap();
            assert_eq!(pkt[..3], [10, 2, 9]);
            let other = kb.leds.iter().position(|m| m.hw == 1).unwrap();
            c.set_mode(kb, other, kb.custom_index());
            assert!(byk_game(kb, &c).is_none(), "not in game mode");
        }

        /// Report 10 read into the mode and its sliders, and written back with only the four
        /// bytes ApplySetting puts over it changed.
        #[test]
        fn byk_light_is_report_10_read_and_written_back() {
            let kb = crate::models::MODELS.iter().find(|m| m.name == "K552-KR").and_then(|m| m.kb).unwrap();
            assert!(kb.byk && !kb.leds.is_empty() && kb.leds.iter().all(|l| !l.color));
            let mut l: Vec<u8> = (0..BYK_LIGHT as u8).map(|b| b ^ 0x5a).collect();
            l[..4].copy_from_slice(&[3, 1, 2, 5]);
            let cur = byk_config(kb, vec![0; MATRIX], &l);
            let i = cur.mode(kb);
            assert_eq!(kb.leds[i].hw, 3);
            assert_eq!(cur.light(kb, i), Light { color: 0, speed: 3, bright: 5 });
            assert_eq!(byk_light(kb, &cur, &cur), None);
            let mut want = cur.clone();
            let j = kb.leds.iter().position(|m| m.hw == 5).unwrap();
            want.set_mode(kb, j, None);
            want.set_light(kb, j, Light { color: 0, speed: 0, bright: 1 });
            let pkt = byk_light(kb, &merged(kb, &cur, &want), &cur).unwrap();
            assert_eq!(pkt.len(), 1 + BYK_LIGHT);
            assert_eq!(pkt[..5], [10, 5, 1, 5, 1], "slider speed 1 is 6 - 1");
            assert_eq!(pkt[5..], l[4..], "the rest as the keyboard gave it");
        }

        /// The window's macros into the 0x780 bytes of report 12 and the keys' `02 ID-1 MODE N`.
        #[test]
        fn byk_macros_fill_report_12() {
            use crate::model::{Action, Macro, MacroStep, PlayMode};
            let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
            let mut m = Macro::new("Burst");
            m.loops = 3;
            m.steps = vec![st(Action::Down, "RShift", 0), st(Action::Delay, "", 1500), st(Action::Down, "A", 0), st(Action::Up, "A", 0),
                           st(Action::Up, "RShift", 0), st(Action::Down, "Mouse Middle", 0)];
            let (r, mode, count) = byk_macro(&m).unwrap();
            assert_eq!((mode, count), (1, 3));
            assert_eq!(r[..15], [0x16, 0xf1, 0x20, 0, 0, 4, 0x80, 0, 4, 0x80, 0xf0, 0x20, 0, 0, 0xf2]);
            m.steps[1].ms = 20480;
            assert!(byk_macro(&m).is_none(), "eleven bits of tens of ms");
            m.steps[1].ms = 0;
            m.steps.push(st(Action::Down, "F13", 0));
            assert!(byk_macro(&m).is_none(), "F13-F24: not in every build's table");
            let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.byk && k.mbuf == 4).unwrap();
            assert!(kb.takes_macros());
            let mut c = KbConfig::blank(kb);
            assert!(byk_macros(kb, &c).unwrap().0.is_none());
            for n in 0..4u8 {
                c.matrix[kb.keys[n as usize].matrix as usize] = kb.code(&KFunc::Macro(n));
                let mut x = Macro::new(&format!("m{n}"));
                x.mode = if n == 1 { PlayMode::WhileHeld } else { PlayMode::Loop };
                x.steps = vec![st(Action::Down, "B", 0), st(Action::Up, "B", 0)];
                c.macros.push(x);
            }
            let (area, matrix) = byk_macros(kb, &c).unwrap();
            let area = area.unwrap();
            assert_eq!(area.len(), 0x780);
            assert_eq!((area[0xc0..0xc6].to_vec(), area[0x300]), (vec![0, 0, 5, 0x80, 0, 5], 0));
            assert_eq!(matrix[kb.keys[1].matrix as usize].to_le_bytes(), [2, 1, 2, 0]);
            assert_eq!(matrix[kb.keys[3].matrix as usize].to_le_bytes(), [2, 3, 1, 1]);
            c.matrix[kb.keys[4].matrix as usize] = macro_code(4);
            c.macros.push(Macro::new("fifth"));
            assert!(byk_macros(kb, &c).is_err(), "four buffers on this keyboard");
        }
    }

    include!("kd_driver_macros.in");

    /// StMacro_To_HdMacro of the K652RGB-PRO build run on random macros (keys it knows and keys
    /// it does not, short and long delays, delays past 16 bits, play counts of 0 and past 255,
    /// records that overflow), against `kd_record`; the 38 other builds of the 0x88-byte block
    /// give the same bytes but K598P's, which records the right-hand modifiers as left ones.
    #[test]
    fn the_macro_record_is_the_drivers_own() {
        for (n, (count, ev, want)) in DRIVER_RECORDS.iter().enumerate() {
            let ev: Vec<(u8, bool, u32)> = ev.iter().map(|&(u, p, d)| (u, p != 0, d)).collect();
            let hex: String = kd_record(*count, &ev, false).0.iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(hex, *want, "case {n}");
        }
        for &(_, u) in VK_USAGE.iter() {
            assert!(kd_recordable(u) || (0xf0..=0xf2).contains(&u), "{u:#04x}");
        }
        for u in (0..=0xff).filter(|&u| kd_recordable(u)) {
            assert!(VK_USAGE.iter().any(|&(_, x)| x == u), "{u:#04x} is not in the driver's table");
        }
        assert_eq!(kd_record(1, &[(0xe7, true, 10)], true).0[3], 0xe3);
    }

    /// The window's macros into the blocks of eight records and the keys' `10 00 MODE ID-1`.
    #[test]
    fn keyboarddrv_macros_go_by_buffer_id() {
        use crate::model::{Action, Macro, MacroStep, PlayMode};
        let st = |action, key: &str, ms| MacroStep { action, key: key.into(), ms };
        let mut m = Macro::new("Burst");
        m.loops = 3;
        m.steps = vec![st(Action::Down, "LShift", 0), st(Action::Delay, "", 300), st(Action::Down, "A", 0), st(Action::Up, "A", 0),
                       st(Action::Up, "LShift", 0), st(Action::Down, "Mouse Left", 0), st(Action::Up, "Mouse Left", 0)];
        let (r, mode) = kd_macro(&m, false).unwrap();
        assert_eq!(mode, 1);
        assert_eq!(r[..16], [0, 3, 3, 0xe1, 0, 3, 0, 3, 3, 4, 0x83, 4, 0x83, 0xe1, 3, 0xf0]);
        assert_eq!(r[16..18], [0x83, 0xf0]);
        m.mode = PlayMode::WhileHeld;
        assert_eq!(kd_macro(&m, false).unwrap().1, 2);
        m.steps = vec![st(Action::Down, "A", 0); 70];
        assert!(kd_macro(&m, false).is_none(), "63 events fill the record");
        let kb = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.mbuf == 12).unwrap();
        assert!(kb.takes_macros());
        let mut c = KbConfig::blank(kb);
        let (blocks, _) = kd_macros(kb, &c).unwrap();
        assert!(blocks.is_empty());
        for (n, k) in kb.keys.iter().take(9).enumerate() {
            c.matrix[k.matrix as usize] = macro_code(n as u8);
            let mut x = Macro::new(&format!("m{n}"));
            x.mode = if n == 1 { PlayMode::Toggle } else { PlayMode::Loop };
            x.steps = vec![st(Action::Down, "B", 0), st(Action::Up, "B", 0)];
            c.macros.push(x);
        }
        let (blocks, matrix) = kd_macros(kb, &c).unwrap();
        assert_eq!(blocks.iter().map(|b| (b.0, b.1.len())).collect::<Vec<_>>(), [(0xdc, 0x400), (0xe0, 0x400)]);
        assert_eq!(blocks[1].1[..6], [0, 1, 3, 5, 0x83, 5]);
        assert_eq!(matrix[kb.keys[1].matrix as usize].to_le_bytes(), [0x10, 0, 4, 1]);
        assert_eq!(matrix[kb.keys[8].matrix as usize].to_le_bytes(), [0x10, 0, 1, 8]);
        for n in 9..13 {
            c.matrix[kb.keys[n].matrix as usize] = macro_code(n as u8);
            c.macros.push(Macro::new("more"));
        }
        assert!(kd_macros(kb, &c).is_err(), "13 macros, 12 buffers");
        let none = crate::models::MODELS.iter().filter_map(|m| m.kb).find(|k| k.mbuf == 0 && k.via.is_none() && !k.xy && k.hs.is_none() && k.glen == 0xfe).unwrap();
        assert!(!none.takes_macros());
    }

}
