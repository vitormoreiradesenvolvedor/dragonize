//! One command that collects everything a device report needs, so nobody has to be asked for it
//! in rounds.
//!
//! Every answer in issue #2 cost its reporter a round trip: the diagnosis, then the blocks, then
//! the blocks again after a change, then questions about what he had pressed in between. Most of
//! that is not a question at all, it is a second reading, and the program can take it itself.
//!
//! So this prints the machine, every supported device plugged into it, each one's blocks with
//! what is decoded of them spelled out, **the same block read a second time** so a header that
//! moves on its own is visible without anyone being asked whether they touched the keyboard, and
//! the block kept before the last write against what the device holds now.
use crate::device::{self, Device};

/// The bytes at which two readings of the same block differ.
fn moved(a: &[u8], b: &[u8]) -> Vec<(usize, u8, u8)> {
    (0..a.len().min(b.len()))
        .filter(|&i| a[i] != b[i])
        .map(|i| (i, a[i], b[i]))
        .collect()
}

fn diff_into(o: &mut String, label: &str, a: &[u8], b: &[u8]) {
    let d = moved(a, b);
    if a.len() != b.len() {
        o.push_str(&format!("{label}: {} bytes against {}\n", a.len(), b.len()));
        return;
    }
    if d.is_empty() {
        o.push_str(&format!("{label}: every byte the same\n"));
        return;
    }
    o.push_str(&format!("{label}: {} bytes differ\n", d.len()));
    for (i, x, y) in d {
        o.push_str(&format!("  byte {i}: {x:02x} -> {y:02x}\n"));
    }
}

/// What one device can be asked without being written to.
fn device_report(o: &mut String, d: &Device) {
    let f = &d.found;
    // the id is the model's, which for a device on its dongle is the id of its cable: saying
    // "K585-PRO (258a:010c, /dev/hidraw6)" of a 3554:fa09 dongle reads as a plain error
    o.push_str(&format!(
        "\n=== {} ({:04x}:{:04x}{}, {}) ===\n",
        f.model.name,
        f.model.vid,
        f.model.pid,
        match f.dongle().is_some() {
            true => " reached over its 2.4 GHz dongle, which has an id of its own",
            false => "",
        },
        d.path.display()
    ));

    // the password twice: the one the selector itself reads when it builds its list, and the
    // one this report reads knowing the protocol. The selector offers every keyboard of the id
    // when its own read comes back empty, which is why a reporter sees nineteen candidates on
    // the cable and two on the dongle, so a disagreement between these two lines is the answer
    // (issue #2)
    o.push_str(&format!(
        "the password the selector reads: {}\n",
        match crate::kbd::psd(d) {
            Some(p) => p.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "),
            None => "no answer, so the selector lists every keyboard of this id".to_string(),
        }
    ));

    if let Some(p) = crate::g5::psd_any(d) {
        o.push_str(&format!(
            "password: {}\n",
            p.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
        ));
        let named = crate::models::identify_kbds(f.model.vid, f.model.pid, p);
        o.push_str(&format!(
            "named by that password: {}\n",
            match named.is_empty() {
                true => "nothing in the registry".to_string(),
                false => named.iter().map(|m| m.name).collect::<Vec<_>>().join(", "),
            }
        ));
    }

    match f.dongle() {
        Some(kind) => o.push_str(&crate::dg::dump(d, kind)),
        None if f.g5().is_some() => o.push_str(&crate::g5::dump(d)),
        None => o.push_str("this device does not speak a protocol this report can read\n"),
    }

    // the two readings that replace the questions
    let Ok(first) = crate::g5::read_cfg(d) else { return };
    o.push_str("\nthe configuration block, read a second time. Anything that differs here moved \
                without being written to, which is worth knowing before it is blamed on a write.\n");
    match crate::g5::read_cfg(d) {
        Ok(second) => diff_into(o, "the two readings", &first, &second),
        Err(e) => o.push_str(&format!("the second reading failed: {e}\n")),
    }

    let keep = crate::g5::kept_block(f.model);
    match std::fs::read(&keep) {
        Ok(b) => {
            o.push_str(&format!("\nthe block kept before the last write ({})\n", keep.display()));
            diff_into(o, "against what the device holds now", &b, &first);
        }
        Err(_) => o.push_str("\nno block kept: nothing has been written to this device by this app\n"),
    }
}

/// Everything, for pasting into one comment.
pub fn report() -> String {
    let mut o = String::new();
    o.push_str(&format!("Dragonize {}\n", env!("CARGO_PKG_VERSION")));
    o.push_str(&device::diagnose());
    o.push_str(&crate::daemon::status());
    o.push('\n');

    let found = device::scan();
    if found.is_empty() {
        o.push_str("\nno supported device connected\n");
        return o;
    }
    // one section per device. scan() offers a Found for every model a vid:pid could be, and
    // the report opened each of them: a reporter with an ambiguous keyboard pasted seventeen
    // readings of the one device, which is the opposite of the point (issue #2)
    let mut seen = std::collections::HashSet::new();
    for f in found.iter().filter(|f| seen.insert(f.hidraw.clone())) {
        match Device::open(f) {
            Ok(d) => device_report(&mut o, &d),
            Err(e) => o.push_str(&format!("\n=== {} ===\ncould not be opened: {e}\n", f.model.name)),
        }
    }
    o
}
