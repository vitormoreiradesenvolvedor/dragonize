#!/usr/bin/env python3
"""Magnetic K729RGB-M (MFC "Redragon Driver.exe" + mui.dll, 19f5:af08 wired / af28 receiver) in
gen_kbd.py's format (proto "mg"), for gen_models.py --kbd. Usage: gen_mg.py OUT.json

Keys from layouts/K729RGB-M.xml: rectangle + (70, 70) on the photo (where its drawn key outlines
sit), matrix = place in the layout, default = kbd.rs mg_code of the key's code (the slot is found at
run time, kbd.rs mg_slots). The actuation / rapid-trigger tables are not ported. Modes = the driver's
default t_light_data rows (FUN_00437c70): mode id, config_func (1 brightness, 2 speed, 0x10
colourful, 0x20 colour), names = language/1033.lan 663..684. Brightness 0..100 (kbd.rs MG_BRIGHT per UI level), speed byte = 4 - speed.
Photo: skins/theme1/keyboard/keybord_bg.png, which is the case alone (the driver's KeyboardCtrl
draws the keys over it), so the keys are drawn on it here: outline and name, saved next to OUT.json. Protocol: kbd.rs (mg_*), NOTES.md "K729RGB-M".
"""
import sys
sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))
import layout
import html
import json
import pathlib
import re
import sys

# found wherever the package now unpacks, not where it unpacked when this was written
APP = layout.one('x/Teclados/OTIIM MAGNETIC K729RGB-M/inno.x/app')
# (mode, config_func); 0x80 music is left out
MODES = [(1, 3), (2, 0x31), (3, 0x31), (4, 0x33), (5, 3), (6, 0x37), (7, 0x3b), (8, 0x73), (9, 0x33), (10, 0xb3)] + \
        [(m, 0x33) for m in range(11, 23)] + [(0, 0x111)]  # per-key ("Custom Light", 662) last, so the modes before keep their places


def mg_code(c):
    if 0xe0 <= c <= 0xe7:
        return 0x10 | 1 << (8 + c - 0xe0)
    return 0x01fff0 if c == 0x1ff else 0x10 | c << 16


def keys():
    x = (APP / 'layouts/K729RGB-M.xml').read_text('utf-8')
    ks = re.findall(r'<key code="([^"]+)" name="([^"]*)".*?rect_left="(-?\d+)" rect_top="(-?\d+)" rect_width="(\d+)" rect_height="(\d+)"', x)
    # the layout names "]" "[" a second time
    name = lambda c, n: ']' if int(c, 16) == 0x30 else html.unescape(n)
    return [dict(x=int(l) + 70, y=int(t) + 70, w=int(w), h=int(h), matrix=i, code=mg_code(int(c, 16)), name=name(c, n))
            for i, (c, n, l, t, w, h) in enumerate(ks)]


def drawn(ks, out):
    from PIL import Image, ImageDraw, ImageFont
    im = Image.open(APP / 'skins/theme1/keyboard/keybord_bg.png').convert('RGBA')
    d = ImageDraw.Draw(im)
    font = ImageFont.truetype(str(pathlib.Path(__file__).resolve().parents[3] / 'assets/fonts/tahoma.ttf'), 17)
    for k in ks:
        d.rounded_rectangle([k['x'] + 2, k['y'] + 2, k['x'] + k['w'] - 2, k['y'] + k['h'] - 2], 5, outline=(150, 150, 150), width=2)
        cx, cy = k['x'] + k['w'] / 2, k['y'] + k['h'] / 2
        # tahoma has no arrows: drawn as triangles
        arrow = {'↑': (0, -1), '↓': (0, 1), '←': (-1, 0), '→': (1, 0)}.get(k['name'])
        if arrow:
            (ax, ay), r = arrow, 7
            tip = (cx + ax * r, cy + ay * r)
            d.polygon([tip, (cx - ax * r + ay * r, cy - ay * r + ax * r), (cx - ax * r - ay * r, cy - ay * r - ax * r)], fill=(70, 70, 70))
        else:
            d.text((cx, cy), k['name'], fill=(70, 70, 70), font=font, anchor='mm')
    im.save(out)
    return out


def main():
    lan = (APP / 'language/1033.lan').read_text('utf-16')
    names = dict(re.findall(r'^(\d+)=(.*?)\s*$', lan, re.M))
    leds = [dict(n=i + 1, hw=m, effect=0, light=bool(f & 1), speed=bool(f & 2), color=bool(f & 0x20),
                 random=bool(f & 0x10), rgb=False, direct=False, name=names[str(662 + m)])
            for i, (m, f) in enumerate(MODES)]
    ks = keys()
    e = dict(name='K729RGB-M', psd=[0] * 6, family='magnetic', build='', vid=0x19f5, pid=0xaf08, alt_pids=[0xaf28],
             glen=8 + 0x16 + 2 * len(leds) + 0x20 + 1 + 0x200 + len(ks), pro=0, key=0, rgb=0, rgb_read=False, led_off=4,
             keys=ks, leds=leds, light=[0, 1, 2, 3, 4], speed=[4, 3, 2, 1, 0], rgbi=[0, 1, 2], random=7,
             photo=str(drawn(ks, pathlib.Path(sys.argv[1]).with_name('k729rgb-m_keys.png'))), exe='', proto='mg',
             package='OTIIM MAGNETIC K729RGB-M', drawn_keys=True)
    print(f"{e['name']} 19f5:af08/af28 {len(leds)} modes: {', '.join(l['name'] for l in leds)}")
    json.dump([e], open(sys.argv[1], 'w'), indent=1)


main()
