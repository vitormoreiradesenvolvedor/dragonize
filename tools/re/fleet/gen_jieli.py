#!/usr/bin/env python3
"""Jieli / Witmod keyboards (Qt app + witmodSdk.dll, 4a4c:e987 / e989) -> keyboard entries in
gen_kbd.py's format (proto "jl"), for gen_models.py --kbd. Usage: gen_jieli.py OUT.json

Per package (app/): images/hidImages/Keyboard_<firmware name>.png = the keyboards the build
serves (the name the keyboard answers to `01 0d`, CWitmodHid_GetHidAndFirmwareInfoStu), the
photo; the layout is the qrc resource images/configDir/KeyInfo_<name>.config (extracted by
tools/re/fleet/qrcnames.py + qrctree.py into emu/jl/<exe sha1[:10]>/). The app stretches the
photo over a frame of its own size and puts the keys at PosX/PosY of that frame: the frame is
SizeWidth x SizeHeight of the firmware's entry in witmodSdk.dll's hidInfoList, or, where that is
0 x 0, the size the app's own table gives (FUN_005732d0). Protocol: kbd.rs `jl_*`, NOTES.md
"Jieli keyboards".
"""
import hashlib
import json
import pathlib
import re
import sys

from PIL import Image

R = pathlib.Path.home() / '.cache/redragon-all'

# ledType codes and names of the lighting page (FUN_004e5880 "LightsConfig->NextItem"), UI order
MODES = [(0, 'Static'), (3, 'Neon'), (1, 'Breath'), (2, 'Wave'), (9, 'Twinkle'), (5, 'Snake'), (4, 'Radar'),
         (0xe, 'Auto Ripple'), (0xf, 'Striation'), (7, 'Aurora'), (8, 'Ripple'), (6, 'Reactive'), (0xb, 'Cross'),
         (0x10, 'Fireworks'), (0xc, 'Speed Respond'), (0xa, 'Custom')]
# per-key colours, written by kbd.rs jl_custom; Musical Rhythm (100) is driven by the PC's audio


# the frame of the firmwares hidInfoList leaves at 0 x 0 (FUN_005732d0, K617RGB-MP 2.06.01)
APP_FRAME = {'7153_AUSHERGB': (697, 250), '7153_AUSXHERGB': (697, 250), '7186_AUSHERGB': (708, 240),
             '7186_BUSXYXNHJHERGB': (708, 240), '7272USXYXNHJHERGB': (618, 260), '7272USZAXNHJHERGB': (618, 260)}

ENTRY = re.compile(r'\{\s*"PosX"\s*:\s*(-?\d+)\s*,\s*"PosY"\s*:\s*(-?\d+)\s*,\s*"Width"\s*:\s*(\d+)\s*,\s*"Height"\s*:'
                   r'\s*(\d+)\s*,\s*"Dec"\s*:\s*(-?\d+)\s*,\s*"qtDec"\s*:\s*(-?\d+)\s*,\s*"Character"\s*:\s*"(?:[^"\\]|\\.)*"\s*\}')
# the key table the keyboard holds: 6 rows of 22 (EveryKeyInfo_Row01..06; Row07, the ISO / JIS
# extras, is not in it)
ROWS, COLS = 6, 22


def keyinfo(path):
    """KeyInfo_*.config (JSON-like, numbers with leading zeros) -> [(x, y, w, h, Dec, position)],
    position = row * 22 + column, the place of the key's entry in the table."""
    out = []
    t = path.read_text('utf-8', 'replace')
    hs = list(re.finditer(r'"EveryKeyInfo_Row(\d+)"', t))
    for i, h in enumerate(hs):
        row = int(h.group(1)) - 1
        if not 0 <= row < ROWS:
            continue
        body = t[h.end():hs[i + 1].start() if i + 1 < len(hs) else len(t)]
        for col, m in enumerate(ENTRY.finditer(body)):
            x, y, w, h_, dec = (int(v) for v in m.groups()[:5])
            if x >= 0 and y >= 0 and w > 0 and h_ > 0 and col < COLS:
                out.append((x, y, w, h_, dec, row * COLS + col))
    return out


def default_entry(dec):
    """The entry FUN_004a0120 writes for a key no binding changes, from its Dec (as kbd.rs keeps
    an entry: its four bytes little-endian). None: no key (Dec 0)."""
    if dec == 0:
        return None
    if dec == -10:  # the Fn key: `01 00 00 00`, what the app also writes for a key bound to Fn
        return 1
    dec = min(dec, 0xff)  # every Dec over 0xfe is sent as 0xff (but on GMK33RXYXJDLHEARGB)
    fn = {0xd7: 0x32, 0x7f: 0x12, 0x81: 0x11, 0x80: 0x10}.get(dec)
    return 7 | fn << 8 if fn else dec << 8


def sdk_frames(app):
    """hidName -> (SizeWidth, SizeHeight) of witmodSdk.dll's hidInfoList."""
    out = {}
    for dll in app.glob('witmodSdk.dll'):
        b = dll.read_bytes().decode('latin1')
        for m in re.finditer(r'\{[^{}]*"hidName"\s*:\s*"([^"]+)"[^{}]*\}', b):
            w = re.search(r'"SizeWidth"\s*:\s*(\d+)', m.group(0))
            h = re.search(r'"SizeHeight"\s*:\s*(\d+)', m.group(0))
            if w and h and int(w.group(1)) and int(h.group(1)):
                out[m.group(1)] = (int(w.group(1)), int(h.group(1)))
    return out


def model_name(pkg):
    m = re.search(r'K\d{3}[A-Z0-9]*(?:-[A-Z0-9]+)*', pkg.upper())
    return m.group(0) if m else pkg


def main():
    groups = {}
    for img in sorted((R / 'x').rglob('hidImages/Keyboard_*.png')):
        app = img.parent.parent.parent
        exe = next((e for e in sorted(app.glob('*.exe')) if 'upgrade' not in e.name.lower()), None)
        if not exe:
            continue
        qrc = R / 'emu/jl' / hashlib.sha1(exe.read_bytes()).hexdigest()[:10] / 'images/configDir'
        name = img.stem[len('Keyboard_'):]
        pkg = img.relative_to(R / 'x').parts[1]
        g = groups.setdefault(pkg, dict(names=[], qrc=qrc, imgs=[], frames=sdk_frames(app)))
        if name not in g['names']:
            g['names'].append(name)
            g['imgs'].append(img)
    res, seen = [], {}
    for pkg, g in groups.items():
        layout = next(((n, i, g['qrc'] / f'KeyInfo_{n}.config') for n, i in zip(g['names'], g['imgs'])
                       if (g['qrc'] / f'KeyInfo_{n}.config').exists()), None)
        if not layout:
            print('skip', pkg, 'no layout for', g['names'], file=sys.stderr)
            continue
        n0, photo, cfg = layout
        sig = tuple(g['names'])
        if sig in seen:  # same keyboards, another package name (K701 / K701W / K701WB)
            if seen[sig]['name'].count(' / ') < 1:  # the header has room for two names
                seen[sig]['name'] += ' / ' + model_name(pkg)
            seen[sig]['package'] += ', ' + pkg
            continue
        frame = g['frames'].get(n0) or APP_FRAME.get(n0)
        if not frame:
            print('skip', pkg, 'no frame size for', n0, file=sys.stderr)
            continue
        pw, ph = Image.open(photo).size
        sx, sy = pw / frame[0], ph / frame[1]
        keys = [dict(x=round(x * sx), y=round(y * sy), w=round(w * sx), h=round(h * sy), matrix=pos, led=None,
                     code=default_entry(dec), kind=0, vk=0)
                for x, y, w, h, dec, pos in keyinfo(cfg) if default_entry(dec) is not None]
        # hw = ledType + 1 (hw 0 is "Off" in the app; kbd.rs jl_light sends hw - 1)
        leds = [dict(n=i + 1, hw=c + 1, effect=0, light=True, speed=c not in (0, 0xa), color=c != 0xa, random=c not in (0, 0xa),
                     rgb=False, direct=False, name=nm) for i, (c, nm) in enumerate(MODES)]
        e = dict(name=model_name(pkg), psd=[0] * 6, family='jieli', build='', vid=0x4a4c, pid=0xe987, alt_pids=[0xe989],
                 # a side strip (EveryKeyInfo_Row00): 4 more bytes for its settings (kbd.rs JL_SIDE)
                 glen=8 + 0x16 + 2 * len(leds) + 4 * ('"EveryKeyInfo_Row00"' in cfg.read_text(errors='replace')), pro=0, key=0, rgb=0, rgb_read=False, led_off=4,
                 keys=keys, leds=leds, light=[0, 1, 2, 3, 4, 5], speed=[0, 1, 2, 3, 4, 5], rgbi=[0, 1, 2], random=7,
                 photo=str(photo), exe='', proto='jl', jl=g['names'], package=pkg, drawn_keys=True)
        seen[sig] = e
        res.append(e)
    for e in res:
        print(f"{e['name']:34} {len(e['keys']):3} keys  {', '.join(e['jl'])}")
    json.dump(res, open(sys.argv[1], 'w'), indent=1)
    print(len(res), 'Jieli keyboards', file=sys.stderr)


main()
