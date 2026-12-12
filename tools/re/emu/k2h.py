"""Both keyinfo_to_hardware_code of OemDrv de7646c7 over every key binding: CDev916KB's
(FUN_004872f0, the registry's own format) and CDevG5KB's (FUN_0048b7c0, the Fw=24 block)."""
import json
import struct
import sys

sys.path.insert(0, sys.argv[1])
from pe_emu import Emu, HEAP

e = Emu(sys.argv[2])
e.stub(0x6474f0, 'log')
KI = e.alloc(bytes(0x40))
DEV = e.alloc(bytes(0x40))
SUB = e.alloc(bytes(0x40))


def run(fn, ki, devtype=None):
    e.uc.mem_write(KI, ki.ljust(0x40, b'\0'))
    if devtype is None:
        e.uc.mem_write(DEV + 0x10, struct.pack('<I', 0))
    else:
        e.uc.mem_write(DEV + 0x10, struct.pack('<I', SUB))
        e.uc.mem_write(SUB + 0x10, struct.pack('<I', devtype))
    args = [KI] if fn == 0x4872f0 else [KI, DEV]
    try:
        return e.call(fn, args=args) & 0xffffffff
    except RuntimeError as err:
        return f'fault {err}'


def ki(major, minor, b4=0, b5=0, b6=0, b7=0, param=0, w10=0):
    d = bytearray(0x20)
    struct.pack_into('<I', d, 0, (major << 24) | minor)
    d[4], d[5], d[6], d[7] = b4, b5, b6, b7
    struct.pack_into('<I', d, 8, param & 0xffffffff)
    struct.pack_into('<H', d, 10, w10)  # overlaps param's high half on purpose: read as the driver reads
    return bytes(d)


rows = []
def add(desc, k):
    a = run(0x4872f0, k)
    b = run(0x48b7c0, k, None)
    c = run(0x48b7c0, k, 1)
    rows.append(dict(ki=k[:12].hex(), desc=desc, c916=a, g5=b, g5_type1=c))

for major in (1, 3, 4, 6, 7, 8):
    for minor in range(0x100):
        add(f'{major}/{minor:#x}', ki(major, minor))
for mods in range(0x100):
    for vk in range(0x100):
        add(f'2 mods={mods:#x} vk={vk:#x}', ki(2, 0, mods, vk))
for vk2 in range(1, 0x100):
    add(f'2 vk=0x41 vk2={vk2:#x}', ki(2, 0, 0, 0x41, vk2))
    add(f'2 mods=1 vk=0x41 vk2={vk2:#x}', ki(2, 0, 1, 0x41, vk2))
for p in (0, 1, 0x1234, 0x10203, 0xa5a5a5a5, 0xffffffff):
    add(f'9/0 param={p:#x}', ki(9, 0, param=p))
    for w in (0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0x41, 0):
        add(f'8/0xa4 param={p:#x} w10={w:#x}', ki(8, 0xa4, param=p, w10=w))
    add(f'8/0xa6 param={p:#x}', ki(8, 0xa6, param=p))
json.dump(rows, open(sys.argv[3], 'w'))
faults = sum(1 for r in rows if isinstance(r['c916'], str) or isinstance(r['g5'], str) or isinstance(r['g5_type1'], str))
print(len(rows), 'bindings,', faults, 'faulted')
