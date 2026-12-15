//! The M998-ULT's screen (dock software 1.0.0.5: DeviceDriver.exe + BYDUI.dll with its .pdb;
//! tools/re/fleet/NOTES.md "BYDUI mice: the screen"). A second HID interface of the same USB
//! device, usage page 0xff06 usage 1 with a 64-byte output report 9 (DriverComm::EnumerateDevice),
//! takes 65-byte writes (DriverComm::SendTFTFeatureReport, hid_write):
//!   09 50 CHK 3a CMD DATA..   CHK = sum of bytes 3..63
//! each followed by a 1 ms pause (config.ini [DELAY] TIME) and, when the write fails, sent again
//! after 100 ms, 3 times at most (SendDeviceTFTData). Commands (DeviceMainDlg):
//!   b2  mode (Trd_SetTFTMode): byte 5 = 0 boot animation, 1 system information
//!   b1  clock (Trd_SetTimeSyns): bytes 7..13 = year % 2000, month, day, hour, minute, second,
//!       day of week (0 Sunday)
//!   a0 / a3 / a1  animation (SetLCDRGB565Data): a0 with byte 6 = frames and byte 8 = the delay,
//!       then per frame f every 56 bytes of its image as a3 with byte 5 = f and bytes 6..7 = the
//!       piece's number (big endian) from byte 8, then a1 with the same bytes as a0
//! A frame is 240 x 135 pixels, RGB565 big endian, rows from the top (LCDViewList::
//! GetImageRGB565Data), drawn on black and fitted the way LCDViewList::GetImageRect does.

use std::path::Path;

use crate::device::{Device, Found};

pub const WIDTH: u32 = 240;
pub const HEIGHT: u32 = 135;
/// m_gif_maxframes
pub const MAX_FRAMES: usize = 150;
/// The delay the driver starts from (its "All Frames Delay" box).
pub const DEFAULT_DELAY: u8 = 100;
const LEN: usize = 65;
const PIECE: usize = 0x38;
/// The driver's work buffer: what follows the last piece of a frame is read from it.
const BUFFER: usize = 0x1c300;

/// The report for `cmd`, `data` from byte 5, with its checksum.
pub fn packet(cmd: u8, data: &[u8]) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[..5].copy_from_slice(&[9, 0x50, 0, 0x3a, cmd]);
    p[5..5 + data.len()].copy_from_slice(data);
    p[2] = p[3..LEN - 1].iter().fold(0u8, |s, &b| s.wrapping_add(b));
    p
}

pub fn mode(system: bool) -> [u8; LEN] {
    packet(0xb2, &[system as u8])
}

/// The clock: `t` = year, month, day, hour, minute, second, day of week (0 Sunday).
pub fn clock(t: [u16; 7]) -> [u8; LEN] {
    let [y, mo, d, h, mi, s, w] = t;
    packet(0xb1, &[0, 0, (y % 2000) as u8, mo as u8, d as u8, h as u8, mi as u8, s as u8, w as u8])
}

/// The model has the screen: the M998-ULT, whose dock software is the one decoded here.
pub fn has(m: &crate::models::Model) -> bool {
    m.key == "m998-ult"
}

/// The local time the way GetLocalTime gives it.
pub fn now() -> [u16; 7] {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    [tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec, tm.tm_wday].map(|v| v as u16)
}

/// Where an image of `w` x `h` lands on the screen (x, y, width, height): unscaled when it fits,
/// otherwise scaled down to the screen's width or height, the width when it is wider than 1.69
/// to 1 (LCDViewList::GetImageRect, whose 1.69 is not the screen's 16 to 9).
pub fn fit(w: u32, h: u32) -> (u32, u32, u32, u32) {
    let (rw, rh) = (WIDTH as i64, HEIGHT as i64);
    let (w, h) = (w.max(1) as i64, h.max(1) as i64);
    let (nw, nh) = if w <= rw && h <= rh {
        (w, h)
    } else if w > rw && (h <= rh || w as f64 / h as f64 > 1.69) {
        (rw, rw * h / w)
    } else {
        (rh * w / h, rh)
    };
    (((rw - nw) / 2) as u32, ((rh - nh) / 2) as u32, nw as u32, nh as u32)
}

/// One frame as the screen takes it: `img` fitted on black, RGB565 big endian.
pub fn frame(img: &image::RgbaImage) -> Vec<u8> {
    let (x, y, w, h) = fit(img.width(), img.height());
    let img = match (w, h) == img.dimensions() {
        true => img.clone(),
        false => image::imageops::resize(img, w, h, image::imageops::FilterType::Triangle),
    };
    let mut out = vec![0u8; (WIDTH * HEIGHT * 2) as usize];
    for (px, py, p) in img.enumerate_pixels() {
        let a = p[3] as u32;
        let [r, g, b] = [0, 1, 2].map(|i| (p[i] as u32 * a / 255) as u16);
        let v = (r & 0xf8) << 8 | (g & 0xfc) << 3 | b >> 3;
        let at = (((py + y) * WIDTH + px + x) * 2) as usize;
        out[at..at + 2].copy_from_slice(&v.to_be_bytes());
    }
    out
}

/// Every report of an animation, in order. At most `MAX_FRAMES` frames are sent, like the driver.
pub fn animation(frames: &[Vec<u8>], delay: u8) -> Vec<[u8; LEN]> {
    let frames = &frames[..frames.len().min(MAX_FRAMES)];
    let head = [0, frames.len() as u8, 0, delay];
    let mut out = vec![packet(0xa0, &head)];
    let size = (WIDTH * HEIGHT * 2) as usize;
    let mut buf = vec![0u8; BUFFER];
    for (f, img) in frames.iter().enumerate() {
        buf.fill(0);
        buf[..size.min(img.len())].copy_from_slice(&img[..size.min(img.len())]);
        for n in 0..size / PIECE + 1 {
            let mut data = vec![f as u8, (n >> 8) as u8, n as u8];
            data.extend_from_slice(&buf[n * PIECE..n * PIECE + PIECE]);
            let mut p = packet(0xa3, &data);
            // the driver copies 64 bytes into the 65-byte report: the last one is the first
            // byte of the next piece, after the checksum is taken
            p[LEN - 1] = buf[(n + 1) * PIECE];
            out.push(p);
        }
    }
    out.push(packet(0xa1, &head));
    out
}

/// The frames of an image file: every frame of a GIF, otherwise the one image.
pub fn load(path: &Path) -> Result<Vec<Vec<u8>>, String> {
    use image::AnimationDecoder;
    let err = |e: image::ImageError| format!("{}: {e}", path.display());
    let gif = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?.starts_with(b"GIF8");
    if gif {
        let r = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?);
        let frames = image::codecs::gif::GifDecoder::new(r).map_err(err)?.into_frames().collect_frames().map_err(err)?;
        return Ok(frames.iter().map(|f| frame(f.buffer())).collect());
    }
    Ok(vec![frame(&image::open(path).map_err(err)?.to_rgba8())])
}

/// The screen's interface: the hidraw node of the same USB device declaring usage page 0xff06,
/// usage 1.
pub fn find(found: &Found) -> Option<Found> {
    let usb = std::fs::canonicalize(&found.usb).ok()?;
    let mut nodes: Vec<_> = std::fs::read_dir("/sys/class/hidraw").ok()?.flatten().map(|e| e.path()).collect();
    nodes.sort();
    nodes.into_iter().find_map(|n| {
        let dev = std::fs::canonicalize(n.join("device")).ok()?;
        let rd = std::fs::read(n.join("device/report_descriptor")).ok()?;
        let name = n.file_name()?;
        (dev.starts_with(&usb) && crate::hid::Desc::of(&rd).decl(0xff06, 1))
            .then(|| Found { hidraw: Path::new("/dev").join(name), ..found.clone() })
    })
}

/// Sends `reports` the way SendDeviceTFTData does.
pub fn send(d: &Device, reports: &[[u8; LEN]], mut progress: impl FnMut(usize)) -> std::io::Result<()> {
    for (i, p) in reports.iter().enumerate() {
        let mut tries = 0;
        while let Err(e) = d.write_report(p) {
            tries += 1;
            if tries == 3 {
                return Err(e);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
        progress(i + 1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_the_drivers() {
        let p = mode(true);
        assert_eq!(&p[..6], &[9, 0x50, 0xed, 0x3a, 0xb2, 1]);
        assert!(p[6..].iter().all(|&b| b == 0));
        let p = clock([2026, 12, 15, 9, 30, 5, 2]);
        assert_eq!(&p[3..14], &[0x3a, 0xb1, 0, 0, 26, 12, 15, 9, 30, 5, 2]);
        assert_eq!(p[2], p[3..64].iter().fold(0u8, |s, &b| s.wrapping_add(b)));
    }

    #[test]
    fn images_fit_like_the_driver() {
        assert_eq!(fit(240, 135), (0, 0, 240, 135));
        assert_eq!(fit(100, 50), (70, 42, 100, 50));
        // wider than the screen, short enough: to the width
        assert_eq!(fit(480, 100), (0, 42, 240, 50));
        // taller: to the height
        assert_eq!(fit(200, 270), (70, 0, 100, 135));
        // both too big: 1.69 decides
        assert_eq!(fit(480, 270), (0, 0, 240, 135));
        assert_eq!(fit(400, 270), (20, 0, 200, 135));
        assert_eq!(fit(1000, 270), (0, 35, 240, 64));
    }

    #[test]
    fn pixels_are_rgb565_big_endian() {
        let mut img = image::RgbaImage::new(WIDTH, HEIGHT);
        img.put_pixel(0, 0, image::Rgba([0xff, 0, 0, 0xff]));
        img.put_pixel(1, 0, image::Rgba([0, 0xff, 0, 0xff]));
        img.put_pixel(2, 0, image::Rgba([0, 0, 0xff, 0xff]));
        img.put_pixel(0, 1, image::Rgba([0xff, 0xff, 0xff, 0]));
        let f = frame(&img);
        assert_eq!(&f[..6], &[0xf8, 0, 0x07, 0xe0, 0, 0x1f]);
        assert_eq!(&f[480..482], &[0, 0]);
    }

    #[test]
    fn animations_are_the_drivers() {
        let a: Vec<u8> = (0..WIDTH * HEIGHT * 2).map(|i| i as u8).collect();
        let r = animation(&[a.clone(), a], 100);
        let pieces = (WIDTH * HEIGHT * 2) as usize / PIECE + 1;
        assert_eq!(pieces, 1158);
        assert_eq!(r.len(), 2 + 2 * pieces);
        assert_eq!(&r[0][4..9], &[0xa0, 0, 2, 0, 100]);
        assert_eq!(&r[r.len() - 1][4..9], &[0xa1, 0, 2, 0, 100]);
        let p = &r[1 + pieces + 300];
        assert_eq!(&p[4..9], &[0xa3, 1, 1, 0x2c, (300 * PIECE) as u8]);
        assert_eq!(p[64], ((301 * PIECE) % 256) as u8);
        assert_eq!(p[2], p[3..64].iter().fold(0u8, |s, &b| s.wrapping_add(b)));
        // the last piece: 8 bytes of image, then the buffer's zeros
        let p = &r[pieces];
        assert_eq!(&p[5..8], &[0, 4, 0x85]);
        assert!(p[16..].iter().all(|&b| b == 0));
        assert_eq!(animation(&vec![vec![]; 200], 1)[0][6], 150);
    }

    #[test]
    fn gifs_give_every_frame() {
        let dir = std::env::temp_dir().join(format!("dragonize-tft-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.gif");
        let mut enc = image::codecs::gif::GifEncoder::new(std::fs::File::create(&path).unwrap());
        for c in [[0xff, 0, 0, 0xff], [0, 0, 0xff, 0xff]] {
            enc.encode_frame(image::Frame::new(image::RgbaImage::from_pixel(240, 135, image::Rgba(c)))).unwrap();
        }
        drop(enc);
        let f = load(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(f.len(), 2);
        assert_eq!((&f[0][..2], &f[1][..2]), (&[0xf8, 0][..], &[0, 0x1f][..]));
    }
}
