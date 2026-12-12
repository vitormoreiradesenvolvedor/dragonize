"""The G5 driver's own macro serializer (FUN_0048be50) against a model of it, on random input."""
import random
import struct
import sys

sys.path.insert(0, sys.argv[1])
from pe_emu import Emu

EXE = sys.argv[2]
e = Emu(EXE)
e.stub(0x6474f0, 'log', pop=0)
VK = [(e.read(0x605fd0 + 2 * i, 1)[0], e.read(0x605fd1 + 2 * i, 1)[0]) for i in range(0x70)]  # (hid, vk)
MODS = {0x10: 0xe1, 0xa0: 0xe1, 0x11: 0xe0, 0xa2: 0xe0, 0x12: 0xe2, 0xa4: 0xe2, 0x5b: 0xe3,
        0x5c: 0xe7, 0xa1: 0xe5, 0xa3: 0xe4, 0xa5: 0xe6}
BTN = {0xf0: 1, 0xf1: 2, 0xf2: 4, 0xf3: 8, 0xf4: 0x10}


def driver(name, acts, devtype):
    e.heap = 0x20000000
    obj = bytearray(0x5c + 12 * max(1, len(acts)))
    w = name.encode('utf-16-le')[:0x3c * 2]
    obj[0x14:0x14 + len(w)] = w
    struct.pack_into('<i', obj, 0x58, len(acts))
    for i, (code, flags, delay, param) in enumerate(acts):
        struct.pack_into('<HHII', obj, 0x5c + 12 * i, code, flags, delay, param)
    this = e.alloc(obj)
    sub = e.alloc(struct.pack('<5I', 0, 0, 0, 0, devtype or 0))
    dev = e.alloc(struct.pack('<5I', 0, 0, 0, 0, sub if devtype is not None else 0))
    runs = []
    for fill in (0xaa, 0x55):
        out = e.alloc(bytes([fill]) * 0x1100)
        e.call(0x48be50, args=[dev, out], ecx=this)
        runs.append(e.read(out, 0x1100))
    n = next(i for i in range(0x1100) if runs[0][i] != runs[1][i])
    return runs[0][:n]


def model(name, acts, devtype):
    w = name.encode('utf-16-le')
    nl = min(len(w) // 2, 0x1e) * 2
    # wcsnlen stops at the first NUL
    z = next((i for i in range(0, len(w), 2) if w[i:i + 2] == b'\0\0'), len(w))
    nl = min(z // 2, 0x1e) * 2
    out = bytearray([nl & 0xff]) + w[:nl]
    for code, flags, delay, param in acts:
        if code == 0:
            break
        kind, hid = 0, None
        if code in MODS:
            kind, hid = 1, MODS[code]
        elif code in BTN:
            kind, hid = 2, BTN[code]
        elif code in (0xf5, 0xf6, 0xf8, 0xf9):
            kind = {0xf5: 5, 0xf6: 5, 0xf8: 3, 0xf9: 4}[code]
            hid = (param if code != 0xf6 else -param) & 0xff
            if hid == 0:
                hid = None
        if hid is None:
            kind = kind if code in (0xf5, 0xf6, 0xf8, 0xf9) else 0
            hid = next((h for h, v in VK if v == code), 0)
        if kind in (1, 2) and devtype == 1:
            if code == 0xf3:
                hid = 0x10
            elif code == 0xf4:
                hid = 8
        if hid == 0:
            continue
        d = min(delay, 0xfffff)
        b0 = (d >> 16) & 0xf | kind << 4
        if kind not in (3, 4, 5) and flags == 0:
            b0 |= 0x80
        out += bytes([b0 & 0xff, (d >> 8) & 0xff, d & 0xff, hid])
    return bytes(out)


rng = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
codes = list(range(0, 0x100))
bad = 0
for t in range(int(sys.argv[4]) if len(sys.argv) > 4 else 3000):
    name = ''.join(rng.choice('abcXYZ01 ') for _ in range(rng.randint(0, 40)))
    acts = [(rng.choice(codes + [0x41] * 20 + list(MODS) * 3 + list(BTN) * 3), rng.choice([0, 1, 1, 2, 3]),
             rng.choice([0, 1, 10, 255, 256, 0xffff, 0x10000, 0xfffff, 0x100000, 0xffffffff, rng.randint(0, 1 << 32 - 1)]),
             rng.choice([0, 1, 3, 0x7f, 0x80, 0xff, 0x100, 0xffffff01]))
            for _ in range(rng.randint(0, 25))]
    devtype = rng.choice([None, 0, 1, 2])
    a, b = driver(name, acts, devtype), model(name, acts, devtype)
    if a != b:
        bad += 1
        if bad <= 5:
            print('MISMATCH', name, acts, devtype)
            print('  driver', a.hex())
            print('  model ', b.hex())
print(f'{t + 1} random macros, {bad} differ; log calls {sum(1 for c in e.calls if c[0] == "log")}')
