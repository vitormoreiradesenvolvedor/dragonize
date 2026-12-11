#!/usr/bin/env python3
"""Find a package that was written down under the old unpack layout.

extract_all.py lays packages out as `x/<category>/<package>/...`, and several generators carry
hand-curated paths from when the categories were `Mouses`, `Teclados` and `Combos_Teclado_Mouse`
and the package directory was the retail name ("Hydra M805"). Downloading from the vendor
instead gives one category and names each package after its download id
("x/all/121-STORMRAGE_AIR_M718-AIR"), so every one of those paths stopped resolving and the
generators holding them died on FileNotFoundError.

`resolve` takes such a path and finds the same package wherever it now lives: the category
component is ignored, the package component is matched on its letters and digits alone (so
"Hydra M805" finds "307-HYDRA_M805"), and whatever followed it has to still be there, which is
what keeps a loose name match from answering with the wrong tree.
"""
import pathlib
import re

X = pathlib.Path('~/.cache/redragon-all/x').expanduser()


def code(s):
    return re.sub(r'[^A-Z0-9]', '', str(s).upper())


def resolve(old, root=X):
    """The current path of a package written as `x/<category>/<package>[/tail...]`, or None."""
    parts = pathlib.PurePath(old).parts
    if parts and parts[0] == 'x':
        parts = parts[1:]
    if not parts:
        return None
    # the first component was the category when there were several; with one it is the package
    cats = [d for d in sorted(root.iterdir()) if d.is_dir()] if root.exists() else []
    for drop in (1, 0):
        want, tail = parts[drop:][:1], parts[drop:][1:]
        if not want:
            continue
        for cat in cats:
            for pkg in sorted(cat.iterdir()) if cat.is_dir() else []:
                if not pkg.is_dir() or code(want[0]) not in code(pkg.name):
                    continue
                hit = pkg.joinpath(*tail)
                if hit.exists():
                    return hit
                # The tail moved too. The old layout nested the retail name twice
                # ("Hydra M805/Hydra M805/setup.exe.x") and named an Inno tree "inno.x", where
                # the current extractor writes "<installer>.exe.x". So fall back to the tail's
                # last component anywhere under this package, and only when exactly one answers:
                # with several, the path said which and guessing would hand back another tree.
                if tail:
                    deep = [d for d in pkg.rglob(tail[-1]) if d.exists()]
                    if len(deep) == 1:
                        return deep[0]
    return None


def one(old, root=X):
    """`resolve`, raising rather than returning None, so a caller fails where the path is."""
    hit = resolve(old, root)
    if hit is None:
        raise FileNotFoundError(f'no package under {root} matches {old}')
    return hit
