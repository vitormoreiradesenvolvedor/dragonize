#!/usr/bin/env python3
"""Every generator dump in emu/ against the registry. Usage: audit_emu.py [NAME_SUBSTRING]

`audit_registry.py` reads the packages themselves, which only works for the families whose
tables sit in a file a script can parse (sino's KB.ini, HidServ's Main.ini, the duilib and
xyui skins). The rest of the fleet was read once, with Ghidra and an emulator, into the json
files under ~/.cache/redragon-all/emu, and those are what this compares: the compx, sino_old,
bydui, libdc, mosart, pixart and duilib mice, the st / mk / mg keyboards and the sino keyboard
dumps. Run it after any registry edit, and after any regenerated dump.

A keyboard build agrees when the entry its id points at holds the same keys in the same
places, with the vendor's drawing fitted into 650 x 300 (the rule the HidServ and xyui entries
follow, including the height: without it the K585-PRO, whose drawing is 403x335, agrees on 5
rectangles of 47 instead of all 47).

A mouse build agrees when some entry holds its id. The marks on a mouse's picture were placed
by hand on a 189x270 drawing, so there is nothing to compare rectangle by rectangle.

Two kinds of difference are not faults, and the output says so where it can:

  * the vendor ships two drawings of one keyboard, so a build's rectangles are not the entry's
    while its key table and defaults are (K631RGB-PRO / k631-rgb, K630-RGB / S129W)
  * several products answer one id, so the id alone picks whichever entry came first
"""
import json
import pathlib
import re
import sys

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[3]
EMU = pathlib.Path.home() / '.cache/redragon-all/emu'
W, H = 650, 300
TOL = 2


def statics(s):
    out = {}
    for m in re.finditer(r'static (KB\d+): Kbd = Kbd \{', s):
        i = m.end()
        d, j = 1, i
        while d:
            d += {'{': 1, '}': -1}.get(s[j], 0)
            j += 1
        out[m.group(1)] = s[i:j - 1]
    return out


def entries(src):
    kbs, out = statics(src), []
    for b in re.split(r'\n    Model \{ ', src)[1:]:
        vid = re.search(r'vid: (0x[0-9a-f]+)', b)
        pid = re.search(r', pid: (0x[0-9a-f]+)', b)
        if not (vid and pid):
            continue
        alts = re.findall(r'0x[0-9a-f]+', re.search(r'alt_pids: &\[([^\]]*)\]', b).group(1))
        kb = re.search(r'kb: Some\(&(KB\d+)\)', b)
        body = kbs[kb.group(1)] if kb else ''
        keys = {int(m.group(5)): tuple(int(v) for v in m.groups()[:4])
                for m in re.finditer(r'Key \{ x: (-?\d+), y: (-?\d+), w: (-?\d+), h: (-?\d+), matrix: (\d+)', body)}
        out.append(dict(key=re.search(r'key: "([^"]*)"', b).group(1),
                        name=re.search(r'name: "([^"]*)"', b).group(1),
                        vid=int(vid.group(1), 16), pids=[int(pid.group(1), 16)] + [int(a, 16) for a in alts],
                        kb=bool(kb), keys=keys))
    return out


def scale(photo):
    if not photo:
        return 1.0
    p = pathlib.Path(photo)
    if not p.exists():
        return 1.0
    im = Image.open(p)
    return min(1.0, W / im.width, H / im.height)


def code(s):
    # the family number alone (K631), since one keyboard is written K631-RGB in the registry
    # and K631RGB-PRO in the package
    m = re.search(r'[KMS]\d{3}', s.upper())
    return m.group(0) if m else None


def keyboard(g, cands, say):
    s = scale(g.get('photo'))
    gk = {k['matrix']: (round(k['x'] * s), round(k['y'] * s), round(k['w'] * s), round(k['h'] * s))
          for k in g['keys']}
    # Dozens of these keyboards share one id, so the candidate is picked by its name first,
    # then by holding as many keys as the package, and only then by rectangles. The vendor
    # draws one keyboard more than one way, so rectangles alone named the S176 for the
    # K631RGB-PRO and, once key count was added, the K609RGB-PRO: its own entry is the k631-rgb
    best, rank, score, both = None, (False, False, -1), -1, set()
    for e in cands:
        shared = set(e['keys']) & set(gk)
        ok = sum(1 for m in shared if max(abs(a - b) for a, b in zip(gk[m], e['keys'][m])) <= TOL)
        r = (code(e['name']) == code(g.get('name', '')), len(e['keys']) == len(gk), ok)
        if r > rank:
            best, rank, score, both = e, r, ok, shared
    if best and score == len(both) and len(both) == len(gk) == len(best['keys']):
        return True
    if best is None:
        return False
    say(f"-> {best['key']}: {score} of {len(both)} rectangles agree, "
        f"{len(gk)} keys in the package and {len(best['keys'])} in the entry"
        + (', so this is another drawing of the same keyboard' if len(gk) == len(best['keys']) else ''))
    return False


def main():
    only = sys.argv[1].lower() if len(sys.argv) > 1 else None
    reg = entries((ROOT / 'src/models_data.rs').read_text())
    by_id = {}
    for e in reg:
        for p in e['pids']:
            by_id.setdefault((e['vid'], p), []).append(e)
    agree = differ = absent = 0
    for f in sorted(EMU.glob('*.json')):
        if only and only not in f.name.lower():
            continue
        try:
            rows = json.load(open(f))
        except (json.JSONDecodeError, UnicodeDecodeError):
            continue
        if not isinstance(rows, list) or not rows or not isinstance(rows[0], dict):
            continue
        head = f'--- {f.stem}: {len(rows)} builds'
        for g in rows:
            if 'vid' not in g or 'keys' not in g:
                continue
            vid = int(g['vid'])
            pids = [int(p) for p in (g.get('pids') or ([g['pid']] if g.get('pid') is not None else []))]
            cands = [e for p in pids for e in by_id.get((vid, p), [])]
            lines = []
            if not pids:
                lines.append('the package declares no id')
            elif not cands:
                lines.append(f'NO ENTRY for {vid:04x}:' + '/'.join(f'{p:04x}' for p in pids))
            # a mouse's keys carry an index, a keyboard's a matrix slot, and several ids
            # (320f:22ab among them) serve one of each, so the build says which this is
            elif g['keys'] and 'matrix' in g['keys'][0] and any(e['kb'] for e in cands):
                keyboard(g, [e for e in cands if e['kb']], lines.append)
            if not lines:
                agree += 1
                continue
            absent += any('NO ENTRY' in l or 'no id' in l for l in lines)
            differ += not any('NO ENTRY' in l or 'no id' in l for l in lines)
            if head:
                print(head)
                head = None
            for l in lines:
                print(f"   {g.get('name', '?')[:34]:36} {l}")
    print(f'\n{agree} agree, {differ} differ, {absent} with no entry')
    return 0


sys.exit(main())
