#!/usr/bin/env python3
"""Download every Redragon driver package the vendor lists.

The registry in `src/models_data.rs` is generated from these packages, and for a
while it could not be regenerated because the downloads had been deleted and
nothing in the tree knew how to fetch them again. This is that missing step, so
the whole chain runs from nothing:

    fetch_all.py            -> ~/.cache/redragon-all/dl/
    extract_all.py <dl dir> -> ~/.cache/redragon-all/x/
    gen_*.py                -> src/models_*.rs

Idempotent: a file already downloaded with a plausible size is left alone, so it
can be re-run after a failure or after the vendor adds products.

The packages are untrusted input. This only writes files; unpacking them is
`extract_all.py`'s job and happens in a directory of its own.
"""
import http.cookiejar
import json
import pathlib
import re
import sys
import urllib.parse
import urllib.request

SITE = 'https://www.redragonzone.com'
WORK = pathlib.Path('~/.cache/redragon-all').expanduser()
UA = 'Mozilla/5.0 (X11; Linux x86_64)'
MIN = 1 << 13  # a real installer is never this small; an error page often is


def index():
    """The JSON behind software.html, cached on disk."""
    cache = WORK / 'list.json'
    if cache.exists():
        return json.loads(cache.read_text())
    out, page = [], 1
    while True:
        url = f'{SITE}/download/list?page={page}&categoryId=&keyword='
        with urllib.request.urlopen(url, timeout=120) as r:
            d = json.load(r)['data']
        out += d['list']
        if page >= d['pageCount']:
            break
        page += 1
    WORK.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps(out, indent=1))
    return out


def safe(s):
    return ''.join(c if c.isalnum() or c in '-_.' else '_' for c in (s or ''))[:60]


def name_of(e):
    url = e['driverUrl']
    ext = pathlib.PurePosixPath(urllib.parse.urlparse(url).path).suffix.lower()
    if ext not in ('.exe', '.zip', '.rar', '.7z', '.msi'):
        ext = '.bin'
    return f"{e.get('id', 0)}-{safe(e.get('name'))}{ext}"


def gdrive(url, dest):
    """A few of the vendor's packages are parked on Google Drive.

    Drive serves an interstitial for anything large instead of the file, so the form it hands
    back is filled in and sent again: its fields carry the confirm token and a per-request uuid,
    which is why they are read off the page rather than guessed.
    """
    m = re.search(r'/d/([\w-]{20,})', url) or re.search(r'[?&]id=([\w-]{20,})', url)
    if not m:
        raise OSError('no file id in the Drive link')
    jar = http.cookiejar.CookieJar()
    op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
    op.addheaders = [('User-Agent', UA)]
    base = 'https://drive.usercontent.google.com/download'
    with op.open(f'{base}?id={m.group(1)}&export=download', timeout=300) as r:
        if 'text/html' not in (r.headers.get('Content-Type') or ''):
            return save(r, dest)
        page = r.read(1 << 20)
    form = {k.decode(): v.decode() for k, v in re.findall(rb'name="([^"]+)"\s+value="([^"]*)"', page)}
    if 'confirm' not in form:
        raise OSError('Drive asked for something other than a confirmation')
    with op.open(f'{base}?{urllib.parse.urlencode(form)}', timeout=900) as r:
        return save(r, dest)


def save(r, dest):
    tmp = dest.with_suffix(dest.suffix + '.part')
    with tmp.open('wb') as f:
        while chunk := r.read(1 << 20):
            f.write(chunk)
    if tmp.stat().st_size < MIN:
        tmp.unlink()
        raise OSError(f'only {MIN} bytes or fewer came back')
    tmp.replace(dest)
    return dest.stat().st_size


def fetch(url, dest):
    if not urllib.parse.urlparse(url).netloc:
        url = SITE + url
    req = urllib.request.Request(url, headers={'User-Agent': UA})
    with urllib.request.urlopen(req, timeout=900) as r:
        return save(r, dest)


def main():
    only = sys.argv[1] if len(sys.argv) > 1 else None
    dl = WORK / 'dl'
    dl.mkdir(parents=True, exist_ok=True)
    want = [e for e in index() if e.get('driverUrl')]
    if only:
        want = [e for e in want if only.lower() in (e.get('name') or '').lower()]

    report, done, kept, failed = [], 0, 0, 0
    for i, e in enumerate(want, 1):
        dest = dl / name_of(e)
        url = e['driverUrl']
        host = urllib.parse.urlparse(url).netloc
        if dest.exists() and dest.stat().st_size >= MIN:
            kept += 1
            continue
        try:
            n = gdrive(url, dest) if 'drive.google.com' in host else fetch(url, dest)
            done += 1
            print(f'[{i}/{len(want)}] {dest.name} {n >> 10} KiB', flush=True)
        except Exception as ex:
            failed += 1
            report.append(f'FAIL   {e.get("name")} {url} :: {type(ex).__name__} {ex}')
            print(f'[{i}/{len(want)}] FAILED {e.get("name")}: {ex}', flush=True)

    (WORK / 'fetch-report.txt').write_text('\n'.join(report) + '\n')
    print(f'\ndownloaded {done}, already had {kept}, could not get {failed}')
    print(f'what could not be got: {WORK / "fetch-report.txt"}')


if __name__ == '__main__':
    main()
