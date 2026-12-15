#!/usr/bin/env python3
"""The Sinowealth OemDrv mice's light modes -> src/sino_lights.in. Usage: gen_sino_lights.py OUT.in

OemDrv (build 86e99000) builds a table of up to 15 effects (FUN_00476890), 16 dwords each:
present, label, firmware mode, speed, brightness, direction, ?, colour count, 8 colours. Its
built-in table for MsFw & 0xf = 3 or 6 (the only kinds among the registry's mice):

    mode 1 2 3 4 5 6 7 8 9, then 10 when ShowReaction (2: 7 colours), then 11 when ShowOneStream,
    then 0 (off)

Cfg [MS] LedOpt<n> = mode, label, speed, brightness, direction, ?, colour count, colours...
replaces effect n-1. The list (FUN_0043c6a0) is the first EffectNum effects (0 = every leading
present one) whose LedMask bit is clear. The page (FUN_0043d5e0) shows the speed slider
(positions 1-3) by the speed flag, the brightness slider (1-4) by the brightness one and the
colour buttons by the count (ShowLEDColor = 0 hides them). Only mode 2 (Steady) takes one colour
(block 0x31, RGBIndex order); the modes with several are left as the mouse holds them. Names:
text.xml tc_ms_led<mode> (0 = tc_ms_led10, 8 = tc_ms3_led8, 10 = tc_ms2_led13, 11 = tc_ms_led11),
in English as 121 packages have them. Registry entries matched by title, as gen_sino.py names them.

The "CDrvBY24G" builds (block offsets + 0x10, the general block of 0x92 bytes) list text.xml
tc_led_mode<n> in order, LedOpt<n> = speed, brightness, direction, ?, colour count, colours (no
mode number: the mode byte is the effect's place in the list + 1, the off effect's 0). 987426b5
/ c1111b9b (FUN_0040b9a0, page FUN_004165c0): every named effect, the last one off, sliders
1..4 / 1..3 stored as they are. 030c3779 / ff62fb10 (FUN_0040b980): LedMask hides effects,
OFFIndex (-1 = the last) is off, brightness = LightHW[step] over LightUI's steps, speed = SpeedHW
[step] over SpeedUI's, SubFw = 1 gives Steady a palette (0x5e, chosen colour in the low nibble),
not edited here.

The "CDrv8948" build 66995128 (the S101-4 combo's M601RGB) is older: its table (0x622f84, filled
by the Cfg reader FUN_0046b500) has 10 effects of 14 dwords, speed, brightness, direction, a
check box, colour count, 8 colours, with no mode or label; LedOpt<n> gives those five and the
colours. Effect i is mode i + 1 and the last is off (encoder FUN_00415180, the same slots as
86e99000's FUN_004159a0); the list (FUN_00436c70) is the ten whose LedMask bit is clear; names
(FUN_00438060) tc_ms_led<i + 1>, the eighth tc_ms3_led8 when MsFw & 0xf = 3; LedOffVal defaults
to 3 here.
"""
import hashlib
import pathlib
import re
import sys

R = pathlib.Path.home() / '.cache/redragon-all'
ROOT = pathlib.Path(__file__).resolve().parents[3]
BY24G = {'987426b5': 'old', 'c1111b9b': 'old', '030c3779': 'new', 'ff62fb10': 'new'}
# the BY24G registry entries (gen_sino.py names them by the package folder, not the title)
BY24G_KEYS = {'111-GRIFFIN_WIRELESS_M602-KS': 'm602-ks', '136-M910-KS': 'm910-ks',
              '281-AATROX_M811-RGB-PRO': 'm811-rgb-pro-m811w', '285-MIRAGE_PRO_M690W__PRO': 'm690-pro-m690w'}
VERIFIED = {'86e99000', 'a41b18bc', '62ac35b8', '7a61779c', '1e0b64f3', 'b7b42187', '64858b09', 'f4072cc7'}
NAMES = {0: 'LED OFF', 1: 'Colorful Streaming', 2: 'Steady', 3: 'Breathing', 4: 'Colorful Tail', 5: 'Neon',
         6: 'Colorful Steady', 7: 'Flicker', 8: 'Tail', 9: 'Wave', 10: 'Reaction', 11: 'Streaming'}


def ini(path):
    raw = path.read_bytes()
    t = raw.decode('utf-16') if raw[:2] in (b'\xff\xfe', b'\xfe\xff') else raw.decode('latin-1')
    out, sec = {}, None
    for line in t.replace('\r', '').split('\n'):
        m = re.match(r'\s*\[([^\]]+)\]', line)
        if m:
            sec = out.setdefault(m.group(1), {})
        elif sec is not None and '=' in line and not line.lstrip().startswith(';'):
            k, v = line.split('=', 1)
            sec[k.strip()] = v.split(';')[0].strip()
    return out


def num(v, d=0):
    try:
        return int(str(v).strip(), 0)
    except (TypeError, ValueError):
        return d


def table(ms, fw):
    if fw & 0xf not in (3, 6) or fw & ~0xff:
        raise SystemExit(f'MsFw {fw:#x}: built-in light table not decoded')
    # [present, label, mode, speed, brightness, direction, ?, colours]
    t = [[1, 5, 1, 1, 0, 1, 0, 0], [1, 1, 2, 0, 1, 0, 0, 1], [1, 3, 3, 1, 0, 0, 0, 7], [1, 6, 4, 1, 0, 0, 0, 0],
         [1, 2, 5, 1, 0, 0, 0, 0], [1, 0, 6, 0, 0, 0, 0, 6], [1, 4, 7, 0, 0, 0, 0, 2], [1, 8, 8, 1, 0, 0, 0, 0],
         [1, 9, 9, 1, 0, 0, 0, 0]]
    react = num(ms.get('ShowReaction'))
    if react:
        t.append([1, 0, 10, 1, 0, 0, 1, 7] if react == 2 else [1, 0, 10, 1, 0, 0, 0, 0])
    if num(ms.get('ShowOneStream')):
        t.append([1, 0, len(t) + 1, 1, 0, 0, 0, 0])
    t.append([1, 0, 0, 0, 0, 0, 0, 0])
    t += [[0] * 8 for _ in range(15 - len(t))]
    for i in range(15):
        v = ms.get(f'LedOpt{i + 1}')
        if not v:
            continue
        b = [num(x) & 0xff for x in v.split(',') if x.strip()] + [0] * 7
        t[i] = [1, b[1], i if b[0] == 0xff else b[0], b[2], b[3], b[4], b[5], b[6]]
    n = num(ms.get('EffectNum'))
    if n == 0:
        while n < 15 and t[n][0]:
            n += 1
    mask = num(ms.get('LedMask'))
    show_color = num(ms.get('ShowLEDColor'), 1)
    out = []
    for i in range(n):
        if mask & (1 << i):
            continue
        _, _, mode, speed, bright, _, _, colours = t[i]
        out.append((mode, NAMES.get(mode, f'Mode {mode}'), mode == 2 and colours >= 1 and show_color != 0, bool(speed), bool(bright)))
    return out


def table8948(ms, fw):
    if fw != 3:
        raise SystemExit(f'MsFw {fw:#x}: the 66995128 light table is decoded for 3 only')
    # [speed, brightness, direction, check, colours] (FUN_0046b500, MsFw >> 8 = 0)
    t = [[1, 0, 1, 0, 0], [0, 1, 0, 0, 1], [1, 0, 0, 0, 7], [1, 0, 0, 0, 0], [1, 0, 0, 0, 0],
         [0, 0, 0, 0, 8], [0, 0, 0, 0, 2], [1, 0, 0, 0, 0], [1, 0, 0, 0, 0], [0, 0, 0, 0, 0]]
    for i in range(len(t)):
        v = ms.get(f'LedOpt{i + 1}')
        if v:
            t[i] = ([num(x) & 0xff for x in v.split(',') if x.strip()] + [0] * 5)[:5]
    mask = num(ms.get('LedMask'))
    out = []
    for i, (speed, bright, _, _, colours) in enumerate(t):
        if mask & (1 << i):
            continue
        mode = 0 if i == len(t) - 1 else i + 1
        out.append((mode, NAMES[mode], mode == 2 and colours >= 1, bool(speed), bool(bright)))
    return out


def nums(v, d):
    out = [num(x) & 0xff for x in (v or '').split(',') if x.strip()]
    return out or d


def by24g(c, family, names):
    opt = c.get('OPT', {})
    new = family == 'new'
    mask = num(opt.get('LedMask')) if new else 0
    shown = []
    for i, n in enumerate(names):
        if mask & (1 << i):
            continue
        if not n:
            break
        shown.append(i)
    off = num(opt.get('OFFIndex'), -1) if new else -1
    off = len(shown) - 1 if off == -1 else off
    light = nums(opt.get('LightHW'), nums(opt.get('LightUI'), [1, 2, 3, 4])) if new else [1, 2, 3, 4]
    speed = nums(opt.get('SpeedHW'), nums(opt.get('SpeedUI'), [1, 2, 3])) if new else [1, 2, 3]
    palette = new and num(opt.get('SubFw')) == 1
    out = []
    for pos, i in enumerate(shown):
        b = [num(x) & 0xff for x in opt.get(f'LedOpt{i + 1}', '').split(',') if x.strip()] + [0] * 5
        hw = 0 if pos == off else pos + 1
        out.append((hw, names[i], hw == 2 and b[4] >= 1 and not palette, bool(b[0]), bool(b[1])))
    return out, light, speed


def text_names(app, prefix, n):
    f = next((x for x in [app / 'Text/en/text.xml', app / 'text.xml'] if x.exists()), None)
    t = f.read_bytes().decode('utf-16') if f else ''
    return [(re.search(rf'<{prefix}{k}>([^<]*)<', t) or [None, ''])[1].strip() for k in range(1, n + 1)]


reg = dict((n, k) for k, n in re.findall(r'Model \{ key: "([^"]+)", name: "([^"]*)",(?:(?!Model \{).)*?proto: Sino,', (ROOT / 'src/models_data.rs').read_text(), re.S))
rows = {}
for line in open(R / 'inventory.tsv', errors='surrogateescape'):
    r = line.rstrip('\n').split('\t')
    if r[1] != 'sino-oem':
        continue
    for cfgp in sorted((R / 'x' / r[0]).rglob('Cfg.ini')):
        drv = cfgp.parent / 'OemDrv.exe'
        build = drv.exists() and hashlib.sha256(drv.read_bytes()).hexdigest()[:8]
        pkg = r[0].split('/')[-1]
        if build in BY24G and BY24G_KEYS.get(pkg) and BY24G_KEYS[pkg] not in rows:
            m, light, speed = by24g(ini(cfgp), BY24G[build], text_names(cfgp.parent, 'tc_led_mode', 10))
            rows[BY24G_KEYS[pkg]] = (m, [0, 1, 2], None, 0x10, light, speed)
            print(BY24G_KEYS[pkg], '<-', r[0], build, [x[1] for x in m])
            continue
        if build not in VERIFIED and build != '66995128':
            continue
        c = ini(cfgp)
        opt, ms = c.get('OPT', {}), c.get('MS', {})
        if not any(k.startswith('SENSOR_') for k in c):
            continue
        title = re.sub(r'^Redragon\s+', '', opt.get('Title', ''), flags=re.I).strip()
        # gen_sino.py's name is the title less its "Wired Gaming Mouse" tail
        key = reg.get(title) or next((k for n, k in reg.items() if title.startswith(n + ' ')), None)
        if not key or key in rows:
            continue
        rgb = [num(x) for x in ms.get('RGBIndex', '0,1,2').split(',')][:3]
        if build == '66995128':
            m, off = table8948(ms, num(opt.get('MsFw'))), num(ms.get('LedOffVal'), 3) & 0xff
        else:
            m, off = table(ms, num(opt.get('MsFw'))), num(ms.get('LedOffVal')) & 0xff
        rows[key] = (m, rgb if len(rgb) == 3 and max(rgb) <= 2 else [0, 1, 2], off, 0, [1, 2, 3, 4], [1, 2, 3])
        print(key, '<-', r[0], [m[1] for m in rows[key][0]])
missing = sorted((set(reg.values()) | set(BY24G_KEYS.values())) - set(rows))
print('no package for', missing)
with open(sys.argv[1], 'w') as f:
    f.write('// Generated by tools/re/fleet/gen_sino_lights.py from each package\'s Cfg.ini.\n\n')
    f.write('pub static LIGHTS: &[(&str, SinoLight)] = &[\n')
    for key in sorted(rows):
        m, rgb, off, at, light, speed = rows[key]
        f.write(f'    ("{key}", SinoLight {{\n        light: crate::models::MouseLight {{\n            modes: &[\n')
        for hw, n, c, s, l in m:
            f.write(f'                crate::compx::led_mode({hw}, "{n}", {str(c).lower()}, {str(s).lower()}, {str(l).lower()}),\n')
        f.write(f'            ],\n            light: &{light},\n            speed: &{speed},\n        }},\n        rgb: {rgb},\n        off: {"None" if off is None else f"Some({off})"},\n        at: {at:#x},\n    }}),\n')
    f.write('];\n')
