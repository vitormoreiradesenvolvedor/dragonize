#!/usr/bin/env python3
"""One duilib mouse's registry entry, from its own Windows package.

    du_mouse_entry.py PACKAGE_SUBSTRING KEY "NAME" [DU.json]

Reads what `gen_duilib.py` writes and prints the Model line, after putting the mouse's
picture in assets/vendor/mice/<KEY>.png.

Everything but the picture is the vendor's own, and each mapping was first checked against
an entry already in the registry, the M694-RGB (320f:226e):

    sensor    the package's cpi table is the 520-step table the registry calls 0xb03c,
              entry for entry, so the entry keeps that sensor and dpi: (0, 519)
    off       the key's index in the package's table (0..6 there, and the registry's offs
              are 0..6)
    defaults  (p1 << 8) | type, which reproduces the M694-RGB's seven defaults exactly:
              0x110, 0x210, 0x410, 0x1010, 0x810, 0x113, 0x213

The picture is the one place where the entry is not the vendor's: the registry's mouse
pictures are all one 189x270 size and the marks on them were placed by hand, while a
package ships its own render (Skin/ms/mouse.png) with the button rectangles given in the
skin window's coordinates. The render is fitted into 189x270 and each mark is that key's
rectangle centre carried through the same fit, which keeps every callout on the button it
names. It is the drawing that is approximate, never the writing: a button is addressed by
its off, which is read from the package.
"""
import json, pathlib, re, subprocess, sys, tempfile
from PIL import Image

W, H = 189, 270
ROOT = pathlib.Path(__file__).resolve().parents[3]


def main():
    want, key, name = sys.argv[1], sys.argv[2], sys.argv[3]
    if len(sys.argv) > 4:
        src = pathlib.Path(sys.argv[4])
    else:
        tmp = tempfile.mkdtemp(prefix='dumouse')
        src = pathlib.Path(tmp) / 'du.json'
        subprocess.run([sys.executable, '-I', str(pathlib.Path(__file__).with_name('gen_duilib.py')), str(src)],
                       check=True, stdout=subprocess.DEVNULL)
    gen = json.load(open(src))
    g = next((x for x in gen if want.lower() in x['name'].lower()
              or any(want.lower() == f'{p:04x}' for p in x['pids'])), None)
    if g is None:
        sys.exit(f'no package matches {want}')

    # where the skin puts the render, and how big it is there: bkimage="res='ms/mouse.png'
    # dest='x0,y0,x1,y1'", so a rectangle's centre less that origin is a point on the render
    skin = pathlib.Path(g['photo']).parent.parent  # Skin/ms/mouse.png -> Skin
    xml = skin / 'XML/DeviceXml/mousedevice.xml'
    t = re.sub(r'<!--.*?-->', '', xml.read_text('utf-8', 'replace'), flags=re.S)
    dest = re.search(r"res='ms/mouse\.png' dest='(\d+),(\d+),(\d+),(\d+)'", t)
    ox, oy = int(dest.group(1)), int(dest.group(2))

    im = Image.open(g['photo']).convert('RGBA')
    s = min(W / im.width, H / im.height)
    w, h = round(im.width * s), round(im.height * s)
    dx, dy = (W - w) // 2, (H - h) // 2
    out = Image.new('RGBA', (W, H), (0, 0, 0, 0))
    out.paste(im.resize((w, h), Image.LANCZOS), (dx, dy))
    photo = ROOT / 'assets/vendor/mice' / f'{key}.png'
    out.save(photo)

    btns, defs = [], []
    for k in g['keys']:
        cx, cy = k['x'] + k['w'] / 2 - ox, k['y'] + k['h'] / 2 - oy
        btns.append(f'Btn {{ off: {k["index"]:#x}, mark: Some(({round(cx * s + dx)}, {round(cy * s + dy)})) }}')
        defs.append(f'{(k["p1"] << 8) | k["type"]:#x}')
    alts = ', '.join(f'{p:#06x}' for p in g['pids'][1:])
    print(f'// {len(btns)} buttons, {g["stages"]} dpi stages, {g["name"]} -> {photo.relative_to(ROOT)}')
    print(f'    Model {{ key: "{key}", name: "{name}", vid: {g["vid"]:#06x}, pid: {g["pids"][0]:#06x}, '
          f'alt_pids: &[{alts}], bcd: (0, 0), sensor: 0xb03c, led: 255, dpi: (0, 519), photo: Some("mice/{key}"),')
    print('        buttons: &[' + ', '.join(btns) + '],')
    print('        wheel: [Btn { off: 0xffff, mark: None }, Btn { off: 0xffff, mark: None }], '
          f'proto: Duilib, defaults: &[{", ".join(defs)}], modes: 1, kb: None }},')


main()
