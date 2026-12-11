#!/usr/bin/env python3
"""Unpack an InstallShield self-extracting .exe.

    isoverlay.py INSTALLER.exe OUTDIR

7z opens the PE sections of these and nothing else, so the output directory fills with
.text and .rsrc and the package looks unpacked. That is how 37 Redragon keyboard packages
(K530 through K630, and the K552P-KR builds) stayed unreadable: their driver and its key
layout live in a cabinet that no general unpacker reaches.

The payload is the PE overlay, which is everything past the last section's raw data. It is a
flat run of records with no table in front of them, each one:

    name \\0 path \\0 version \\0 size \\0 data[size]

where `size` is decimal ASCII and `path` is where the installer would have put the file on
the target. Nothing states how many records there are: the run ends when the next four
NUL-terminated strings are not a record, which is what `records` tests for.

The files that matter are the InstallShield cabinet (`data1.hdr`, `data1.cab`, `data2.cab`),
which `unshield` then opens:

    isoverlay.py SETUP.exe out/
    unshield -d out/cab x out/data1.cab

The archive names what to call each file, never where to put it: every name is reduced to
its basename, so a crafted record cannot write outside OUTDIR.
"""
import os
import pathlib
import struct
import sys

# a record's four strings are a name, a path, a version and a decimal size; none of them is
# anywhere near this long, and the bound is what stops a scan from running off into the data
FIELD_MAX = 260


def overlay_at(b):
    """Offset of the PE overlay: the end of the last section's raw data."""
    if b[:2] != b'MZ':
        raise SystemExit('not a PE file')
    pe = struct.unpack_from('<I', b, 0x3c)[0]
    if b[pe:pe + 4] != b'PE\0\0':
        raise SystemExit('not a PE file: no PE signature')
    nsec = struct.unpack_from('<H', b, pe + 6)[0]
    opt = struct.unpack_from('<H', b, pe + 20)[0]
    secs = pe + 24 + opt
    return max(sum(struct.unpack_from('<II', b, secs + 40 * i + 16)) for i in range(nsec))


def records(b, at):
    """Every overlay record from `at` on, while they still read as records."""
    while at < len(b):
        fields, p = [], at
        for _ in range(4):
            z = b.find(b'\0', p)
            if z < 0 or z - p > FIELD_MAX:
                return
            fields.append(b[p:z])
            p = z + 1
        name, path, ver, size = fields
        if not size.isdigit():
            return
        n = int(size)
        if p + n > len(b):
            return
        yield os.fsdecode(name), os.fsdecode(path), os.fsdecode(ver), n, p
        at = p + n


def unpack(src, dest):
    b = pathlib.Path(src).read_bytes()
    dest = pathlib.Path(dest)
    dest.mkdir(parents=True, exist_ok=True)
    n = 0
    for name, path, ver, size, off in records(b, overlay_at(b)):
        out = dest / pathlib.PurePath(name.replace('\\', '/')).name
        out.write_bytes(b[off:off + size])
        print(f'  {out.name:24} {size:9} bytes  {ver:12} {path}')
        n += 1
    if not n:
        raise SystemExit('no record in the overlay: not an InstallShield package?')
    print(f'{n} files -> {dest}')


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    unpack(sys.argv[1], sys.argv[2])
