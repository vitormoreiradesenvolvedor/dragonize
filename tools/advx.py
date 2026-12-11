#!/usr/bin/env python3
"""Unpack an Advanced Installer self-extracting .exe.

    advx.py INSTALLER.exe OUTDIR

Neither innoextract nor 7z opens these: 7z dumps the PE sections instead, so the directory
looks unpacked and the failure is silent. That is how three Redragon keyboard packages
(K512-RGB, K513-RGB, K515-RGB) stayed unreadable.

The layout is a footer. The file ends with the marker "ADVINSTSFX", and the records sit in
front of it, each one:

    u32 flags | u32 xor | u32 size | u32 offset | u32 name_len | name (UTF-16LE, name_len chars)

`offset` and `size` address the payload in the same file. `xor` bit 1 means the first 0x200
bytes of that payload are stored complemented, which is all the obfuscation there is.

The records are found by scanning rather than by following a table pointer, and each one has
to agree with the file it claims (inside the file, a printable name of the stated length)
before it is believed. A scan cannot be fooled into writing outside the output directory
either: every name is reduced to its basename.
"""
import pathlib
import re
import struct
import sys

MARKER = b'ADVINSTSFX'
XOR_HEAD = 0x200


def records(b):
    """Every footer record that agrees with the file it describes."""
    end = b.rfind(MARKER)
    if end < 0:
        raise SystemExit('not an Advanced Installer package: no ADVINSTSFX marker')
    out, seen = [], set()
    # names are UTF-16LE and printable; the five dwords in front of one are its record
    for m in re.finditer(rb'(?:[\x20-\x7e]\x00){4,}', b[:end]):
        at = m.start()
        if at < 20:
            continue
        flags, xor, size, off, nlen = struct.unpack_from('<5I', b, at - 20)
        if nlen * 2 != m.end() - at or not 0 < size <= len(b) or off + size > len(b):
            continue
        # a coincidental run of printable UTF-16 can satisfy the lengths; the two small
        # fields will not, and a real record names a file rather than a sentence
        if flags > 0xff or xor > 0xff:
            continue
        name = b[at:m.end()].decode('utf-16le')
        if not re.fullmatch(r'[^\x00-\x1f<>:"/|?*]+', name):
            continue
        if name in seen:
            continue
        seen.add(name)
        out.append((name, flags, xor, size, off))
    return out


def unpack(src, dest):
    b = pathlib.Path(src).read_bytes()
    dest = pathlib.Path(dest)
    dest.mkdir(parents=True, exist_ok=True)
    n = 0
    for name, flags, xor, size, off in records(b):
        data = bytearray(b[off:off + size])
        if xor & 2:
            for i in range(min(XOR_HEAD, len(data))):
                data[i] ^= 0xff
        # the archive names what to call the file, never where to put it
        out = dest / pathlib.PurePath(name.replace('\\', '/')).name
        out.write_bytes(data)
        print(f'  {out.name:28} {size:9} bytes  flags {flags:#x} xor {xor:#x}')
        n += 1
    if not n:
        raise SystemExit('marker found but no record agreed with the file')
    print(f'{n} files -> {dest}')


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    unpack(sys.argv[1], sys.argv[2])
