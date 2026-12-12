#!/usr/bin/env python3
"""One HidServ keyboard's registry entry, from its own Windows package.

    hs_entry.py PACKAGE_SUBSTRING KEY "NAME" KBNUM

prints the `Model { ... }` line and the `static KB<n>: Kbd` to paste into
src/models_data.rs, and writes assets/vendor/kbd/<KEY>.png.

`gen_hidserv.py` reads a package; what is missing from the tree is the step that turned its
json into Rust, so this does that step for one product. It exists because the registry has
to be merged and never swapped: the vendor's list is not a superset of what the app knows,
so a product is added on its own rather than by regenerating all 391 entries over the top.

The geometry is the rule the existing entries were built with, confirmed against them key for
key: crop the vendor's photo to the bounding box of its keys plus a 14 pixel margin, resize
that crop to 650 pixels wide, and scale the rectangles with it. For K589-RGB, K596-RGB,
K563-RGB and K630-RGB this reproduces all 97, 97, 97 and 60 rectangles to the pixel.
"""
import importlib.util
import pathlib
import sys

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[3]
X = pathlib.Path('~/.cache/redragon-all/x').expanduser()
MARGIN = 14
WIDTH = 650


def gen_hidserv():
    """gen_hidserv.py as a module, with the table it fills a build's gaps from."""
    spec = importlib.util.spec_from_file_location('gen_hidserv', pathlib.Path(__file__).with_name('gen_hidserv.py'))
    g = importlib.util.module_from_spec(spec)
    argv, sys.argv = sys.argv, sys.argv[:1]
    spec.loader.exec_module(g)
    sys.argv = argv
    full = [(sum(map(any, t)), t)
            for t in (g.table(e.read_bytes())[0] for e in X.rglob('*.exe') if (e.parent / 'HidServ.dll').exists())
            if t]
    if full:
        g.FULL = max(full)[1]
    return g


def rust(key, name, num, e, photo_out):
    keys = [dict(k) for k in e['keys']]
    im = Image.open(e['photo']).convert('RGB')
    x0 = max(0, min(k['x'] for k in keys) - MARGIN)
    y0 = max(0, min(k['y'] for k in keys) - MARGIN)
    x1 = min(im.width, max(k['x'] + k['w'] for k in keys) + MARGIN)
    y1 = min(im.height, max(k['y'] + k['h'] for k in keys) + MARGIN)
    s = WIDTH / (x1 - x0)
    h = round((y1 - y0) * s)
    im.crop((x0, y0, x1, y1)).resize((WIDTH, h), Image.LANCZOS).save(photo_out)
    ks = ', '.join(
        f"Key {{ x: {round((k['x'] - x0) * s)}, y: {round((k['y'] - y0) * s)}, "
        f"w: {round(k['w'] * s)}, h: {round(k['h'] * s)}, matrix: {k['matrix']}, default: {k['code']:#x} }}"
        for k in keys)
    leds = ', '.join(
        f'LedOpt {{ hw: {l["hw"]}, name: "{l["name"]}", speed: {str(l["speed"]).lower()}, '
        f'light: {str(l["light"]).lower()}, color: {str(l["color"]).lower()}, '
        f'random: {str(l["random"]).lower()}, rgb: false }}'
        for l in e['leds'])
    vid, pid = e['ids'][0]
    alt = ', '.join(f'{p:#06x}' for _, p in e['ids'][1:])
    model = (f'    Model {{ key: "{key}", name: "{name}", vid: {vid:#06x}, pid: {pid:#06x}, '
             f'alt_pids: &[{alt}], bcd: (0, 0), sensor: 0x0, led: 255, dpi: (0, 0), '
             f'photo: Some("kbd/{key}"),\n'
             f'        buttons: &[],\n'
             f'        wheel: [Btn {{ off: 0xffff, mark: None }}, Btn {{ off: 0xffff, mark: None }}], '
             f'proto: SinoKbd, defaults: &[], modes: 1, kb: Some(&KB{num}) }},')
    kbd = (f'static KB{num}: Kbd = Kbd {{ glen: {8 + 0x16 + 2 * len(e["leds"]):#x}, pro: 0x0, key: 0x0, rgb: 0x0, '
           f'led_off: 4, byk: false, xy: false, via: None, hs: Some(Hs {{ stride: {e["stride"]:#x} }}), jl: None, '
           f'du: false, st: false, mk: false, mg: false, mbuf: 0, mbuf_left: false, '
           f'psd: [0x00, 0x00, 0x00, 0x00, 0x00, 0x00], light: &[0, 1, 2, 3, 4, 5], speed: &[5, 4, 3, 2, 1, 0], '
           f'rgbi: [0, 1, 2], random: 7, photo_w: {WIDTH}, photo_h: {h},\n'
           f'    keys: &[{ks}],\n'
           f'    leds: &[{leds}] }};')
    return model, kbd, (len(keys), len(e['leds']), WIDTH, h)


def main():
    if len(sys.argv) != 5:
        raise SystemExit(__doc__)
    sub, key, name, num = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
    g = gen_hidserv()
    hits = [d for d in sorted(X.rglob('HidServ.dll')) if sub.lower() in str(d).lower()]
    if len(hits) != 1:
        raise SystemExit(f'{len(hits)} packages match "{sub}": name one of them')
    e, why = g.package(hits[0].parent.parent)
    if e is None:
        raise SystemExit(f'that package does not read: {why}')
    photo = ROOT / 'assets/vendor/kbd' / f'{key}.png'
    model, kbd, (nk, nl, w, h) = rust(key, name, num, e, photo)
    print(f'// {nk} keys, {nl} lighting modes, photo {w}x{h} -> {photo.relative_to(ROOT)}', file=sys.stderr)
    print(model)
    print()
    print(kbd)


if __name__ == '__main__':
    main()
