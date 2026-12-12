#!/usr/bin/env python3
"""One HidServ keyboard entry built from its package *and the keyboard itself*, for a model
whose package keeps only part of its default key table (gen_hidserv.py fills those gaps from
the fullest table it has, which needs the rest of the fleet).

    gen_hidserv_live.py PACKAGE_DIR TABLE.bin PHOTO.png KBNN

PACKAGE_DIR is an unpacked InstallShield payload (Files1/, DefaultComponent/). TABLE.bin is
`dragonize --device-dump`'s key table, 0x7e entries of 3 bytes, as the keyboard answers it:
slot `s` of that table is entry `8 + s // 6 * 8 + s % 6` of a package table, which is what
`Key::matrix` counts in and `kbd::hs_slot` inverts. Prints the models_data.rs block.
"""
import pathlib
import re
import sys

from PIL import Image

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from gen_hidserv import COLOUR, COLOURFUL, MOD_SC, SET1, SKIP_MODES, SPEED, ini, section  # noqa: E402

ENTRIES = 0x7e


def main():
    pkg, dump, out_photo, name = (pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]),
                                  pathlib.Path(sys.argv[3]), sys.argv[4])
    raw = dump.read_bytes()
    live = [raw[i] | raw[i + 1] << 8 | raw[i + 2] << 16 for i in range(0, 3 * ENTRIES, 3)]
    # the function an entry carries -> the slot holding it, first one wins
    by_code = {}
    for s, v in enumerate(live):
        by_code.setdefault(v, s)

    keys, missed = [], []
    body = section(ini(pkg / 'Files1' / 'Main.ini'), 'BUTTONINFO')
    for m in re.finditer(r'^\s*KEY_([0-9A-Fa-f]{3})\s*=\s*(-?\d+)\s*,\s*(-?\d+)\s*,\s*(\d+)\s*,\s*(\d+)', body, re.M):
        k = int(m.group(1), 16)
        sc = (k & 0x7f) | (0x100 if k & 0x80 else 0)
        # a plain key is `02 02 <usage>`, a modifier `02 01 <bit>` (gen_hidserv.entry_sc)
        cand = [0x0202 | u << 16 for u in (SET1.get(sc),) if u is not None]
        cand += [0x0102 | b << 16 for b, s2 in MOD_SC.items() if s2 == sc]
        code = next((c for c in cand if c in by_code), None)
        if code is None:
            missed.append(m.group(1))
            continue
        x, y, w, h = (int(m.group(j)) for j in range(2, 6))
        if w <= 1 or h <= 1:
            continue  # 1,1,1,1: a key of the firmware's matrix this model does not have
        s = by_code.pop(code)
        keys.append(dict(x=x, y=y, w=w, h=h, matrix=8 + s // 6 * 8 + s % 6, default=code))
    keys.sort(key=lambda k: (k['y'] // 8, k['x']))

    im = Image.open(pkg / 'Files1' / 'main_normal.jpg').convert('RGB')
    mg = 14
    x0, y0 = max(0, min(k['x'] for k in keys) - mg), max(0, min(k['y'] for k in keys) - mg)
    x1 = min(im.width, max(k['x'] + k['w'] for k in keys) + mg)
    y1 = min(im.height, max(k['y'] + k['h'] for k in keys) + mg)
    crop = im.crop((x0, y0, x1, y1))
    # the window draws the photo at its own size, centred in a pane of about 700 by 280
    f = min(1.0, 700 / crop.width, 280 / crop.height)
    if f < 1.0:
        crop = crop.resize((round(crop.width * f), round(crop.height * f)), Image.LANCZOS)
    crop.save(out_photo)
    for k in keys:
        k['x'] = round((k['x'] - x0) * f)
        k['y'] = round((k['y'] - y0) * f)
        k['w'] = round(k['w'] * f)
        k['h'] = round(k['h'] * f)

    leds = []
    for m in re.finditer(r'^\s*(\d+)\s*=(.*)$', section(ini(pkg / 'DefaultComponent' / 'Lang0409.ini'), 'MODE'), re.M):
        n = int(m.group(1))
        # mode 20 is the per-key one, which gen_hidserv skips: dragonize edits its colours
        # (kbd::hs_colour, read off a K552), so it is kept here
        if 0 < n < 0x20 and (n == 20 or n not in SKIP_MODES):
            leds.append((n, m.group(2).replace('　', ' ').strip()))

    rust = lambda b: 'true' if b else 'false'
    print(f'// {len(keys)} keys, {len(leds)} modes, photo {crop.width}x{crop.height}, {len(missed)} keys of Main.ini '
          f'not in the keyboard table: {" ".join(missed)}', file=sys.stderr)
    print(f'static {name}: Kbd = Kbd {{ glen: {8 + 0x16 + 2 * len(leds):#x}, pro: 0x0, key: 0x0, rgb: 0x0, led_off: 4, '
          'byk: false, xy: false, via: None, hs: Some(Hs { stride: 0x17a }), jl: None, du: false, st: false, '
          'mk: false, mg: false, mbuf: 0, mbuf_left: false, psd: [0x00, 0x00, 0x00, 0x00, 0x00, 0x00], light: &[0, 1, 2, 3, 4, 5], '
          f'speed: &[5, 4, 3, 2, 1, 0], rgbi: [0, 1, 2], random: 7, photo_w: {crop.width}, photo_h: {crop.height},')
    print('    keys: &[' + ', '.join(
        f'Key {{ x: {k["x"]}, y: {k["y"]}, w: {k["w"]}, h: {k["h"]}, matrix: {k["matrix"]}, default: {k["default"]:#08x} }}'
        for k in keys) + '],')
    print('    leds: &[' + ', '.join(
        f'LedOpt {{ hw: {n}, name: "{nm}", speed: {rust(n in SPEED)}, light: true, color: {rust(n in COLOUR)}, '
        f'random: {rust(n in COLOURFUL)}, rgb: false }}' for n, nm in leds) + '] };')


main()
