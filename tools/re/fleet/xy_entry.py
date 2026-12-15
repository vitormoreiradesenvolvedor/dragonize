#!/usr/bin/env python3
"""One xyui keyboard's registry entry, from its own Windows package.

    xy_entry.py NAME_OR_PID KEY "NAME" KBNUM [XY.json]

prints the `Model { ... }` line and the `static KB<n>: Kbd` to paste into
src/models_data.rs, and writes assets/vendor/kbd/<KEY>.png. The json is what
`gen_xyui.py` writes; without a path it is rebuilt into a temporary file.

Same reason as `hs_entry.py`: what is missing from the tree is the step that turned a
generator's json into Rust, and the registry has to be merged rather than regenerated over
the top, because the vendor's list is not a superset of what the app knows.

The geometry rule was confirmed against the entries already there: the vendor's keyboard
image is used as it is, and only an image wider than 650 is resized to 650 with its
rectangles scaled. Of the 31 packages, 29 are already pixel-identical to their entry under
that rule, and the two that are not are the two wider images (K521-PRO 720 -> 650,
K521-RGB 672 -> 650).
"""
import json
import pathlib
import subprocess
import sys
import tempfile

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[3]
WIDTH = 650


def entries(path=None):
    if path:
        return json.load(open(path))
    with tempfile.TemporaryDirectory() as tmp:
        out = pathlib.Path(tmp) / 'xy.json'
        subprocess.run([sys.executable, '-I', str(pathlib.Path(__file__).with_name('gen_xyui.py')), str(out)],
                       stdout=subprocess.DEVNULL, check=True)
        return json.load(open(out))


def xy_light(g):
    rows = ', '.join('[' + ', '.join(f'{c:#08x}' for c in r) + ']' for r in g['xy_rows'])
    return f'Some(XyLight {{ rows: [{rows}], leds: &[{", ".join(map(str, g["xy_leds"]))}], plain: {str(g["xy_plain"]).lower()} }})'


def rust(key, name, num, g, photo_out):
    im = Image.open(g['photo']).convert('RGB')
    s = min(1.0, WIDTH / im.width)
    w, h = (round(im.width * s), round(im.height * s))
    (im if s == 1.0 else im.resize((w, h), Image.LANCZOS)).save(photo_out)
    ks = ', '.join(
        f"Key {{ x: {round(k['x'] * s)}, y: {round(k['y'] * s)}, w: {round(k['w'] * s)}, "
        f"h: {round(k['h'] * s)}, matrix: {k['matrix']}, default: {k['code']:#x} }}"
        for k in g['keys'])
    leds = ', '.join(
        f'LedOpt {{ hw: {l["hw"]}, name: "{l["name"]}", speed: {str(l["speed"]).lower()}, '
        f'light: {str(l["light"]).lower()}, color: {str(l["color"]).lower()}, '
        f'random: {str(l["random"]).lower()}, rgb: {str(l["rgb"]).lower()} }}'
        for l in g['leds'])
    model = (f'    Model {{ key: "{key}", name: "{name}", vid: {g["vid"]:#06x}, pid: {g["pid"]:#06x}, '
             f'alt_pids: &[], bcd: (0, 0), sensor: 0x0, led: 255, dpi: (0, 0), photo: Some("kbd/{key}"),\n'
             f'        buttons: &[],\n'
             f'        wheel: [Btn {{ off: 0xffff, mark: None }}, Btn {{ off: 0xffff, mark: None }}], '
             f'proto: SinoKbd, defaults: &[], modes: 1, kb: Some(&KB{num}) }},')
    kbd = (f'static KB{num}: Kbd = Kbd {{ glen: {g["glen"]:#x}, pro: {g["pro"]:#x}, key: {g["key"]:#x}, '
           f'rgb: {g["rgb"]:#x}, led_off: {g["led_off"]}, byk: false, xy: true, via: None, hs: None, '
           f'jl: None, du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, '
           f'gaoshou: 0, gaoshou_keys: &[], gaoshou_colour: 0, gaoshou_planes: [0, 1, 2], '
           f'gaoshou_custom_only: false, paint_groups: 0, xy_light: {xy_light(g)}, '
           f'psd: [{", ".join(f"{b:#04x}" for b in g["psd"])}], '
           f'light: &{g["light"]}, speed: &{g["speed"]}, rgbi: {g["rgbi"]}, random: {g["random"]}, '
           f'photo_w: {w}, photo_h: {h},\n'
           f'    keys: &[{ks}],\n'
           f'    leds: &[{leds}] }};')
    return model, kbd, (len(g['keys']), len(g['leds']), w, h)


def main():
    if not 5 <= len(sys.argv) <= 6:
        raise SystemExit(__doc__)
    want, key, name, num = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
    gen = entries(sys.argv[5] if len(sys.argv) == 6 else None)
    hits = [g for g in gen if want.lower() in g['name'].lower() or want.lower() == f'{g["pid"]:04x}']
    if len(hits) != 1:
        raise SystemExit(f'{len(hits)} packages match "{want}": name one of them')
    photo = ROOT / 'assets/vendor/kbd' / f'{key}.png'
    model, kbd, (nk, nl, w, h) = rust(key, name, num, hits[0], photo)
    print(f'// {nk} keys, {nl} lighting modes, photo {w}x{h} -> {photo.relative_to(ROOT)}', file=sys.stderr)
    print(model)
    print()
    print(kbd)


if __name__ == '__main__':
    main()
