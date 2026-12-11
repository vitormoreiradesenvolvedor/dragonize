#!/usr/bin/env python3
"""Second pass: the InstallShield packages, which 7z only splits into PE sections.

    python3 -I tools/re/fleet/fix_installshield.py [SUBSTRING]

`extract_all.py` tries 7z on an .exe it does not recognise, and on these 7z succeeds: it
writes out `.text`, `.rdata`, `.rsrc` and `[0]` and returns 0, so the package is marked
unpacked and the driver inside it is never seen. That is the same disguise the Inno 6.3
failure wore, and `fix_inno63.py` is the same kind of answer.

The payload is the PE overlay, which `tools/isoverlay.py` reads, and the InstallShield
cabinet it holds, which `unshield` opens:

    <exe>.isx.x/            data1.cab, data1.hdr, data2.cab, setup.exe, ...
    <exe>.isx.x/cab/        DefaultComponent/<model>.exe, HidServ.dll, Lang0409.ini
                            Files1/Main.ini, main_normal.jpg

which is what `gen_hidserv.py` reads. Idempotent: a package whose `cab` is already there is
left alone. The PE-section directory is removed once the real one is in place, so the next
pass over the fleet does not have to tell them apart again.
"""
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

X = pathlib.Path('~/.cache/redragon-all/x').expanduser()
ISOVERLAY = pathlib.Path(__file__).resolve().parents[2] / 'isoverlay.py'
HEAD = 4 << 20


def show(p):
    """A path these packages can actually be printed with: many names are GBK, which the
    filesystem hands back as surrogates that stdout refuses."""
    return os.fsencode(p).decode('utf-8', 'replace')


def run(cmd):
    return subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace')


def is_installshield(p):
    """The marker, and no Inno or Nullsoft one: those have their own passes."""
    with open(p, 'rb') as h:
        head = h.read(HEAD)
    return b'InstallShield' in head and not any(s in head for s in (b'Inno Setup', b'Nullsoft'))


def unshield(out, cab):
    """Open the cabinet from a short path, then move the result next to the package.

    unshield builds its filenames in fixed buffers, so it refuses a cabinet whose path is
    long -- and these packages nest a zip inside a directory whose name is a Chinese
    sentence, which is how one K552RGB build failed while the identical cabinet in another
    opened. The cabinet is copied to a short temporary path instead of being opened in
    place.
    """
    with tempfile.TemporaryDirectory(prefix='isx') as tmp:
        tmp = pathlib.Path(tmp)
        for f in cab.parent.glob('data*.*'):
            shutil.copy2(f, tmp / f.name)
        r = run(['unshield', '-d', str(tmp / 'cab'), 'x', str(tmp / cab.name)])
        made = tmp / 'cab'
        n = sum(1 for f in made.rglob('*') if f.is_file()) if made.is_dir() else 0
        if n:
            shutil.rmtree(out / 'cab', ignore_errors=True)
            shutil.move(str(made), str(out / 'cab'))
        return r, n


def main():
    only = sys.argv[1].lower() if len(sys.argv) > 1 else None
    if not shutil.which('unshield'):
        raise SystemExit('unshield is not installed: brew install unshield')
    done = skipped = failed = 0
    for exe in sorted(X.rglob('*.exe')):
        if only and only not in str(exe).lower():
            continue
        if exe.stat().st_size < 1 << 20 or '.isx.x' in str(exe) or not is_installshield(exe):
            continue
        out = exe.with_name(exe.name + '.isx.x')
        if (out / 'cab').is_dir():
            skipped += 1
            continue
        print(f'\n{show(exe.relative_to(X))}')
        r = run([sys.executable, '-I', str(ISOVERLAY), str(exe), str(out)])
        cab = out / 'data1.cab'
        if not cab.exists():
            print('   ', r.stdout.strip().splitlines()[-1] if r.stdout.strip() else 'no overlay')
            shutil.rmtree(out, ignore_errors=True)
            failed += 1
            continue
        u, files = unshield(out, cab)
        if not files:
            print('   unshield got nothing:', u.stdout.strip().splitlines()[-1:])
            failed += 1
            continue
        print(f'    {files} files out of the cabinet')
        # the PE-section directory 7z left behind, which is what made the failure silent
        junk = exe.with_name(exe.name + '.x')
        if (junk / '.text').exists():
            shutil.rmtree(junk, ignore_errors=True)
            print('    dropped the PE sections 7z had left in its place')
        done += 1
    print(f'\n{done} unpacked, {skipped} already there, {failed} failed')


if __name__ == '__main__':
    main()
