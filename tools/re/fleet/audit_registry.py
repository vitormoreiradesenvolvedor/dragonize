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

usage: audit_registry.py [SUBSTRING]        (a substring narrows it to matching packages)
"""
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
    out, cur = {}, None
    for line in txt.splitlines():
        line = line.split(';', 1)[0].split('//', 1)[0].strip()
        m = re.match(r'\[(\w+)\]', line)
        if m:
            cur = out.setdefault(m.group(1), {})
        elif '=' in line and cur is not None:
            k, v = line.split('=', 1)
            cur.setdefault(k.strip(), v.strip())
    return out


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


def main():
    only = sys.argv[1].lower() if len(sys.argv) > 1 else None
    src = (ROOT / 'src/models_data.rs').read_text()
    kbs, mods = statics(src), models(src)
    # Matched on the password, not on the usb id. Dozens of these products share one id, which
    # is the whole reason the password exists: 258a:010c alone carries several keyboards, so
    # matching on the id picks whichever entry was generated first and then reports every one of
    # its differences as a fault. The id is only the tiebreaker.
    by_psd, by_id = {}, {}
    for vid, pid, alts, name in mods:
        psd = arr(kbs[name], 'psd')
        for p in [pid, *alts]:
            by_id.setdefault((vid, p), name)
            if psd:
                by_psd.setdefault((vid, p, tuple(psd)), name)

    inis = sorted(X.rglob('Dev/kb/KB.ini'))
    seen, bad, clean, absent = set(), 0, 0, []
    for kbini in inis:
        pkg = kbini.relative_to(X).parts[0]
        if only and only not in str(kbini).lower():
            continue
        opt = ini(kbini).get('OPT', {})
        try:
            vid, pid = int(opt['VID'], 0), int(opt['PID'], 0)
        except (KeyError, ValueError):
            continue
        psd = psd_of(opt)
        name = by_psd.get((vid, pid, tuple(psd))) if psd else None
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
        lines = []
        check(kbini, kbs[name], lines.append)
        if lines:
            bad += 1
            print(f'\n{pkg}  {vid:04x}:{pid:04x}  {name}  {opt.get("Name", "")}')
            for l in lines:
                print('   ', l)
        else:
            clean += 1

    print(f'\n{clean} entries agree with their package, {bad} disagree, '
          f'{len(absent)} packages have no entry')
    for a in sorted(absent):
        print('  no entry:', a)


main()
