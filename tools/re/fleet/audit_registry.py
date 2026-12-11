#!/usr/bin/env python3
"""Check src/models_data.rs against what each product's own Windows package declares.

The registry is generated from these packages, so this does not re-derive it: it reads the
vendor's declarations and the generated entry side by side and prints where they disagree. A
generator bug, a package the generator skipped and a product whose ini says something the
generator does not read all show up here, and none of them show up in the tests, because the
tests check the code against the registry rather than the registry against the vendor.

What is compared, for a keyboard package (Dev/kb/KB.ini):

  [OPT] VID, PID                    the Model's vid / pid
        Psd                         Kbd.psd
        Light / LightHW             Kbd.light      (the brightness steps the product has)
        Speed / SpeedHW             Kbd.speed
        RGBIndex                    Kbd.rgbi
        RandomVal                   Kbd.random
        LedModeSelectOffset         Kbd.led_off
        LedOpt<n>                   Kbd.leds       (count, and each one's hardware number)
  [KEY] K<i>                        Kbd.keys       (count, and each one's matrix slot)

And for a mouse package (Cfg.ini, the Sinowealth OemDrv builds):

  [OPT]   VID, PID, PID2            the Model's vid / pid / alt_pids
  [DEV_n] CID, MID                  Model.bcd, which for these builds carries CID << 8 | MID
          DPI / DPISET              every stage the vendor preloads is reachable on the slider
          K<i>_1                    Model.buttons and Model.defaults (count, and each code)

And for a CompX package (Config.ini, the "Mouse Drive" builds), whose ids are base64 of the
company name plus the value:

  [Option]   VID                   the Model's vid
             CID, DriveName        the CID of src/models_cid.rs
  [Device<n>] MID                  that entry's MID

One usb id serves dozens of these products and the CID / MID pair the firmware answers to
command 1 is the only thing that names one, so a pair missing from COMPX_IDS leaves the whole id
in the selection dialog, and a wrong pair names the wrong mouse.

It also reports the other direction: registry entries that no downloaded package would produce.
Those are what a straight regeneration would silently drop, either because the vendor has
stopped listing that product or because its package is one of the few that cannot be fetched. A
regeneration has to be merged against this list rather than swapped in.

usage: audit_registry.py [SUBSTRING]        (a substring narrows it to matching packages)
"""
import base64
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
X = pathlib.Path('~/.cache/redragon-all/x').expanduser()


def ini(path):
    """[SECTION] key=value, tolerating the several encodings these files come in."""
    raw = path.read_bytes()
    # utf-16 is tried only on a byte-order mark: decoding plain ASCII as utf-16 rarely raises
    # and silently yields CJK, which parses as a file with no sections at all
    if raw[:2] in (b'\xff\xfe', b'\xfe\xff'):
        txt = raw.decode('utf-16')
    else:
        for enc in ('utf-8', 'gbk', 'latin1'):
            try:
                txt = raw.decode(enc)
                break
            except UnicodeDecodeError:
                continue
    # A byte-order mark would make the first line "\ufeff[OPT]", which matches no section
    # pattern, and then every key until the next header is silently dropped. None of these files
    # turned out to have one, but the failure is invisible when it happens, so it is stripped.
    out, cur = {}, None
    for line in txt.lstrip('\ufeff').splitlines():
        line = line.split(';', 1)[0].split('//', 1)[0].strip().lstrip('\ufeff')
        m = re.match(r'\[(\w+)\]', line)
        if m:
            cur = out.setdefault(m.group(1), {})
        elif '=' in line and cur is not None:
            k, v = line.split('=', 1)
            cur.setdefault(k.strip(), v.strip())
    return out


def opt_of(c):
    """The section a mouse package declares its ids in.

    Two layouts: the OemDrv builds put VID / PID in [OPT] beside the window's colours, and the
    older ones keep [OPT] for the window alone and the ids in [MS]. Reading only [OPT] left 265
    of these files yielding 18 usable ids, and the entries whose package was never read then
    looked like entries whose package does not exist: the mouse orphan list said 17 products
    would be dropped by a regeneration when their packages are all downloaded.
    """
    for name in ('OPT', 'MS'):
        sec = c.get(name, {})
        if 'VID' in sec and any(k in sec for k in ('PID', 'PID2', 'PIDBT')):
            return sec
    return c.get('OPT', {})


def nums(s):
    return [int(x, 0) for x in re.findall(r'0x[0-9a-fA-F]+|\d+', s or '')]


def psd_of(opt):
    """The password, whose digits these files write as hex without saying so.

    `Psd=3,0,0,0,1,20` is the keyboard in issue #2, and it answers 03 00 00 00 01 20, so the
    last field is 0x20 and not twenty. Reading it as decimal makes the package match no entry
    at all, which looks exactly like a product the registry is missing.
    """
    raw = next((v for k, v in opt.items() if k.lower() == 'psd'), '')
    out = [int(x, 16) for x in re.findall(r'[0-9a-fA-F]+', raw)][:6]
    return out if len(out) == 6 else None


def statics(src):
    """{name: body} of the `static KB<n>: Kbd = Kbd { ... };` entries."""
    out = {}
    for m in re.finditer(r'static (KB\d+): Kbd = Kbd \{', src):
        i = m.end()
        depth, j = 1, i
        while depth:
            depth += {'{': 1, '}': -1}.get(src[j], 0)
            j += 1
        out[m.group(1)] = src[i:j - 1]
    return out


def models(src):
    """[(vid, pid, alt_pids, kb static name)] of the entries that carry a keyboard."""
    out = []
    for b in re.split(r'\n    Model \{ ', src)[1:]:
        kb = re.search(r'kb: Some\(&(KB\d+)\)', b)
        vid = re.search(r'vid: (0x[0-9a-f]+)', b)
        pid = re.search(r', pid: (0x[0-9a-f]+)', b)
        if not (kb and vid and pid):
            continue
        alt = re.search(r'alt_pids: &\[([^\]]*)\]', b)
        out.append((int(vid.group(1), 16), int(pid.group(1), 16),
                    [int(x, 16) for x in re.findall(r'0x[0-9a-f]+', alt.group(1) if alt else '')],
                    kb.group(1)))
    return out


def field(body, name):
    m = re.search(rf'\b{name}: ([^,]+)', body)
    return m.group(1).strip() if m else None


def arr(body, name):
    m = re.search(rf'\b{name}: &?\[([^\]]*)\]', body)
    return nums(m.group(1)) if m else None


def leds_of(body):
    return [int(x, 0) for x in re.findall(r'LedOpt \{ hw: (\d+)', body)]


def keys_of(body):
    return [int(x, 0) for x in re.findall(r'Key \{[^}]*?matrix: (\d+)', body)]


def steps(opt, name):
    """The product's steps: the HW list is what reaches the hardware, else the plain list."""
    return nums(opt.get(name + 'HW')) or nums(opt.get(name))


def check(kbini, body, say):
    opt = ini(kbini).get('OPT', {})
    want = {
        'psd': (psd_of(opt), arr(body, 'psd')),
        'light': (steps(opt, 'Light'), arr(body, 'light')),
        'speed': (steps(opt, 'Speed'), arr(body, 'speed')),
        'rgbi': (nums(opt.get('RGBIndex'))[:3] or [0, 1, 2], arr(body, 'rgbi')),
        'random': ([int(opt.get('RandomVal', '7'), 0)], [int(field(body, 'random') or 7)]),
        'led_off': ([int(opt.get('LedModeSelectOffset', '4'), 0)], [int(field(body, 'led_off') or 4)]),
    }
    for name, (mine, theirs) in want.items():
        if mine and theirs is not None and mine != theirs:
            say(f'{name}: the package says {mine}, the registry holds {theirs}')

    # the mode list, by hardware number and in order: the window indexes the block by place in
    # this list, so an extra or missing mode moves every later mode's lighting bytes
    # An all-zero LedOpt is not an empty slot: hardware mode 0 is the keyboard off, and the
    # vendor names it in its own text.xml (tc_led_mode<n>), which is where the registry's "OFF"
    # comes from. Dropping it would move every later mode's place in the block by one.
    modes = sorted((int(k[6:]), nums(v)[0]) for k, v in opt.items()
                   if re.fullmatch(r'LedOpt\d+', k) and nums(v))
    hw = [h for _, h in modes]
    got = leds_of(body)
    if hw and got and hw != got:
        say(f'modes: the package lists {hw}, the registry holds {got}')

    # the key slots, which are what a write addresses
    slots = sorted(nums(v)[7] for k, v in ini(kbini).get('KEY', {}).items()
                   if re.fullmatch(r'K\d+', k) and len(nums(v)) >= 8)
    mine = sorted(keys_of(body))
    if slots and mine and slots != mine:
        extra, missing = set(mine) - set(slots), set(slots) - set(mine)
        say(f'keys: {len(slots)} declared, {len(mine)} in the registry'
            + (f', not declared: {sorted(extra)}' if extra else '')
            + (f', missing: {sorted(missing)}' if missing else ''))


def group(body, pat, default=''):
    m = re.search(pat, body)
    return m.group(1) if m else default


def btns(body):
    """The text of a Model's `buttons:` field alone, brackets balanced."""
    m = re.search(r'buttons: &\[', body)
    if not m:
        return ''
    depth, j = 1, m.end()
    while depth and j < len(body):
        depth += {'[': 1, ']': -1}.get(body[j], 0)
        j += 1
    return body[m.end():j - 1]


def mice(src):
    """[(vid, pid, alts, bcd, dpi, buttons, defaults, key, proto)] of the entries with a sensor."""
    out = []
    for b in re.split(r'\n    Model \{ ', src)[1:]:
        vid = re.search(r'vid: (0x[0-9a-f]+)', b)
        pid = re.search(r', pid: (0x[0-9a-f]+)', b)
        if not (vid and pid) or 'kb: Some' in b:
            continue
        bcd = re.search(r'bcd: \((\d+), (\d+)\)', b)
        dpi = re.search(r'dpi: \((\d+), (\d+)\)', b)
        alt = re.search(r'alt_pids: &\[([^\]]*)\]', b)
        out.append(dict(
            key=group(b, r'key: "([^"]+)"'),
            vid=int(vid.group(1), 16), pid=int(pid.group(1), 16),
            alts=[int(x, 16) for x in re.findall(r'0x[0-9a-f]+', alt.group(1) if alt else '')],
            bcd=(int(bcd.group(1)), int(bcd.group(2))) if bcd else (0, 0),
            dpi=(int(dpi.group(1)), int(dpi.group(2))) if dpi else (0, 0),
            # only the buttons field: `wheel` holds two Btn of its own, and counting those
            # made every mouse look like it had two buttons the vendor never declared
            buttons=len(re.findall(r'Btn \{', btns(b))),
            defaults=[int(x, 0) for x in re.findall(r'0x[0-9a-f]+', group(b, r'defaults: &\[([^\]]*)\]'))],
            proto=group(b, r'proto: (\w+)')))
    return out


def check_mouse(cfgp, ms, say):
    """A Sinowealth mouse package against the entries that carry its ids."""
    c = ini(cfgp)
    opt = opt_of(c)
    try:
        vid, pid = int(opt['VID'], 0), int(opt['PID'], 0)
    except (KeyError, ValueError):
        return False
    # Several keyboard packages carry a Cfg.ini of their own beside their KB.ini, and auditing
    # one of those as a mouse reports "no entry" for a product the registry holds perfectly
    # well, only as a keyboard. A mouse package is one that declares a sensor: either a
    # [SENSOR_n] section or a [DEV_n] with one.
    if not any(re.fullmatch(r'(SENSOR|DEV)_\d+', k) and 'Sensor' in v for k, v in c.items()):
        return False
    pids = {pid} | {int(opt[k], 0) for k in ('PID2', 'PIDBT') if k in opt and opt[k].strip()}
    here = [m for m in ms if m['vid'] == vid and ({m['pid']} | set(m['alts'])) & pids]
    if not here:
        say(f'no entry for {vid:04x}:{"/".join(f"{p:04x}" for p in sorted(pids))}')
        return True

    devs = sorted((k, v) for k, v in c.items() if re.fullmatch(r'DEV_\d+', k))
    if devs:
        # the dongle of these builds is shared, so the CID / MID is what names one of them, and
        # the registry carries the pair in bcd rather than a revision (identify() knows not to
        # check a revision for this protocol)
        want = {int(v.get('CID', '0'), 0) << 8 | int(v.get('MID', '0'), 0) for _, v in devs}
        want.discard(0)
        got = {m['bcd'][0] for m in here if m['proto'] == 'CompxFeature'} - {0}
        if want and got and not (want & got):
            say(f'CID/MID: the package declares {sorted(hex(x) for x in want)}, '
                f'the registry holds {sorted(hex(x) for x in got)}')
        for _, v in devs:
            if (v.get('MID') or '').strip() and not any(
                    m['bcd'][0] == int(v.get('CID', '0'), 0) << 8 | int(v.get('MID', '0'), 0)
                    for m in here):
                say(f'CID {v.get("CID")} MID {v.get("MID")} has no entry')

    # every stage the vendor preloads should be somewhere the slider can reach
    for _, v in devs or [('OPT', opt)]:
        want = nums(v.get('DPISET') or v.get('DPI'))
        lo, hi = min((m['dpi'] for m in here), key=lambda d: d[0], default=(0, 0))
        if want and hi and len(want) > hi - lo:
            say(f'dpi: {len(want)} stages preloaded, the slider spans {hi - lo}')

    for _, v in devs or [('OPT', opt)]:
        ks = [k for k in v if re.fullmatch(r'K\d+_1', k)]
        got = max((m['buttons'] for m in here), default=0)
        if ks and got and len(ks) != got:
            say(f'buttons: {len(ks)} declared, {got} in the registry')
    return True


def b64(v):
    try:
        return base64.b64decode(v).decode('latin1')
    except Exception:
        return ''


def compx_ids():
    """{(cid, mid): key} of src/models_cid.rs."""
    src = (ROOT / 'src/models_cid.rs').read_text()
    return {(int(c, 0), int(m, 0)): k
            for k, c, m in re.findall(r'\("([^"]+)", (0x[0-9a-f]+), (0x[0-9a-f]+)\)', src)}


def check_compx(cfgp, ids, vids, say):
    """A CompX package against src/models_cid.rs. Returns False if it is not one."""
    c = ini(cfgp)
    o = c.get('Option', {})
    if 'VID' not in o or 'CID' not in o:
        return False
    co = o.get('Company', 'Redragon')
    vid_txt = b64(o['VID']).replace(co, '').strip()
    if not re.fullmatch(r'[0-9A-Fa-f]{4}', vid_txt):
        return False
    vid = int(vid_txt, 16)
    if vid not in vids:
        say(f'no entry carries vid {vid:04x}')
        return True
    digits = b64(o['CID']).replace(o.get('DriveName', ''), '').strip()
    if not digits.isdigit():
        say(f'the CID does not decode to a number: {b64(o["CID"])!r}')
        return True
    cid = int(digits)
    for n in range(1, int(o.get('DeviceTotal', 1) or 1) + 1):
        dev = c.get(f'Device{n}') or c.get(f'Drive{n}') or {}
        mid = dev.get('MID', '')
        if not mid.isdigit():
            continue
        if (cid, int(mid)) not in ids:
            # one id serves dozens of these, and this pair is the only thing that tells them
            # apart, so without it the selection dialog offers the whole id
            say(f'CID {cid} MID {mid} ({o.get("DriveName", "")}) is not in models_cid.rs')
    return True


def pkg_of(path):
    """The package a file came out of.

    extract_all.py lays packages out as <category>/<package>/..., and when the downloads are
    handed to it as one flat directory the category is the same word for every one of them. So
    the package is the first component that is not shared, which is the one after the category.
    """
    parts = path.parts
    return parts[1] if len(parts) > 2 else parts[0]


def main():
    only = sys.argv[1].lower() if len(sys.argv) > 1 else None
    src = (ROOT / 'src/models_data.rs').read_text()
    kbs, mods = statics(src), models(src)
    # Matched on the password, not on the usb id. Dozens of these products share one id, which
    # is the whole reason the password exists: 258a:010c alone carries several keyboards, so
    # matching on the id picks whichever entry was generated first and then reports every one of
    # its differences as a fault. The id is only the tiebreaker.
    # Every entry of a password, not the first. Two products can answer one password: the
    # K618RGB-PRO and the K621RGB-PRO both answer 03 00 00 00 00 6a, and the app offers both
    # and asks. Keeping only the first reported the other one's key count as a fault.
    by_psd, by_id = {}, {}
    for vid, pid, alts, name in mods:
        psd = arr(kbs[name], 'psd')
        for p in [pid, *alts]:
            by_id.setdefault((vid, p), name)
            if psd:
                by_psd.setdefault((vid, p, tuple(psd)), []).append(name)

    inis = sorted(X.rglob('Dev/kb/KB.ini'))
    seen, bad, clean, absent = set(), 0, 0, []
    for kbini in inis:
        pkg = pkg_of(kbini.relative_to(X))
        if only and only not in str(kbini).lower():
            continue
        opt = ini(kbini).get('OPT', {})
        try:
            vid, pid = int(opt['VID'], 0), int(opt['PID'], 0)
        except (KeyError, ValueError):
            continue
        psd = psd_of(opt)
        cands = by_psd.get((vid, pid, tuple(psd)), []) if psd else []
        # the package agrees with the registry when any one of the entries that answer its
        # password agrees with it; the dialog offers them all
        name, lines = None, None
        for c in cands:
            got = []
            check(kbini, kbs[c], got.append)
            if not got:
                name, lines = c, []
                break
            if lines is None or len(got) < len(lines):
                name, lines = c, got
        if name is None:
            name = by_id.get((vid, pid))
            if name is not None and psd and arr(kbs[name], 'psd') != psd:
                # the package is a product of this id that the registry does not hold, which is
                # not the same thing as the entry it does hold being wrong
                absent.append(f'{pkg} {vid:04x}:{pid:04x} {opt.get("Name", "")} '
                              f'(password {psd}, this id holds others)')
                continue
        if name is None:
            absent.append(f'{pkg} {vid:04x}:{pid:04x} {opt.get("Name", "")}')
            continue
        if (pkg, name) in seen:
            continue
        seen.add((pkg, name))
        if lines is None:
            lines = []
            check(kbini, kbs[name], lines.append)
        if lines:
            bad += 1
            print(f'\n{pkg}  {vid:04x}:{pid:04x}  {name}  {opt.get("Name", "")}')
            for l in lines:
                print('   ', l)
        else:
            clean += 1

    ids = compx_ids()
    vids = {m['vid'] for m in mice(src)}
    for cfgp in sorted(X.rglob('Config.ini')):
        pkg = pkg_of(cfgp.relative_to(X))
        if (only and only not in str(cfgp).lower()) or 'Sys32' in cfgp.parts:
            continue
        if (pkg, 'compx') in seen:
            continue
        lines = []
        if not check_compx(cfgp, ids, vids, lines.append):
            continue
        seen.add((pkg, 'compx'))
        if lines:
            bad += 1
            print(f'\n{pkg}  {cfgp.relative_to(X)}')
            for l in lines:
                print('   ', l)
        else:
            clean += 1

    ms = mice(src)
    for cfgp in sorted(X.rglob('Cfg.ini')):
        pkg = pkg_of(cfgp.relative_to(X))
        if only and only not in str(cfgp).lower():
            continue
        if (pkg, 'mouse') in seen:
            continue
        lines = []
        if not check_mouse(cfgp, ms, lines.append):
            continue
        seen.add((pkg, 'mouse'))
        if lines:
            bad += 1
            print(f'\n{pkg}  {cfgp.relative_to(X)}')
            for l in lines:
                print('   ', l)
        else:
            clean += 1

    # The other direction. An entry with no package behind it is not wrong, but it is what a
    # regeneration would drop without saying so, and the registry has to outlive that.
    if not only:
        have_kb, have_mouse = set(), set()
        for f in sorted(X.rglob('Dev/kb/KB.ini')):
            o = ini(f).get('OPT', {})
            try:
                have_kb.add((int(o['VID'], 0), int(o['PID'], 0), tuple(psd_of(o) or ())))
            except (KeyError, ValueError):
                pass
        for f in sorted(X.rglob('Cfg.ini')):
            o = opt_of(ini(f))
            for k in ('PID', 'PID2', 'PIDBT'):
                try:
                    have_mouse.add((int(o['VID'], 0), int(o[k], 0)))
                except (KeyError, ValueError):
                    pass
        for f in sorted(X.rglob('Config.ini')):
            o = ini(f).get('Option', {})
            txt = b64(o.get('VID', '')).replace(o.get('Company', 'Redragon'), '').strip()
            if re.fullmatch(r'[0-9A-Fa-f]{4}', txt):
                have_mouse.add((int(txt, 16), None))

        # Only the families this script can read a declaration for. The xyui, HidServ, Jieli,
        # duilib, MosArt and Holtek entries come from json intermediates built out of other
        # files, so for those "no KB.ini or Cfg.ini carries these ids" does not mean the package
        # is missing: it means this script cannot recognise theirs. Counting them as orphans
        # turned 29 into 271 and would have been a frightening number with nothing behind it.
        other = ('byk', 'xy', 'via', 'hs', 'jl', 'du', 'st', 'mk', 'mg')
        mine = ('Sino', 'SinoKbd', 'CompxFeature', 'Compx')
        orphans, skipped_fam = [], 0
        for vid, pid, alts, name in mods:
            if any(re.search(rf'\b{k}: (true|Some)', kbs[name]) for k in other):
                skipped_fam += 1
                continue
            # On the ids alone, and deliberately. An entry survives a regeneration when some
            # package carries its ids, because gen_kbd.py keys what it emits on (name, vid,
            # pid) and the password is not part of that. Matching the password here too said 67
            # entries would be dropped when the answer is none of them: the ids all have a
            # package, and the passwords differ because the entry was generated from a
            # different package of the same id than the one this loop happened to reach first.
            if not any(k[0] == vid and k[1] == pid for k in have_kb):
                orphans.append(f'{name} {vid:04x}:{pid:04x} (keyboard)')
        for m in mice(src):
            if m['proto'] not in mine:
                skipped_fam += 1
                continue
            ids = {(m['vid'], p) for p in [m['pid'], *m['alts']]} | {(m['vid'], None)}
            if not ids & have_mouse:
                orphans.append(f'{m["key"]} {m["vid"]:04x}:{m["pid"]:04x} (mouse)')
        print(f'\n{len(orphans)} of the entries this script can check have no package among the '
              f'downloads, so a straight regeneration would drop them ({skipped_fam} entries '
              f'belong to families whose declaration this script does not read, and are not '
              f'counted either way):')
        for o in sorted(orphans):
            print('  would drop:', o)

    print(f'\n{clean} entries agree with their package, {bad} disagree, '
          f'{len(absent)} packages have no entry')
    for a in sorted(absent):
        print('  no entry:', a)


main()
