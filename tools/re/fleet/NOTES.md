# Redragon software fleet (2026-11-05)

Source: the vendor, via `fetch_all.py`, which walks the download list and saves every package
with a `driverUrl` into `~/.cache/redragon-all/dl/`. It is idempotent, so it can be re-run after
a failure or after Redragon adds products, and it takes a substring to fetch one product:
`fetch_all.py M656`. As of 2026-12-10 the list holds 938 entries, 649 with a package: 622 served
by the site, 22 parked behind Google Drive's confirm page (listed in `fetch-report.txt`, by hand)
and 5 on subdomains.

This replaces the old `~/Downloads/Regradon_Softwares` (494 downloads, `INDICE.csv`), which was
deleted; for a while that made `src/models_data.rs` a generated file that could not be
regenerated, because nothing in the tree knew how to fetch its input again.

## What regenerates today, and what does not (2026-12-11)

The inputs are back: 640 of the 649 packages the vendor lists are downloaded and 641 unpacked.
The pipeline on top of them is not whole yet, so `regen.sh` cannot be run as it stands.

### The Advanced Installer packages, and advx.py rewritten (2026-12-11)

Three keyboard packages (K512-RGB, K513-RGB, K515-RGB) are Advanced Installer, which neither
innoextract nor 7z opens: 7z dumps the PE sections instead, so the directory looks unpacked
and the failure is silent. That is the same disguise the Inno 6.3 failure wore.

`tools/advx.py` was referenced in these notes but was not in the tree, so the format was
worked out again. It is a footer. The file ends with the marker `ADVINSTSFX`, and the records
sit in front of it:

    u32 flags | u32 xor | u32 size | u32 offset | u32 name_len | name (UTF-16LE)

`offset` and `size` address the payload in the same file, and `xor` bit 1 means its first
0x200 bytes are stored complemented, which is the whole of the obfuscation. For the K513:

| name | flags | xor | size | offset |
|---|---|---|---|---|
| 2052.dll | 0xc | 0 | 0xc400 | 0x204c00 |
| ShinetekTools.msi | 0 | 2 | 0x127800 | 0x211000 |
| MainFeature.cab | 1 | 2 | 0x8e53bb | 0x338800 |
| ChineseSimplified.cab | 1 | 2 | 0x2be3 | 0xc1dbbb |
| English.cab | 1 | 2 | 0x2be3 | 0xc2079e |
| Redragon K513-RGB setup v1.0.0.7.ini | 3 | 0 | 0x318 | 0xc23381 |

Records are found by scanning for the UTF-16 names rather than by following a table pointer,
and each candidate has to agree with the file it claims before it is believed: the stated
name length, a payload inside the file, and the two small fields actually small. Without that
last test a coincidental run of printable UTF-16 passes, and one does in the K513. Names are
reduced to their basename on the way out, so a scan cannot be talked into writing elsewhere.

`MainFeature.cab` then opens with 7z into `<pkg>/advinst.x/cab/`, 79 files, and the driver is
the SOUI "Shinetek" app: `config.xml` carries `<usb vid pid interface subdevice>` and
`positions.xml` the key rectangles.

With that, `gen_shinetek.py` runs again and its three products agree with the registry slot
for slot: K513-RGB 103 keys at 1a2c:841c, K512-RGB 103 at 4b4d, K515-RGB 97 at 4c4d. Those
entries had never been checked against their packages, because the packages could not be
read.

## The installers need an innoextract newer than the packaged one

The vendor ships Inno Setup 6.3 installers and `innoextract 1.9`, which is what Fedora packages,
reads up to 6.0.5. It does not fail loudly: it prints `Unexpected setup data version: 6.3.0`,
extracts nothing, and `extract_all.py` then falls back to `7z`, which happily unpacks the PE
sections (`.text`, `.itext`, `.data`) instead of the payload. The result looks like a package
that unpacked, so this hid 173 of the 641 packages until they were counted.

`extract_all.py` takes the binary from `$INNO`:

    INNO=~/.cache/dragonize-tools/innoextract-6.3/run \
      python3 -I tools/re/fleet/extract_all.py ~/.cache/redragon-all/src

That one is `innoextract 1.10-dev` (reads up to 6.3.3), built from dscharrer/innoextract master
in the `wine` Fedora 44 toolbox, which is where the Boost the host does not have lives:

    podman start wine
    podman exec wine bash -lc 'sudo dnf install -y cmake gcc-c++ boost-devel xz-devel'
    podman exec wine bash -lc 'git clone --depth 1 https://github.com/dscharrer/innoextract D &&
      cmake -S D -B D/b -DCMAKE_BUILD_TYPE=Release && cmake --build D/b -j4'

The container runs under a mapped uid, so its build tree is not writable from the host: tar the
binary and its Boost libraries out of it and unpack them where the host can run them, with a
wrapper that sets `LD_LIBRARY_PATH`. `~/.cache/dragonize-tools/innoextract-6.3/run` is that.
Re-extracting a package already marked done means deleting its `.done` first.

Runs now:
- `fetch_all.py`, `extract_all.py`, `fingerprint.py`, `classify.py`
- `fix_installshield.py`, the InstallShield second pass (below)
- `audit_registry.py`, which needs nothing but the packages and the registry
- `audit_emu.py`, the same for the generator dumps already under `emu/`
- `gen_via.py OUT.json PHOTO_DIR` and `gen_duilib_kb.py OUT.json`
- `gen_compx_ids.py`, which fetches its own packages
- `gen_hidserv.py`, once `fix_installshield.py` has run: 32 builds out of 46 packages

### The InstallShield packages, and isoverlay.py rewritten (2026-12-11)

Forty-six packages are InstallShield, and none of them had been unpacked in this fleet: there
was not one `isx.x` directory. `extract_all.py` tries 7z on an .exe it does not recognise, and
on these 7z succeeds -- it writes `.text`, `.rdata`, `.rsrc` and returns 0 -- so the package was
marked unpacked and the driver inside was never seen. The same disguise as the Inno 6.3 failure.

`tools/isoverlay.py` was named in these notes but was not in the tree, so the format was worked
out again. It is the PE overlay, a flat run of records with no table in front of them:

    name \0 path \0 version \0 size \0 data[size]

`size` is decimal ASCII; the run ends where the next four strings stop reading as a record. The
K552RGB build holds nine: `data1.cab`, `data1.hdr`, `data2.cab`, `ISSetup.dll`, `layout.bin`,
`setup.exe`, `setup.ini`, `setup.inx`, `_Setup.dll`. `unshield` then opens the cabinet, 124
files, with `DefaultComponent/<model>.exe`, `HidServ.dll`, `Lang0409.ini` and `Files1/Main.ini`.

One thing to know: `unshield` builds its filenames in fixed buffers and refuses a cabinet whose
path is long. Two packages held a byte-identical cabinet and only one opened, because the other
nests a zip inside a directory whose name is a Chinese sentence. `fix_installshield.py` copies
the cabinet to a short temporary path before opening it.

### What the audit covers now (2026-12-11)

`audit_registry.py` reads the HidServ family too, through `gen_hidserv.py`'s own reader rather
than a copy of it. It went from `213 agree / 0 disagree / 0 packages with no entry` and 208
entries it could not read, to **244 agree / 1 disagree / 0 with no entry** and 178 unread.

What it found, and what was done:
- The APAS K535-KB / K535-KR and the CASS K645W-GP-RGB had no entry at all. Both are now in the
  registry (`hs_entry.py`), which is why `MODELS.len()` is 393.
- The GAMINC ESSENTIALS S129W is the K630-RGB's build under another name, key for key, so the
  entry it already had covers it. The audit says so rather than calling it unknown.
- One K630 build (the `SP 8503`, `DRAGONBORN 7041` and `K630W-RGB 7401` packages share it) draws
  its keys elsewhere than the entry does. The key table and every default agree; the vendor
  ships two drawings of this model and the registry holds the other one. That build's packages
  have no `Lang0409.ini`, so its lighting modes do not read either -- an entry made from it
  would be worse than the one there.

Seventeen more packages differ from their entry in geometry alone, always with the key table and
the defaults agreeing: the vendor ships several builds per model and the registry holds one.

### The xyui family, audited too (2026-12-11)

`gen_xyui.py` runs as it stands, and its 31 builds were held against the registry the same
way. These products have an id of their own, so matching needs no names.

- 30 of the 31 agree with their entry.
- **K705WG-R-PRO, 1a2c:7301, was in no entry at all** -- not that id, not that model. The app
  would have answered "id not in the registry" to it, which is issue #2's and #43's shape.
  `xy_entry.py` built the entry; `MODELS.len()` is 394.
- The two that looked different were the two whose skin is wider than 650: the rule is that
  the vendor's keyboard image is used as it is, and only a wider one is resized to 650 with
  its rectangles scaled. Under that rule they agree too.

Its skin draws 68 of the 104 keys its table holds. The other 36 are kept in the entry with no
rectangle, as 40 products already do, so the spare cells in the key tab reach them; leaving
them out of the entry is what would make them unassignable. That is why the unplaced-key
ratchet in `models.rs` went from 192 to 213.

### The duilib keyboards, which the generator could not see (2026-12-11)

`gen_duilib_kb.py` reported zero keyboards, and the reason was one line: it kept only packages
whose path starts with `Teclados/`, the old download layout. `fetch_all.py` writes everything
under `x/all/` now, so the filter matched nothing and the generator said zero without failing.
With it gone, 12 builds come out, and three of them are in no registry entry:

| product | id | keys |
|---|---|---|
| K774-WL | 320f:22ab (alt 22aa) | 84 |
| K711GBP-WL | 320f:511b (alt 511c) | 87 |
| the S164W / S163 combo's keyboard | 320f:22ab (alt 22aa) | 90 |

The S164W combo's keyboard ships in four packages (S164W, S163, S164 and the MIRAGE MAX
M690-MAX), byte-identical skin and layout in all of them, so it is one entry. The registry held
only the mouse half of that combo, at 22a9.

Two things found on the way:

- The K774-WL came out with 166 rectangles over 86 slots, 80 of them twice. These skins repeat
  the whole layout once per legend set, each set in a `SelectPanel`, and the generator cut at
  the panel literally named `keyboard_device_key_light_1`; this skin's second set is in panel 3.
  It now cuts at whichever panel opens after the first key button, which takes the K774-WL to 84
  and leaves the other eleven builds untouched.
- The "K708AK-RGB-PRO / K708GF-RGB-PRO" build is the entry already there as
  `k724sp-rgb-pro-k708rgb-pro`: 81 keys, same rectangles. The vendor sells one keyboard under
  several names, and matching on the name alone would have added a duplicate.

The three entry writers were held to the entries already there: `hs_entry.py` reproduces KB173
(K589-RGB), `xy_entry.py` reproduces KB131 (K521-E) and `du_entry.py` reproduces KB197
(K654-RGB), byte for byte, including every rectangle and every lighting mode.

`hs_entry.py` writes one entry from one package. The geometry rule it uses was confirmed against
the entries already there: crop the vendor photo to the bounding box of its keys plus a 14 pixel
margin, resize to 650 wide, scale the rectangles with it. For K589-RGB, K596-RGB, K563-RGB and
K630-RGB that reproduces all 97, 97, 97 and 60 rectangles to the pixel.

Does not run yet, and why:
- `emu/` is empty. Every `gen_*.py` writes a json there and `regen.sh` reads all of them, so the
  json files have to be rebuilt before the registry can be.
- `emu/9e8c21b1`, the RDCfg emulation dump that `regen.sh` passes as `--emu`, is gone with it.
  Rebuilding it means importing that RDCfg build into Ghidra, running `resolve_rdcfg.py` for its
  map, then `emu_rdcfg_build.sh`.
- `regen_args.txt` pointed at the old `x/<category>/<package>` layout. Re-pointed at the new one
  (the S129W package unpacks to the same shape under `x/all/1109-...`), and both paths exist
  again, so this one is done.

And one thing to get right when it does run: the 649 are more than the 494 the registry was
built from, but not necessarily a superset. A product the vendor has stopped listing would
disappear from a straight regeneration, so the result has to be diffed against the registry and
merged, never swapped in. `audit_registry.py` names what is missing in the other direction.

Re-downloading one package by hand: `https://www.redragonzone.com/download/list?page=1&categoryId=&keyword=M916`
(the JSON behind software.html; `data.list[].driverUrl` is a `/fs/show/<id>.{exe,zip,rar}` path,
`data.pageCount` pages). Unpacking: Inno `innoextract -s`, NSIS niuniu `7z x` then `7z x app.7z`
(e.g. the duilib M916-LIT), Advanced Installer / InstallShield as below.

Work dir (outside repo, regenerable): `~/.cache/redragon-all/`
- `list.json` the download index, `dl/` the packages (`fetch_all.py`)
- `x/<cat>/<pkg>/` unpacked (`extract_all.py`; Inno 6.3 via innoextract master,
  6.4 via dscho's fork `tools/inno-dscho`, both built in `tools/`); `fix_inno63.py` = 2nd pass
- `fp.json` (`fingerprint.py`), `inventory.tsv` (`classify.py`: pkg, family, main exe, usb ids)
- `ghidra/{bin,proj,out}`: one Ghidra project per binary; `out/*.feat.tsv` (FuncFeatures.java),
  (Ghidra 12.2 wants JDK 25, `JAVA_HOME=.../jdk-25`, and refuses a project path with a dot
  element, so `proj` cannot live under `~/.cache`: `analyzeHeadless <proj> <name> -import BIN
  -scriptPath . -postScript Decomp.java OUT.c <spec>`, then `-process BIN -noanalysis` to
  decompile more out of the saved project)
  `out/*.c` (Decomp.java)
- 2026-11-06 2nd pass, no Wine needed (`extract3.log`):
  * Advanced Installer SFX (K513-RGB, SHIVA K515-RGB, Shiva K512-RGB): `tools/advx.py` reads the
    file table before the trailing "ADVINSTSFX" (xor flag 2 = first 0x200 bytes ^ 0xff) ->
    `<pkg>/advinst.x/` (MainFeature.cab via 7z -> `cab/`). Driver = SOUI "Shinetek" app, 1a2c:841c /
    4b4d / 4c4d (config.xml `<usb vid pid interface subdevice>`).
  * InstallShield (37 "other" keyboards K530..K630, K552P-KR EU/ES): `tools/isoverlay.py` (PE overlay =
    `name\0 path\0 version\0 size\0 data` records) + `unshield` (brew) on Disk1/data1.cab ->
    `<pkg>/isx.x/cab/`. All share one HidServ.dll (d97af6af, generic HID wrapper); layout in
    Files1/Main.ini (UTF-16, `KEY_<scancode set 1, 0x80|ext> = x,y,w,h,"name"`), photo main_normal.jpg.
  * Inno 6.4 (M998-ULT, K729RGB-M): `tools/inno-dscho/build/innoextract` -> `<pkg>/inno.x/`.
- Not a driver package (VIA / web drivers): K754, K742, K715 PRO, K717WB, K751 (QMK VIA json or a PDF
  with a web-driver URL).

## Families (packages)

| family | pkgs | driver | usb | notes |
|---|---|---|---|---|
| sino-oem | 140 | OemDrv.exe (MFC, "BY" OEM) | 258a:xxxx (Sinowealth), 25a7 | Cfg.ini driven; kb + mice + combos |
| sino-kbd | 70 | KeyboardDrv.exe | 258a | Cfg.ini driven keyboards |
| xyui | 50 | 700N(0X3B4F)defineV9 / DeviceDriver.exe, XYUI.dll | 1a2c | keyboards |
| holtek-rdcfg | 39 | RDCfg.exe (13 builds) | 04d9 | already the app's base |
| holtek-ldcfg/mmcfg | 15 | ldcfg.exe+hid.exe / MMCfg.exe | 04d9 | all PIDs in RDCfg list except Mammoth M801 (fa56, MMCfg) |
| mdb | 36 | "Mouse Drive Beta.exe" | 3554 (CompX) etc | Config.ini (base64 ids "Redragon"+hex), driver_sensor.h |
| hidusb | 17 | Qt + HIDUsb.dll (3 with .pdb/.obj!) | 3554? | same vendor as mdb (driver_sensor.h) |
| duilib | 25 | DuiLib+osConfLib (NSIS niuniu) | ? | mice M816-LIT, M725-LIT, M995GB-LIT... |
| jieli | 22 | Qt + jl_firmware_upgrade (magnetic kb) | ? | K617RGB-MP, K686BG-RGB-M, K580-M... |
| duilib-kb | 13 | DuiLib + opencv | ? | K719, K776, K771BGP, K708, K724 |
| other | ~25 | singletons | | |

## Holtek (RDCfg) status
- New product names vs app registry: `2935 3395` (fc71 rev 2.xx), `2761-F` (fc49 rev 4.xx)
  in the 54-model build (sha 9e8c21b1, 19 pkgs); `G881-B` (fc71 rev 1.xx) = the single-model
  builds of M724, M695(CT), M619, M995, M602-STD, M607-STD, M812-RGB, M718-AIR, M925, M923, S165
  (all report the same id; per-build data differs -> variants the user picks);
  `RD-GMMS02-BK` (fc75 rev 1.xx, M711-FPS-1 V2 build; same id range as "2915").
- match_funcs.py maps ref (old RDCfg) functions to each build; chain functions
  (LED variant 431a30, sensor 4314d0) of multi-model builds: candidates 432550/431fd0 (9e8c21b1).
  Single builds: sensor getter is the call compared with 0xcfd in the DPI writer
  (dcff7ffe: FUN_00423b30 in FUN_0044a3e0; stage data at DAT_004d0d10 + p*0x2518).

- Single-model builds read the product from `<app>/Default.bin` (QSettings INI [PRODUCT]);
  `gen_singles.py` turns them into registry entries (`gen_models.py --extra`). The Default.bin
  getters are stubbed in the emulator (env `EMU_STUB=FUN_x=hex`, Emu*.java) since QSettings
  is not emulated; resolve_rdcfg's map swaps LED/sensor getters there (they have no constants).
  - classic (cb8d6b2f dcff7ffe ddfab882 dfd3de91): VID = Mouse1^Name1, sensor = Name1^Name2.
    M711-FPS-1 V2, M995, M723-RGB, M724, M812-RGB.
  - bulk (9b650769 9d3c8b4b c278b9e3 c8986af2 eeba115f f86486fa): **VID 0x36b7**
    (Mouse1^Name1, checked in FUN_00448000 asm), sensor = hex digits of Name2 read as decimal
    (FUN_00422b10; "3311", "208"). Same memory map as the M801; a profile block (0xaf bytes
    from its base) goes in one 256-byte feature report 4 `04 f3 lo hi af 00 00 00 data`
    (FUN_00450550; EmuCall run confirmed the layout: base+2 stage, base+4+6i stages,
    +0x40 count, +0x42+4i buttons, wheel at index `Wheel`=22 -> 0x9a), macros the same way
    with len 200 (FUN_0044bab0). LED: same bytes (0x449+8p, +0x80 at 0x448+8p), sent as one
    report 3 of 0x32 bytes from 0x446 (FUN_00448c40, variant 3). The builds never read the
    mouse (no hid_get_feature_report/hid_read import) -> Dragonize reads with the classic f2
    (unverified on these firmwares). Light variant 10 (M728-AIR, build 5194b908 FUN_00449730):
    one effect for the mouse from profile 1's settings (FUN_0042bc20 uses profile 0 for
    variants 4 and 10), menu breathing / static / off only (FUN_0042c3b0 adds actions 0, 2, 7).
    Same report 3 at 0x446, 0x32 bytes: [effect 1/2/3][0] then slot 0x448
    `80 ff 00 00 02 (9-speed) 01 03`, slot 0x450 `80 00 00 ff 01 05 01 brightness`, 0x458 = 80,
    rest 0; then `02 f1 02 04` (16 bytes). No colour. Dragonize: `device::light10_block`.
  - `EmuCall.java`: run any function with stack args / pokes / stubs, dumps buffers and
    out-params (`EMU_DUMP`); `~/.cache/redragon-all/tools/emucall.sh`. One Ghidra run per
    project at a time (project lock).

## Sinowealth OemDrv (sino-ms build 86e99000)
- report 5 (6 bytes) = command: `05 CMD ...`; report 4 (520 bytes) config; report 6 (1032 bytes) big data.
- read config profile n: cmd 0x11/0x21/0x31 (FUN_00413720) then GET report 4;
  write: report 4 `[cmd][0][0x7b] ... data @7` (FUN_00413800); 0x12/0x22/0x32 = 2nd block (FUN_004138b0).
- cmd `05 83` -> 136 bytes (FUN_0040fe70), `05 84 c8` -> 1024 bytes (FUN_00410170, key matrix),
  `06 04 c8 00 40 ...` write 1024 (FUN_00410050), password `05 01 PSD...` (FUN_0040fca0, Cfg PSD=).
- FUN_00411960 = ApplySetting (keyboard: LED matrix, key matrix, Fn matrices, macros 0xcc..0xd8).
- Builds: FuncFeatures of every OemDrv.exe in the mouse packages (`tools/sino_feat.sh` in the
  work dir) + match_funcs.py against 86e99000 for 413290/413720/413800/4138b0/415260/4140d0.
  All six match in a41b18bc 62ac35b8 7a61779c 1e0b64f3 b7b42187 64858b09 f4072cc7 (gen_sino.py
  VERIFIED). The others (030c3779 987426b5 670711b3 de32d483 c1111b9b 6051954c ff62fb10 ac3d8a3f
  dbab1e04 28bab71d d483a086 5710f22a 43d56b1f 2bb2937b bede2dce) have no 0x7b general-block
  writer = older/other protocol, handled below or still skipped.

## Old OemDrv builds = CompX flash over feature report 8 (Proto::CompxFeature)
M901P-KS (5710f22a) joined BUILDS 2026-11-06 (8 functions hash-identical to 670711b3, 0x3335 table identical).
25a7:fa08 has no CID/MID: M913 / M915RGB-WL / M808-KS / M901P-KS are all listed by scan.
- Lowerdev.dll builds 670711b3 (decompiled, ghidra/out/sino-ms-670711b3.c) de32d483 6051954c
  dbab1e04 28bab71d d483a086: SendCommand FUN_00440da0 = SetFeature report 8, 17 bytes, the CompX
  packet and checksum (FUN_0043ff10); reader thread FUN_0043f7f0 ReadFile 17 bytes = input report 9
  `09 CMD STATUS .. DATA@6`, no check byte; ReadEEPROM 8 / WriteEEPROM 7 both wait for the echo
  (FUN_0043f6e0). Flash map and key codes = CompX (GetProfile FUN_00409950, code->keyinfo
  FUN_004094c0 inverted in gen_sino_old.py). Stage = x, y, flag(only X's), chk (FUN_00440a60).
  DPI: FUN_004369a0 tables (EmuCall memory dump -> emu/sino_old_builtin.json) + FUN_00437260 rules;
  the source arrays are byte-identical in the 6 builds. Cfg.ini [OPT] Sensor picks the [SENSOR_n].
- Lighting of the Lowerdev builds (2026-12-12, 670711b3 FUN_0040acc0 "Set LED", 10-byte
  WriteEEPROM each, check byte = 0x55 - sum): Cfg [OPT] ShowMainEffect / ShowLogoEffect /
  ShowDpiEffect (default 1) gate three writes. Main 0xa0 = `hw R G B speed bright chk 0 0 0`
  from profile +0xa88 (effect), +0xa8c speed step, +0xa90 brightness step (1..10; tables
  DAT_005cb237+n ff e6 d2 be aa 96 82 6e 46 28, DAT_005cb22b+n 2d 28 23 1e 19 13 0f 0a 05 03 for
  effect 3, DAT_005cb243+n 19 32 4b 64 7d 96 af c8 e1 ff), +0xa94 colour; effect 1 -> hw 2, 2 ->
  1, 3 -> 0, 0 and 4: the 7 bytes read back at 0xa0, hw 4, check redone. Logo 0x54 (+0xac0
  effect, +0xac4 brightness raw, +0xac8 speed step via DAT_005cb21f+n 01 1e 3c 5a 80 96 b4 d2
  e6 ff, +0xacc colour; effects 2 / 3 also write 0x5c; effect 0 writes `00 55` at 0x58). DPI
  0x4c (+0xaf8 effect, +0xafc, +0xb00 step via DAT_005ca40b+n). Effect defaults when changed
  (FUN_00412850): 1 brightness 10; 2, 3 speed 6 and brightness 10. Not integrated: the
  effect index of the custom combo (CComboBtn at dialog +0x8c, +0x118 = selection) is not
  tied to its labels (text tc_led_mode1..5 = Steady, Respiration, Neon, Streaming, OFF, added
  through FUN_00438bf0 / FUN_00434e00 whose stack arguments the decompile drops); FUN_00412670
  maps effect 0 / 1 / 2 / 3 to LedOpt4 / 1 / 2 / 3.
  Resolved (disassembly, FUN_00410fa0 at 0x411c60.. / 0x404f82..): items are {value, text}:
  main (list +0x1f0) Steady 1, Respiration 2, Streaming 3, OFF 0; logo (+0x15f8) Steady 1,
  Respiration 2, Neon 3, OFF 0; DPI (+0xd238) Steady 1, Respiration 2, OFF 0. WriteEEPROM takes
  the length in ECX (main 7, logo 8, 0x58 / 0x5c 2, DPI 6). Sliders (FUN_004398e0) run
  1..steps: main speed / brightness 10, logo brightness 10 and speed 5, DPI brightness 10 and
  speed 5; no value tables, the step is the field. Visibility: main LedOpt defaults Steady
  brightness + colour, Respiration all, Streaming speed + brightness; logo Steady brightness +
  colour, Respiration speed + colour, Neon none; DPI (FUN_00405540) Steady brightness,
  Respiration speed. Same addresses, lengths and tables in all seven Lowerdev builds (28bab71d
  passes the length on the stack). Integrated: compx.rs OLD_MAIN / OLD_LOGO / OLD_DPI,
  `old_lights_from_profile` (write-only, as the driver). The M801P-RGB (main + logo, no DPI
  effect) gets its logo in the second light's place (Profile.dpi_light, colour kept in DpiLight).
- DEV_n builds' lighting (43d56b1f, bede2dce, 6124669c: same tables, addresses and lengths, EDX
  = length): main 0xa0 7 bytes with seven effects (list at 0x4187cd: values 1..6, OFF 0, names
  tc_led_mode1..7 = Steady, Breathing, Streaming, Neon, Single color flow, Colorful breathing,
  OFF; [DEV_n] LedMask bit i hides item i) = hw 2 1 0 3 5 7, OFF = hw 4 over the 7 bytes read
  back; speed / brightness DAT_005dd59b / DAT_005dd5a7 (2d 32 4b 64 7d 96 af c8 e1 ff), Streaming
  DAT_005dd58f (0a..01) / DAT_005dd583 (48 5c .. fc). Logo 0x54 one 10-byte write (speed at
  0x5c in it), off 0x58 `00 55`. DPI 0x4c 6 bytes, brightness DAT_005dd577 (10 1e 3c .. ff),
  speed 1..5. Sliders (FUN_00449cc0): 10 / 10 / 10 / 5, DPI 10 / 5. [DEV_n] ShowMainEffect
  (+0x61c, default 1), ShowDpiLED (+0x618, 1), ShowLogoEffect (+0x620, 0; set by none);
  DpiLEDMode / LEDParam = profile defaults only. Main shown: M693, M806, M914; DPI: those and
  M917, M994, M995. 2bb2937b (M656, FUN_00407230) writes 0x35, 7 bytes `MODE R G B SPEED
  LIGHT chk` (mode = radio 0..4: Neon, Steady, Colorful, Respiration, OFF; sliders 0..4), shown
  only with [DEV_n] ShowLED (DEV +0x600, default 0): the M656 package sets ShowLED=0, so the
  driver offers no lighting for it and neither does this app.
- DEV_n builds 43d56b1f (decompiled) bede2dce (all protocol functions match) 2bb2937b (read side
  matches): same packets (SendCommand FUN_00451420, GetData FUN_00450130 = input report 9). One
  dongle id 25a7:fa7b/fa7c serves M994/M995/M917/M693/M806: CheckPsd FUN_0044ff10 = command 1
  `01 00 00 00 08 rand4`, answer data[4..6] = CID, MID = the Cfg [DEV_n] CID/MID; Dragonize
  asks it in scan() (compx::psd) when several registry entries share the id (Model.bcd =
  CID<<8|MID). Stage writer FUN_00450de0: ex = flagX | flagY<<4; 0x3395 x>>8 in bits 2-3/6-7.
  FUN_0040c890: 0x3395 x = cpi/50-1 (< 26100), else cpi/100-1 flag; 0x3104 table (DAT_005de858),
  flag above 4000; DPISET/DPIHW of Cfg.ini override. Photo skins/<CID><MID>/mouse_nr.png.
- "CDrvBY24G" 987426b5 (M602-KS) c1111b9b (M910-KS, same code shifted): Proto::SinoBy24g in
  sino.rs. Command feature 5 (8 bytes `05 c b1 b2 b3 len 0 0`), data feature 8 (520 bytes, data
  @8), general block 0x92 with the enabled stages compacted as 16-bit DPI values (FUN_0040b700),
  matrix 0x50 + 0xa5; mode = connection (wired 0x11, dongle 0x21). DPI tables: FUN_0040c500 in
  EmuCall (EMU_DUMP=5d1928:8558) -> emu/by24g_builtin.json; Cfg DPISET overrides (gen_sino.py).
  Macros (2026-12-12): as CDev8948's. FillMatrix FUN_0040b560 gives each macro a buffer id from 1
  over the keys of both connections, the key `70 ID MODE LOOPS` (FUN_0040a9c0: type 0 / 1 / 2 ->
  1 / 2 / 4, loops = the count's low byte, 0 -> 1); the record (vtable slot 3, FUN_0040afc0) is
  `sino::macro_record` for keys, modifiers and buttons (its movement actions f5..fa take other
  kinds); SetMacro FUN_0040a710 sends `30 02 00 00 00 00 00 ID` + record as data report 8 (520).
  Its table lacks usages 58, 64, 85, 87, 89. Emulated on the four builds (987426b5, c1111b9b,
  030c3779, ff62fb10: tools/re/emu/by24g_macro_fixture.py, 300 macros -> src/by24g_driver_macros.in).
- ac3d8a3f (M712, hMatrix/hGeneral/hNotify/hMode): CDrv8832, section below. 030c3779 / ff62fb10
  (M811-RGB-PRO, M690-PRO) are CDrvBY24G (Apply_24G FUN_0040bcb0 = 987426b5's FUN_0040bd20; GetSensor
  FUN_0040e810 adds 0x17 = 3395): in gen_sino.py BY24G. Kind 2 K lines (keys) = FUN_004140d0:
  `0x21, mods, usage(VK), usage2`.
- duilib family (20 mice, Sonix-style "DefaultData" JSON, exe decompiled duilib-m916plus.c):
  64-byte output report `04 sumLo sumHi CMD LEN OFFlo OFFhi 0 DATA` (sum of bytes 3..63), answer
  echoes CMD at [3], status [7] (0xff/0xfe = error); FUN_00483d20 = transfer. Chunked commands:
  5 read / 6 write (profile data, e.g. 0x2d bytes at profile*0x19), 7/0x1b/10 read, 9/0x15/0x17/
  0xb/0x12 write, 1/2/0x1c/4/0x1a control. Decoded: section "duilib mice and keyboards" below.
- Mouse block layout and button codes: see src/sino.rs header. Lighting: see "Sinowealth mouse
  lighting" below (gen_sino_lights.py -> src/sino_lights.in).

## CompX (families mdb + hidusb; 3554:xxxx, wired + dongle)
- "Mouse Drive Beta.exe" is .NET: `ilspycmd -p` (podman mcr.microsoft.com/dotnet/sdk:8.0,
  `DOTNET_ROLL_FORWARD=Major`, ilspycmd 8.2.0.7535) -> `~/.cache/redragon-all/ilspy/mdb-m916/`.
  It embeds HIDUsb.dll with Costura (`costura32.hidusb32.dll`); the Qt packages ship it in
  Sys32/Sys64. Both decompiled (ghidra/out/hidusb-mdb.c, hidusb-m933.c): mouse paths identical
  (the 0x80 length flag is keyboard only, UsbServer_KeyboardStart).
- Transport, flash map, checksums: src/compx.rs header. ReadAllFlashData = flash 0..0xc0.
- DPI: mdb DPIControl.ValueToDPI/UpdateValue (x = cpi/(50*mul)-1, DPIex flags 0x11/0x22/0x33
  per DPIRange segment, sensors 3395/3950 put x>>8 in DPIex bits 2-3 and 6-7; "discrete"
  sensors use the SENSOR_<s>_DPI_<cpi> table of driver_sensor.h). Qt drivers (hidusb):
  Buttoninterface::HexToDpi (from the shipped .obj with symbols, M923-WL) = same table/formula.
  Writing (checked 2026-12-15, sensor.obj Sensor::WriteDPI): flags 0x33 take the highest
  StepMin segment the DPI reaches, 3 -> 0x33 x4, 2 -> 0x11 x2, 1 -> 0x22 x2; 0x11 / 0x22 apply
  above StepMax[0] with x2; then SENSOR_<s>_DPI_<dpi / mul> from driver_sensor.h (the table
  is that header's #define lines), else dpi / (50 * mul) - 1 with the 3395 / 3950 high bits =
  the mdb rules. FunctionSet::SetDPI keeps the low byte of x: where x > 0xff (OM76 above 12800
  per segment, 8980) the driver sends it truncated, and Dragonize leaves those steps out instead.
  Which of the two the firmware wants needs the mouse.
- Buttons: KeyFunMap [type, p1, p2] at 0x60+4k; shortcut keys at 0x100+0x20k (ShortcutKeyToBuffer).
- Config.ini (base64 "Redragon"+text): gen_compx.py. Many products share 3554:f55e/f5d5 (24
  entries on f55e); the firmware tells them apart by CID/MID, the reply to command 1 at bytes
  10-12 = CID, MID, DeviceType (ilspy: `DataParser.GetDeviceInfo(command.receivedData)` under
  `UsbCommandID.EncryptionData` = 1; compx.rs `psd_via` over output report 8). The driver matches
  them against its own package (`FormHomePage::GetDeviceInfo`: `deviceInfo.CID == driveParam.CID
  && deviceInfo.MID == driveParam.DeviceParams[j].MID`), where Config.ini `CID` is base64 of
  "<DriveName><digits>" and the digits are **decimal** (`DriveConfig.cs` `int.Parse`) and MID is
  `[Device<n>] MID`. `gen_compx_ids.py` -> `src/models_cid.rs` has it for 37 of the 39 entries
  (CID is 0x17 throughout, MID is the product; M917-PRO and M997-PR0-1K are off the download
  index). scan() asks the mouse and keeps the entries carrying the answer; 5 M933 shells share
  MID 0x2f, M913-WL / M913W-WL 0x33 and 3 M919 shells 0x34, so those narrow to themselves. With
  no answer and no entry the whole id goes to the selection dialog (issue #1: 1.0.2 showed
  M916AK-PRO, which is CID 0x17 MID 0x05, as M814W-WL, the first entry of f55e).

## Sinowealth keyboards (KeyboardDrv.exe + keyboard builds of OemDrv.exe; 258a:0049 / 010c / 019d)
- Protocol from the decompiles (KeyboardDrv 801262a0 FUN_004110e0 ApplySetting, OemDrv 4f3eab8b
  FUN_0048a6d0 CDev916KB::ApplySetting): `app/src/kbd.rs` header has the full map. Command = feature
  report 5 `05 CMD ADDR ..` (size from the report descriptor), data = feature report 6 (1032 bytes,
  data at byte 8). 83/03 ProAddr general block (0x88 KeyboardDrv, 0xfe OemDrv), 84/04 KeyAddr key matrix
  (256 LE u32), 08 RgbTabAddr colour table (write-only: OemDrv's reader has no callers), 05 81 password.
- Cfg [OPT] ProAddr/KeyAddr/RgbTabAddr override the build defaults (b6/d4/b8 or c6/d8/c8).
- Key codes (keyinfo_to_hardware_code FUN_00489960): type 0 key (b2 modifier mask, b3 usage), 6 modifier,
  7 mouse f0-f4, 4 consumer usage, 0x20 Fn, 0x10 macro, 0 disabled.
- One id = dozens of keyboards: scan() asks the password (6 bytes) and matches Cfg PSD. The
  password is parsed as **hex** (`wcstoul` base 0x10, `lea ebx,[eax+0x10]` before the parser at
  0x410713 of the K686AK-RGB-PRO build de7646c7) - gen_kbd.py's `int(x, 16)` is right. It is not
  unique either: K686-RGB-PRO and K688-RGB-PRO both answer 03 00 00 00 01 20 on 258a:010c, so
  scan() lists every candidate of the id unless exactly one entry carries the answer (issue #2:
  K686AK-RGB-PRO came up as K757-WL-JP, the first entry of the id; its KB.ini layout is
  byte-for-byte the 99 keys of the k686-rgb-pro entry, so that entry is the right one for it).
- Which interface (CDev916KB::FindHIDDevice FUN_00486600, K686AK build de7646c7): of the HID devices
  of the id it keeps the three whose top-level collection is **usage page 0xff00 usage 1**, told apart
  by their `HIDP_CAPS.FeatureReportByteLength` (the table at DAT_00648b8c is filled by FUN_00415b90):
  0x408 = hDev (field +0x268, the data report 6), **6 = hCmd** (+0x26c, the command report 5 and the
  password), 0x17e = hMusic (+0x270). Usage page 0xc usage 1 only sets bMedia. On Linux those are
  collections of one usb interface, so one hidraw node carries both reports; `hid.rs` parses the
  descriptor for real instead of looking for the byte pair `85 05`, which also occurs in the data of
  other items and let a plain keyboard interface pass for the command one (issue #2: the keyboard
  answered no password at all).
- GetPassword (FUN_00486a90): SET feature 5 of **nine** bytes `05 81` + 7 zeros, Sleep(this+0x278) =
  0x19 ms from the constructor at 0x48652f, then GET feature 5 of **eight**; byte 1 = 1 means bytes
  2..7 are the password. ApplySetting sends the same report 5 seven bytes long, so the firmware takes
  either length. SendCommand FUN_00486970 = HidD_SetFeature(h, buf, size + 1), GetCommand FUN_00486a00
  = HidD_GetFeature(h, buf, size + 1) then memcpy from buf + 1.

### CDevG5KB: the other wired protocol (`src/g5.rs`)

Not every keyboard of these ids is a CDev916KB. `KB.ini [OPT] Fw` picks the class, and **Fw=24**
(the K686AK-RGB-PRO among them) is `CDevG5KB`, whose `FindHIDDevice` (FUN_0048a1d0) keeps the
interface with usage page 0xff00 usage 1 and a **0x208-byte** feature report (Fw=26 is the
0x8805 dongle, usage page 0xff02 usage 2, same 0x208). The report id is the one the driver
computes as `((Fw != 0x18) - 1 & 0xfd) + 9`, so **6** on the Fw=24 builds and 9 on the others.
That is why issue #2's keyboard answered no password on the cable: the command report 5 is
there and answers nothing, and the data report 6 is 0x208 bytes, not 0x408.

`AccessData` (FUN_0048a580, `AccessData(buf@ecx, self, hDev, dir, cmd, arg, len, delay)`) is the
whole transport, one 0x208-byte feature report per 512 bytes:

```
  0      report id (6 or 9)
  1      command, a read being the write plus 0x80
  2      argument (the layer, the game index)
  3      0
  4      number of packets = ceil(len / 512)
  5      index of this packet
  6..8   payload bytes of this packet, little endian
  8..520 payload
```

dir 1 writes (SetFeature per packet), dir 2 reads (SetFeature then GetFeature of the same
report, payload again at byte 8); the delay the callers pass is 20 ms. Commands, from the
vtable at 0x60eb7c: 3 Matrix (arg = layer, GetMatrix 0x83), 4 Led (0x84), 5 Macro (0x85),
6 Game (arg = index, 0x86), 0x0a LedRgbTab (0x8a), 0x0b ScreenParam. **0x82 with argument 1 is
GetPassword** (FUN_0048b5a0), the same six bytes the wired CDev916KB and the dongle answer, so
the same registry entry names the product.

`CDevG5KB::AccessData` (FUN_0048a580) is the whole of the wire. Its last argument is a wait in
milliseconds, and it spends it twice: once before `HidD_SetFeature` and once more before
`HidD_GetFeature`. Every block this app touches is asked for with **20** (commands 8 and 0x0e
take 7). A failed SetFeature is retried three times 70 ms apart; the GetFeature is not retried
at all and nothing checks that the answer echoes the request.

```c
FUN_00405100(param_8);                      // before sending
iVar4 = 3;
do { if (HidD_SetFeature(h, p, 0x208)) break; FUN_00405100(0x46); } while (0 < --iVar4);
if (param_4 == 2) {                          // a read
  FUN_00405100(param_8);                     // again, before reading
  HidD_GetFeature(h, p, 0x208);
}
```

The wait before sending is the one that is easy to miss: a request that lands while the
keyboard is still finishing the exchange before it is ignored, and the answer then read belongs
to the one before. That is what the `(stale)` answers in issue #2 were.

`CDevG5KB::ApplySetting` (vtable slot 13, FUN_0048cb20) serialises the app's own model, not the
ProAddr / KeyAddr window of CDev916KB. What it does with the 0x80-byte Led block is read it,
change it and write it back, with no commit after:

```c
(**(code **)(*this + 100))(&cfg, 0x80);    // vtable 0x64: read,  logged "Cfg(Load): "
FUN_0048c760(this, model);                 // overwrite the fields the app owns
(**(code **)(*this + 0x60))(&cfg, 0x80);   // vtable 0x60: write, logged "Cfg(Save): "
```

FUN_0048c760 fills it (the block is in EBX, hence `unaff_EBX` in the decompile):

- byte 10, the lighting mode, from a per-mode record of stride 0x28
- bytes 56 and 57 set to `ff ff`, which is the off mode having no settings
- from byte 58, two bytes per mode of the product's own list, in that list's order:
  `[brightness, speed << 4 | colour]`. Indexed by place in the list and not by mode number, so
  a list running 1 to 18 and then 21 puts 21 at byte 94
- the colour nibble is the registry's own colour index, `Kbd::random` (7 here) being the
  random one

Confirmed against a K686-PRO-SE in issue #2: its reporter stepped the brightness and the speed
one press at a time and dumped after each, and named six effects whose numbers were the ones
the registry already held. `dragonize --kbd-dump` decodes this. The macro and matrix blocks are
still printed as they are. The dongle of the same firmware carries the same blocks over the
packets of `dg.rs`, so decoding them once answers both.

### The 2.4 GHz dongle (CDev3632 / CDevCombo, `src/dg.rs`)

2.4 GHz and Bluetooth are **another protocol**, not another id of the wired one. `KB.ini [OPT]`
VID_Wireless / PID_Wireless names the second id (K686AK-RGB-PRO: 258a:010c wired, 3554:fa09 on the
dongle); `fleet/gen_wl_ids.py` reads it out of every keyboard package into `src/models_wl.rs`.

- Which interface (FUN_0040c140, over the HIDP_CAPS table FUN_00415b90 fills): **usage page 0xff02**,
  input and output reports of **0x14 bytes**, and the report id names the dongle: **0x13** = the
  single-device dongle (tag 0x3632, CDev3632), **0x15** = the combo dongle carrying a keyboard and a
  mouse (tag 0x5588, CDevCombo). Usage 2 with a 0x208-byte feature report is the third kind (0x8805),
  another protocol again. `CDev3632::FindHIDDevice` (FUN_004853e0) opens nothing: the handle of that
  interface is the whole device.
- Packet, both ways, 20 bytes: `ID CMD PACKETS INDEX ARG<<4|LEN DATA[0..0xe] CHK`. CHK = the low byte
  of the sum of the other nineteen (FUN_00485d10, inlined again in AccessData). Bit 7 of PACKETS means
  the device refused ours (FUN_00488c50); SendCMD_3632 looks at bit 7 of CMD for the same thing.
- Read = SendCMD (FUN_004856e0): one packet, no payload, then the answers until INDEX + 1 = PACKETS.
  Write = AccessData (FUN_00485440): the payload 14 bytes a packet, each answered by the device
  echoing CMD, except the commands with bit 7 set (0x88 SetRealData, 0x8e), which are live effects and
  are not answered. 10 to 15 ms between packets, 500 ms a read, 2 to 5 retries.
- Commands, read = write + 0x40: 1 / 0x41 Matrix (ARG = layer), 2 / 0x42 Game, 3 / 0x43 Macro,
  4 / 0x44 Cfg (0x80 bytes, what CDevG5KB calls Cfg), 9 / 0x49 LedRgbTab (3 bytes an entry),
  0x0a / 0x4a OnBoard (1 byte). The combo dongle answers its own on report 0x15: 5 and 0x15 are the
  password of its keyboard and of its mouse (the six bytes `kbd::psd` reads on the cable, so the same
  registry entry names the product), 7 is `bOnline[2]`, which of the two is there (FUN_0040c1f0).
- The dongle serialises the settings the way `CDevG5KB::ApplySetting` (FUN_0048cb20) does, filling
  the 0x80-byte Cfg block in FUN_0048c760 from the app's own model, which is not the ProAddr /
  KeyAddr layout of the cable. Since it is the same function and the same block, the lighting
  decoded for the cable reads a dongle's Cfg block unchanged: byte 10 the mode, and from byte 58
  two bytes a mode of the product's list. `dragonize --dongle-dump` decodes it and prints every
  block as it comes. Nothing is written over a dongle. Not confirmed on hardware: nobody in the
  issues has one, so this follows from the driver and from the cable it was checked against.
- Generator: `fleet/gen_kbd.py OUT.json` (Cfg.ini [KEY] K lines or Dev/kb/KB.ini, keyimg.png, protocol
  constants found in the exe by byte patterns) -> `gen_models.py --kbd` (photos scaled to 650x300,
  256 colours, assets/vendor/kbd). 97 keyboards (3 entries without PSD skipped).
- "BYK901" OemDrv builds 045be641 6fccdd79 c755de9a 288e15ea (Cfg.ini LedOpt = mode,speed,light;
  decompiled ghidra/out/kb-c755de9a.c, kb-6fccdd79.c + its Lowerdev.dll): ApplySetting FUN_00403210.
  Key matrix = feature report 9 (0x7e LE u32, GET when SyncKB, SET whole); codes FUN_00402b30
  (kbd.rs `byk_code`); VK->usage table FUN_0042e3a0 (pairs from `29 1b 3a 70`). LED = report 10
  (0x29 bytes: [0] LedOpt mode, [1] ColorGroupHw[colour] (firmware colour groups 1..15), [2] speed
  via FUN_004031d0 (1->5 .. 5->1), [3] unclear), report 11 = per-key colour group (0x7e), report 12 =
  macro buffer (0x780). No password: 258a:013b / 002a shared by 4 / 3 keyboards, the first entry is
  picked. The key matrix and macros are supported (Kbd.byk). +7 keyboards.
- BYK901 lighting (2026-12-12, kbd.rs `byk_config`, `byk_light`): ApplySetting (flag 2) GETs
  feature report 10 (0x29 bytes), sets [0] = the mode's LedOpt number (DAT_005b9c74), [1] =
  ColorGroupHw[nCurGameGroup] (+0x145c, the game-mode key group; kept as read), [2] = FUN_004031d0
  of the speed slider (1..5 -> 5..1), [3] = the brightness slider (LightVal 0..5, shown as
  LightPercentage 0/20/40/60/80/100), and SETs it back. LedOpt<n> = `number, has speed, has
  brightness` (FUN_00409f20 shows the sliders by fields 2 and 3), names tc_led_mode<n>. No colour
  choice. Game mode (2026-12-15, 6fccdd79 decompiled; the other builds checked in the
  disassembly): the LedOpt at Cfg GaoshouIndex (default 1) shows one of 15 key groups,
  nCurGameGroup (+0x145c); report 10 [1] = ColorGroupHw[group] (Cfg, 1..15 by default, no package
  sets it; 6fccdd79 writes group + 1 outright). In that mode, on a custom group (GameCustomMask
  bit, or with no mask group >= ColorCustomIndex, default 8), ApplySetting (flag 4) sends report
  11 after report 10: [0] = ColorGroupHw[group], [1 + m] = 7 when matrix index m is lit in the
  group, else 0, m < 0x7d. Defaults (FUN_004295xx): group g lights GaoshouKey<g+1> in clrGaoshou
  (white when absent). Never read back. Ported: kbd.rs byk_game, Kbd.paint_groups; the window
  picks the group (Keys > Colour) and paints only the custom ones.
- BYK901 macros (2026-12-12, kbd.rs `byk_record`, `byk_macros`): ApplySetting walks the 0x7e keys;
  each macro gets the next buffer id from 1 (FUN_0042a600, up to Cfg [OPT] MacroBufferNum: 10 when
  absent, 4 on the 258a:013b keyboards) and its record (FUN_00402e90) at the next MacroBufferSize
  (0xc0 when absent) bytes; report 12 (0x780 + id) is sent before report 9, only when a key plays a
  macro. Key: FUN_00402b30 gives `02 00 MODE 00` (macro type 0 / 1 / 2 -> 1 / 2 / 4), ApplySetting
  puts id - 1 in byte 1 and, for type 0, the play count's low byte in byte 3. Record, no header,
  3 bytes an event: `0x80 released | d/10 & 0x7f, d/10 >> 7 & 0xf | 0xf0 modifier, usage or the
  modifier's bit` (VK 10/a0 Shift 2, 11/a2 Ctrl 1, 12/a4 Alt 4, 5b 8, a3 10, a1 20, a5 40, 5c 80;
  f0..f2 buttons); an unknown key is skipped with its 0x80 left behind; it stops before the last
  3 bytes. Emulated on the four builds (tools/re/emu/byk_macro_fixture.py, 300 macros ->
  src/byk_driver_macros.in): identical, but 6fccdd79 (K718, K636GLR-R) lacks F13-F24 in its table,
  so the app refuses those keys on all of them.
- Custom mode flag (2026-12-15, KeyboardDrv 152fb763 FUN_00410f70): [o] = 1 when the LedOpt's
  0-based place equals Cfg [OPT] GaoshouIndex (default 13, read at 0x43f7ed into 0x5d60ac), [o+1]
  = the LedOpt's first field, [o+2] = the custom group + StartGp. GaoshouIndex is 20 (LedOpt21,
  Self-define) in 49 of the 50 KeyboardDrv packages (two of them UTF-16 Cfg.ini) and 18 in
  693-_K568RGB-2 (LedOpt19, hw 19), now Kbd.gaoshou. RGBOFFIndex (default 21) is the off mode.
- Gaoshou per-key colours (ported: kbd.rs kd_led_matrix, Kbd.gaoshou_keys / gaoshou_colour from
  gen_kbd.py, 49 keyboards): GaoshouGroupNum groups (default 5, at most 10), each
  three planes of 0x7e bytes in RGBIndex order (group g component k at (rgbi[k] + 3g) * 0x7e +
  matrix index), from per-key u32 colours (COLORREF, byte 0 red), sent as two 0x400 halves `06 09
  bc 00 40 ..` and `06 09 c0 ..` 50 ms apart (FUN_004110e0 / FUN_004458d0). Never read back; the
  driver's defaults light the keys of GaoshouKey<g> (FUN_004429xx) and black the rest.
  [o+2] = nCurGameGroup (from Cfg DefGameGpIndex, 0 everywhere; at most 9) + StartGp
  (GetPrivateProfileIntW default 0x20, no package sets it). FUN_00410f70 also writes 0xff at
  block bytes 0x14 and 0x15 (kept as read by the app).
  OemDrv's 0x88 builds carry the same matrix (same Cfg keys and defaults, GaoshouGroupNum 5,
  StartGp 0x20, GaoshouIndex 13): e4a9ef3d (K530RGB Pro) and 6993c8ef (K618-RGB) place the
  components by RGBIndex, de31fe08 (K607P-KBS, decompiled FUN_004110xx) and 1c1026da (K598P, not
  registered: no PSD) put COLORREF byte 2 / 1 / 0 in planes 0 / 1 / 2. All but 6993c8ef send it
  only when `flags & 0xc` and the current LedOpt is GaoshouIndex (Kbd.gaoshou_planes,
  gaoshou_custom_only). The 0xfe OemDrv class (CDev916KB) does not use it.
- Mode names: Text/en/text.xml tc_led_mode<n> (KeyboardDrv) or tc_kb_led<n> (OemDrv), n = LedOpt number.
  21 builds have no Text/ (names drawn in skins): name voted from the hardware code, which maps to the
  same name in 78 of 79 named builds (hw 0 OFF, 1 Fixed on, 2 Respire, ... 21 Self-define).
- App: Keys tab (photo, click a key: default / key / combo / mouse button / media / disabled; changed keys
  red), Lighting tab (modes, 7-colour palette per mode + colourful, brightness, speed), Info. Profile in
  models/<key>/Keyboard.ini (blocks + palettes). Apply merges only the edited fields into what the
  keyboard holds, writes matrix / colour table / general block, reads back and compares. Not written:
  per-key LED matrix (09) until 2026-12-15 (see Gaoshou above). Unverified on hardware.
- Macros (2026-12-12, K652RGB-PRO KeyboardDrv build, kbd.rs `kd_record`, `kd_macros`): Apply
  (FUN_0040d3b0) -> FillMatrix (FUN_0040ce80) walks the keys in layout order; each macro a key
  plays gets the next buffer id from 1 (FUN_00442620, up to Cfg [OPT] MacroBufferNum: 32 when
  absent, 12 in 16 models) and its record, StMacro_To_HdMacro (FUN_0040c9d0), at 0x80 * (id-1).
  The key holds `10 00 MODE ID-1` (FUN_0040c2a0: macro type 0 / 1 / 2 -> MODE 1 N times, 2 while
  held, 4 until another key: the UI's three radio buttons in text.xml order, and the G5 modes). SetMacroData (FUN_00445bd0) sends the records eight to a 0x400 block,
  `06 05 ADDR 00 40 00 00 00` + data, ADDR dc / e0 / e4 / e8, 50 ms apart, before the key matrix.
  Ids restart at every Apply, so they follow the key order (`order_macros`). Record: play count
  u16 BE (0 sent as 00 01), then per event (u16 vk, u16 state, u32 delay ms; state 0 = released =
  0x80) `flag | max(delay, 3), usage` under 0x80 ms, else `flag | max(delay % 100, 3), usage,
  00 03, delay / 100 BE`; stops before an event that would reach the last 2 (6 for a long one)
  bytes; a vk not in its table (DAT_005ace08: usages 04..31, 33..65, 85, 87, 89; modifiers
  e0..e7; f0..f2 for the mouse buttons) is skipped, its flag byte left behind. Emulated
  (tools/re/emu/kd_macro_fixture.py, 300 random macros -> src/kd_driver_macros.in) and the same
  run on all 39 distinct builds of the 0x88 block in the cache: 38 give the same bytes, K598P's
  OemDrv (1c1026da, not in the registry) records right-hand modifiers as left (`Kbd::mbuf_left`).
  The CDev916KB OemDrv class (0xfe block, K686AK build 90bd18e7) never calls its serializer
  (FUN_004878b0) from FillMatrix: no buffer, no record, so those keep `mbuf` 0 and refuse macros.
  The driver never reads the records back. Unverified on hardware.

## xyui family (DeviceDriver.exe + XYUI.dll; 5 mice, ~31 keyboards, many combos)
- config.xml: product list (name, layout_file, type 601.. wired / 701.. 2.4G, vid 1A2C, pid);
  layouts/<layout>.xml: keys (key_value, func_type/func_value), light modes, dpi groups.
- Decompile of the M821-AIR build: ghidra/out/xyui-m821.c. Output report 5, 64 bytes (FUN_00440b30;
  FUN_0044e630 = 65-byte write, FUN_0044e710 read answer). Commands are immediate settings, no
  memory map: wired types (601-700) `05 08 f7 VAL ..` / `05 08 f6 KEY FUNC`, 2.4G (>700) prefix
  `05 bb aa 99 88 09 f7 ..` / `.. 09 f6 ..`, block transfers `.. 09 f0 ..` (FUN_00426cb0).
  Correction: FUN_0044d380 writes 65 bytes with byte 0 = 0 (no report id), so wired packets are
  `00 08 CMD ..`, 2.4G `00 bb aa 99 88 09 CMD ..`. Write-only (no settings read-back found):
  f9 DPI `group, colour, cpi/100-1` (table DAT_005671c0 = 100..12800 step 100, FUN_004251a0),
  f8 report rate = radio 0..3 (FUN_0042f9e0; radios 0x20d..0x210, see below), f7 profile
  (FUN_0042f910), f6 key `profile, key_value (0xd0 left..0xd6 DPI-), func_value` (FUN_00426fa0),
  fd sleep time, fc/fb lighting, f0 macro/keyboard blocks. All 5 mice use layout MOUSE_DM204
  (func_type 1: 1 left, 2 middle, 3 right, 5 forward, 6 back per the layout defaults).
  * Integrated (xy.rs, Proto::Xyui, gen_xyui_mice.py; 14 packages -> 5 entries). Interface usage
    page 0xff00 usage 1 (FUN_00440e20). f8 radios 0x20d..0x210 = 125 / 250 / 500 / 1000 Hz -> 0..3.
    f9 = `index, dpi_color<i>_value, table index`, one group per packet (sent for all 5, current last).
    dpi_color<i>_value = the place of the button picked in MousePaletteDlg (FUN_004243f0), whose
    COLORREF DAT_005671a4[place] goes to dpi_group<i>_rgb: red green blue yellow magenta cyan white.
    A new database (0x402c7f..) has 0 2 1 5 4 (red blue green cyan magenta) at 400 800 1600 2400
    3200; Dragonize has no DPI colour control, so it sends those. f6 profile = the driver's DB row id (1 for its first profile,
    assumed). Function values (FUN_00426730): d0 left d1 right d2 middle d3 forward d4 back d5 DPI+
    d6 DPI- d8 DPI cycle, e8..f9 media (kbd.rs XY_MEDIA), else HID usage; the layouts' defaults are
    type 1: 1 left 2 middle 3 right 5 forward 6 back (DPI keys carry 5: default taken from the label).
    Only keys that differ from the layout default are sent. Light fc `mode-1 bright speed colorful
    direction R G B` (t_light_data fields; layout <light> info mode/attribute) and fb = reset: not used.
    Photo marks: rect "x1#x2#y" (mouse end x2 for direction 0, x1 for 1) - (65, 5), fitted by eye.
- xyui keyboards (S155 build, ghidra/out/xyui-s155.c; XYUI.dll -> xyui-s155-ui.c): wired = feature
  report 7, 8 bytes, via HidD_SetFeature (DAT_0057bfe4); GET feature 7 (FUN_0043fed0, IOCTL 0xb0192).
  2.4G = 65-byte output report `00 bb aa 99 88 ..` (FUN_0043e830). Settings live in a local SQLite DB
  (t_light_data, t_key_macro_data, ... schemas in the exe strings).
  * Light FUN_0040ecc0: `07 f7 MODE-1 colorindex direction speed-1 bright-1 combo` (bright/speed
    stored 1-based, 0 kept 0); mode 4: color_value bytes 0,1,2 into [4],[5],[7] (bright kept); mode 9:
    [5] = speed unchanged; mode 8 first sends `07 f7 00`. Layout <light><info name=lan-id mode
    attribute=bitmask>; names in language/*.lan (UTF-16, ids 501..521, 100..104 music).
  * Keys: slots. `07 fb 01` + 4 GET feature 7 = 28 bytes: [1..12] key codes in the 12 macro
    slots (types 3 macro / 7 = f1 blocks, FUN_0040e580: 28 x `07 f1 ..6 bytes`), [14..23] key
    codes in the 10 simple slots (types 1, 2, 12): FUN_0040e470 `07 fa 01 SLOT KEY 01 VALUE 01`.
    "Disable key" = type 1 value 1 (DAT_0055e8e0). key = layout key `code` (HID usage).
    Function lists (type, value) per menu item: XYUI.dll KeyFuncControl::InitItemInfo.
  * Integrated (kbd.rs `xy_packets`, gen_xyui.py): matrix indexed by HID usage, value = usage,
    1 = disabled, e8-f9 = consumer functions (XY_MEDIA); speed/brightness hw = level index (0-based
    on the wire). Combo byte (attr 0x100) sent 0, direction 0. 2.4G ids not registered (wired pid
    only).
  * Light page (2026-12-15, S155 build FUN_0041d920, all 33 keyboard builds checked; kbd.rs
    `XyLight`, gen_xyui.py ROWS). Attribute bits: 1 brightness slider, 2 speed slider, 4 / 8 a pair
    of direction radios each (direction 1 / else, 2 / else), 0x10 the RGB sliders (color_value),
    0x20 one colour button + colourful box, 0x40 / 0x80 / 0x1000 a row of 8 CColorButton controls
    (ids 0x54.., 0x5d.., 0x66..; the dispatch at 0x424bd0 tests `lea eax,[edx-FIRST]; cmp eax,7`),
    0x100 the combo. A row click (FUN_0041efa0 / f110 / f280) stores colorindex = id - FIRST and
    nothing else. Rows (made at 0x429d00..): colourful image, R G B Y M C W / black, R G B Y M C W /
    colourful, R G B Y M C W. Others: K526-WL's second row and K517-RGB's third swap Y and M;
    K521-RGB / S107-2 (ffc95f89): btn_colorful, 1, 2, B Y M C W / R Y B C G M W R / colourful, Y B
    C G M W R. Builds without the 0x66 dispatch have no third row and no 0x1000 branch. The
    K521-PRO / K527-PRO / K525RGB-MAX family (FUN_0041ff00, FUN_0040f4f0): rows at 0x59 (R G B Y M
    C W colourful) and 0x62 (btn_colorful1..8), no `07 f7 00` before mode 8 and mode 9's speed sent
    - 1 like the others. New record (FUN_0041d6f0): direction 0, colourful 1, colorindex 0,
    color_value 0xff (red), brightness / speed the layout defaults. FUN_0040ecc0 puts color_value in
    [4] [5] [7] for every mode 4, whatever its attribute. The S156-PRO, S174WBB-WL, K528WCO-WL and
    S101M-KS -DE installers are Inno 6.4.3 (innoextract reads to 6.4.0): their one LZMA1 chunk
    after `zlb\x1a` decompresses as it is, DeviceDriver.exe first. K525-RGB (1a2c:474d): no package
    left to read, sent as before (buttons in XY_PALETTE order, colourful 7).
  * Macros (2026-12-12, kbd.rs `xy_macro_block`, `xy_macros`): FUN_0040dfb0 (Apply) reads the
    slots (`07 fb 01`, 4 x GET feature 7, bytes 1..7 of each = 28 bytes; [1..=12] the key in each
    of the 12 macro slots), empties every slot in use, then gives each key bound to a macro
    (t_key_macro_data macro_type 3) a slot numbered from 1. FUN_0040e580: block of 28 x 6 bytes,
    `01 SLOT KEY play_times` (t_macro_data column 1) then from byte 4 two bytes an event
    (FUN_0040e7c0 over t_macrorecord ordered by record_index: type 2 down / 3 up, others
    skipped; FUN_004402b0(vk) usage, FUN_00422000(up, delay_time)), sent as `07 f1 b0..b5` and
    27 x `07 00 ..` (16 ms apart). An emptied slot carries only `01 SLOT`. Events past byte 168
    are not sent: 82 at most. Type 7 = the driver's built-in presets (FUN_0040e950), not used.
    FUN_00422000 emulated = the mouse FUN_00421200 to the byte (`xy_macro_fixture.py ...
    422000 4402b0`); its key table adds media vk a6..b7 -> e8..f9. The preset constant
    0x81e08104 and t_macrorecord are in all 27 keyboard builds in the cache (none of the mouse
    ones); the S155 build is the one decompiled. Shinetek (SOUI) builds not covered.

- **The entry numbers are not the device's** (dragonize `kbd::hs_slot`). The default table in a
  package is in columns of **eight**, the last two of which are all but empty, and gen_hidserv
  numbers the keys by their place in it eight entries in (Esc 8, F1 16). The keyboard answers
  the same table in columns of **six**, the empty rows dropped (Esc 0, F1 6):

      slot = (matrix - 8) / 8 * 6 + (matrix - 8) % 8,  for (matrix - 8) % 8 < 6

  Read off the K552RGB-1 package against a real K552 (0c45:5004 rev 0108, 2026-12-03): 36 of
  the 42 entries the package fills agree, and the 6 that do not are the row an ISO keyboard
  shifts by its extra 0x64. The mapping is injective into 0..125 for all 29 generated layouts.
  Rows 6 and 7 have no place in the packed table; the keyboard answers those keys from slots
  the packing leaves free, in no order derived yet (on the K569 layout: registry columns 3, 7,
  10 land on device column 14, columns 4, 8, 11 on 15, columns 6, 9, 12 on 16, but column 5
  lands on 12 and column 13 on 20). Those keys are left exactly as the keyboard holds them.
- **A package may keep only part of its table.** The K552RGB-1 exe fills 52 of 0x7e entries;
  gen_hidserv fills the gaps from the fullest table in the cache, which needs the rest of the
  fleet unpacked. `gen_hidserv_live.py` builds that one model's entry from Main.ini and the
  keyboard's own table instead (`--device-dump`), which is also how its 1,1,1,1 placeholder
  keys (the firmware matrix has a numpad, the K552 Kumara is a TKL) get dropped.
- **InstallShield packages** (`Redragon <model>.exe`) are not Inno, 7z or NSIS: the overlay
  after the last PE section is a list of `name\0 path\0 version\0 size\0` + raw file, holding
  data1.hdr / data1.cab / data2.cab. Carve those three by that header and `unshield x data1.cab`
  unpacks the payload (`tools/re/fleet/isx.py` style; innoextract, 7z and unar all refuse it).
- **The lighting address space** (cmd 05 read / 06 write) holds, on a K552: the three profiles'
  mode blocks at 0, 0x2a, 0x54 (`HS_LIGHT`), the key table from 0x80, and the **per-key colours**
  of mode 20 ("Coastal", which gen_hidserv skips) at **0x580 + profile * 0x200**, 0x7e entries
  of 3 bytes RGB.
- **The colour table runs across the matrix the key table runs down** (dragonize
  `kbd::hs_colour`): `colour = slot % 6 * 21 + slot / 6`. Read off a real K552 on 2026-12-03 by
  writing single entries with the keyboard in mode 20 and being told which key lit: entries 21
  to 27 are the "'", 1, 2, 3, 4, 5, 6 of one row, whose key table slots are 1, 7, 13, 19, 25,
  31, 37. Checked the other way with Esc, Q, Space, Enter, F10, left arrow and right Ctrl, 7 of
  7, and then end to end through dragonize, which reads back every colour the keyboard was left
  holding and writes new ones without disturbing them.

## Shinetek (SOUI) keyboards K513 / K512 / K515 (advinst.x/cab, `gen_shinetek.py`, Kbd.st)
- K513RGB.exe decompiled (ghidra/out/shinetek-k513.c, objdump in the scratchpad for the asm).
  HidD_SetFeature report 7, 8 bytes = the xyui keyboards' commands: f7 light (FUN_00420520),
  fa key slot `07 fa PROFILE+1 SLOT+1 KEY 01 VALUE 01`, f1 macro blocks, fb slot read-back (2 GETs),
  fc profile (FUN_0041cfb0), f0 aa factory reset. Output report 5 (FUN_0041b790) goes to the
  vhidflt virtual device (VHidev), not the keyboard; IOCTL 0x22a000 = the filter's key table.
- Light struct per mode at +0x47c + 5 * mode (FUN_0041fcc0): [0] colour radio 1-7 (mode 8 custom:
  RGB nibbles), [1] direction 1/2, [2] speed 0-3, [3] brightness 0-3. Sent as `07 f7 MODE [0..4]`,
  [0] remapped in mode 0 (1->7, 3->4) and mode 4 (1->7 2->4 3->2 4->1 6->3 7->6). Mode = combo
  index (dlg_main.xml cmb_led_mode data - 1). Colour radio (checked 2026-12-15): FUN_0041fcc0
  stores 1 + the place of the checked control in the vector at +0x52c (+0x53c in mode 3), which
  FUN_0041d250 fills with ids 0x1003d..0x10043 (+0x53c: 0x10046..0x1004c; both calls pass 8 but
  push 7 ids, the 8th read is the parent pointer, not found, skipped). The R.id table (names
  0x707660 after `_name_start`, values 0x69b55c) gives bar_color1..7 / bar_color11..77, which
  ledmode.xml paints red green blue yellow magenta cyan white = XY_PALETTE. bar_color0 (auto)
  and the hidden black bar_color00 are not in the vectors. Direction: radio_direction_left
  0x10039 = 1, right 0x1003a = 2 (`(place == 1) + 1`).
- Media keys: the driver's funkey codes are consumer usages (config.xml 0c00xx). There is no slot
  value to trace: the driver never sends a key's function to the keyboard (below, the filter
  does the remapping), so Dragonize does not offer them on these keyboards.
- Macros (checked 2026-12-15, K513RGB.exe of 524-_K513-RGB): the only code sending `07 fa` (key
  slot) and `07 f1` (macro block: 0xa8 bytes `PROFILE+1 SLOT KEY COUNT ..`, 28 reports, 8 ms apart,
  slots at +0x430 / +0x43c of the device object) is FUN_0041f770, and nothing reaches it: no call or
  jmp in the disassembly, its address nowhere in the file. The driver remaps keys and plays macros
  through the vhidflt filter instead, so it never writes a macro to the keyboard and Dragonize
  offers none (Kbd.st). The `fa` slot writes Dragonize does send come from that same unreached
  function: only the keyboard itself can confirm them.

## QMK/VIA keyboards (K717-PRO, K715-PRO, K742, K754, K751)
- Only the VIA definition .json ships. `fleet/gen_via.py` -> emu/via_kbd.json (+ drawn photo):
  KLE layout (layout option choice 0), matrix row*cols+col, lighting menu ids (or VIA's built-in
  qmk_rgb_matrix list). Kbd.via; protocol in kbd.rs header (raw HID 0xff60, 04/05 keycodes,
  07/08/09 lighting). Keymap entries not shown in the layout are kept (u32::MAX).

- Macros (2026-12-12): QMK dynamic keymap macros, as the VIA app writes them: 0c count, 0d buffer
  size, 0e / 0f read / write 28 bytes at an offset; macros 0-terminated in send_string form (01 02 kc
  down, 01 03 kc up, 01 04 "ms|" delay; basic keycodes, mouse buttons 0xd1.. from protocol 12,
  0xf4.. before). A key plays macro n with 0x7700 + n (protocol >= 12) or 0x5f12 + n. Play N times is
  written N times over; other modes are refused. kbd.rs `via_macro`, `via_macro_packets`.
## HidServ keyboards (InstallShield "<model>.exe" + HidServ.dll; 37 packages -> 29 entries)
- Decompile: ghidra/out/hidserv-k580.c (Redragon K580RGB.exe). Device: Sonix 0c45:5004 (also
  0c45:5204 K550, 0c45:5304 K551-N, 04b4:5004 K567), interface usage page 0xff1c usage 0x92,
  64-byte output report `04 sum_lo sum_hi CMD LEN OFF_lo OFF_hi 00 data[56]`, sum = bytes 3..63
  (FUN_00441d10 etc.), answer read back (FUN_00440b60, 4 tries), byte 7 ff/fe = refused, data at 8.
  320f:5000 (Evision) is also accepted by most builds with a 0x80-entry table of unclear layout:
  not registered.
- Commands: 01 begin / 02 end around every write; 03 config 0x2c bytes (+0x0a active profile 0-2,
  +0x0c.. 32 mode codes the firmware offers = the mode combo, FUN_00425e30); 05 / 06 lighting block,
  0x2a bytes per profile: +0 mode, +1 brightness 0-5 (slider pos), +2 speed = 5 - slider pos,
  +3 direction ff/00, +4 1 = colourful, +5..7 R G B (COLORREF order), +0xf / +0x11 mode specific;
  07 / 08 key table, 0x7e entries x 3 bytes at profile*stride + i, 0x38 per packet (stride 0x17a,
  K550 0x200 per its static header); 09/0a/0f/11 macros / per-key colours (not used).
- Macros (2026-12-12, K552RGB-1 build, kbd.rs `hs_area`, `hs_library`, `hs_macros`): 09 / 0a read /
  write the macro area from offset 0, one library for the 3 profiles. Apply (FUN_004376f0): 01,
  0a area, 08 key tables, 02. Area (FUN_004398b0): u16 0x55aa, size, count, names flag, 8 bytes
  left unwritten (malloc), u16 offset per macro; a macro = u16 event count, u8 cycles (record
  +500, "Cycles"), u8 name length in UTF-16 units (0 without names), 4 bytes an event, the name.
  Event: u16 (delay/10 & 0xfff) | kind<<12 | 0x8000 when pressed, then the data: kind 2 (page 7)
  [01 mask] for the 8 modifier codes 1d 2a 38 15b 11d 36 138 15c, else [02 usage]; kind 1 (page 2)
  f1 [01 01] f2 [01 02] f3 [01 04] f4 [05 01] f5 [05 ff]; kind 4 (page 1) [usage 00]; kind 3 (page
  0xc) [usage lo hi] (not given by this build's FUN_00402450). The delay is the gap before the
  event (recorder FUN_00430d60: GetTickCount - last). Names kept when the area with them fits
  config byte 3 * 128 (cmd 03), dropped when only the area without them does, refused else
  ("EXTRA_MACRO_TOO_LONG"). Key entry [05 01 n], n = place in the library (FUN_00439470). The
  "Play macro once / repeat / until key down again" combo (record +0x1f8) is not in the area: the
  hardware has cycles only. Emulated: `emu/hs_macro_fixture.py` (FUN_004398b0 + FUN_00439c50 on
  150 random libraries -> src/hs_driver_macros.in). All 32 HidServ UI builds in the cache carry
  the same serializer constants (0x55aa, 0x7f00, 0xfe0, 0xfff, 0x2000).
- Key entry (FUN_004378a0): [02 02 usage] key, [02 01 mask] modifier, [01 01 1/2/4] mouse L/R/M,
  [01 05 01/ff] wheel, [03 lo hi] consumer, [05 01 n] macro, [05 02 00] / [05 05 n] functions,
  [05 00 00] Fn entries, 0 = disabled. Table index = column*8 + row of the K580 table; most builds
  ship only its first 52 entries (the rest is read from the keyboard, FUN_0043fb10), every complete
  table equals K580's, so gen_hidserv.py fills the gaps from it. Keys placed by matching Main.ini
  KEY_<set-1 scan code, 0x80 = E0> to the scan code of the entry (FUN_00443400). Right numpad
  column (9 6 3 * + Enter) is outside the 0x7e entries: not remappable (driver neither).
- Per-mode controls (K580 FUN_0041e010): speed 1-5, 7-15; colour 1-3, 5-10, 13-16; colourful
  1-3, 5, 7-9, 13-15 (the modes that write +4); direction 1-3, 12, 18; mode 20 (per-key colours)
  skipped. Checked 2026-12-15 in all 44 UI builds (the function found by its push of
  L"CONTROL_BLFXStatic3", 27 variants decompiled, case -> flag -> ShowWindow sets compared):
  speed, colourful and direction the same everywhere; the colour buttons skip mode 10 in the
  K550 / K551 / K551-N / K556-RGB TKL / K556-RK / K570 / K571 builds and add 11 and 12 in K567's
  (gen_hidserv.py BUILD_COLOUR). The K585 and K630 builds have a mode 21 with brightness only. Mode names: Lang0409.ini
  [MODE] or (newer "Mechanical Gaming Keyboard.exe" builds) Main.ini [Mode].
- No model id on the wire: one USB device is listed once per candidate HidServ model of its id,
  the device selection dialog picks it (device.rs scan, ui.rs prefers the current model).
- Integrated: kbd.rs `hs_*`, Kbd.hs, gen_hidserv.py -> emu/hs_kbd.json. Apply = read config,
  lighting block, key table of the active profile; write changed table chunks + mode / brightness /
  speed (+ colour flag / RGB); read back. 311 models, 35 tests, M801 identical. Not on hardware.

## Jieli / Witmod keyboards (Qt app + witmodSdk.dll; 23 packages -> 17 entries)
- Decompiles: ghidra/out/jieli-k617.c (Redragon K617RGB-MP.exe, lossy: loop bodies dropped, use
  objdump on ghidra/bin/jieli-k617.exe, .text delta 0x400c00), ghidra/out/witmod-k617.c (SDK).
- Ids (SDK "supportHidList"): 4a4c:e987 JL Keyboard, e988 JL Dongle, e989 JL USB Keyboard (+ other
  vendors' boards). Interface = USB interface 2 ("mi_02"), 64-byte output reports, id 1 (6 on
  "col06" paths). The SDK rewrites byte 1 on every write (CWitmodHid_HidWriteBuff, `kbd::jl_wire`):
  app command n -> n + 1 for 0..0x1b, 0x1c-0x25 -> 0x40-0x49 (not n + 1), 0x26-0x2c -> 0x1e-0x24,
  0x90-0x95 -> 0x24-0x29, 0x64-0x8f alias 0..0x2b; anything else is not sent. Length byte 5 must be
  < 0x3b unless the command is 0x28 (wire 0x20).
- Identification: `01 0d 00..` (written directly), answer byte 1 = 0d, text from byte 6, first
  comma-separated token = firmware name (CWitmodHid_GetHidAndFirmwareInfoStu). Each package ships
  app/images/hidImages/Keyboard_<name>.png for the keyboards it serves (photo); the qrc holds the
  generic Witmod catalogue (~250 KeyInfo_<name>.config layouts, PosX/PosY/Width/Height/Dec = HID
  usage). qrc extraction: fleet/qrcnames.py + qrctree.py (rcc v1, tree located through a
  KeyInfo_ name).
- Where the keys sit on the photo: hidDeviceJoinFrame (FUN_00571340) stretches the photo over a
  frame (border-image) of SizeWidth x SizeHeight of the firmware's entry in witmodSdk.dll's
  hidInfoList (a JSON string in the DLL, per package: 728x250 for the K617RGB-MP, 618x260 for the
  K714/K721), or, when that is 0 x 0, of the size FUN_005732d0 gives by firmware name (7153_AUS*
  697x250, 7186_AUS / 7186_BUSXYXN 708x240); the keys go at PosX/PosY of the frame (both 10 px in
  from the widget, FUN_00579f90). Checked by overlay on all 17 photos. Row00 of some layouts is
  the side lights (no Dec); Row07 the ISO / JIS extras, not in the key table.
- Key table (FUN_004a0120, the Apply): 6 rows x 22 (EveryKeyInfo_Row01..06, position = row * 22
  + column), 4 bytes an entry, app command 0x17 (wire 0x18) `01 18 LAYER 00 N LEN` + 14 entries a
  packet (LEN 0x38, last 0x18), no answer waited for. Sent twice: LAYER 0 from the profile, 2 from
  the Fn profile (each key its own Dec when nothing is bound there). Entry with nothing bound, from
  the key's Dec (over 0xfe sent as 0xff): `00 Dec`, but 0x80 / 0x81 / 0x7f / 0xd7 -> `07 10` /
  `07 11` / `07 12` / `07 32`, Fn (Dec -10) `01`; Dec 0 positions zeros, except on 7272USXYXNCY /
  7272USXYXNHJ / 7272USZAXNHJ / 7502USHEXYXREHJ, whose 0x10-0x15 hold the knob: `07 12`, `07 11`,
  `07 10`, `02 02`, `03 01`, `03 00`. Bindings (XML operateType): 0 key `00 value` (value -10 =
  Fn `01`, -20 = `14`), 1 macro `10 Dec slot` (slot counted from 0 across both layers, its macro
  written right then), 2 combination `13 mod1 key 00` / `13 mod1 mod2 key` (FUN_004b1580: the
  first two bits of the mask as e0+bit, lowest first), 3 multimedia `07 n` (FUN_004b1390, by the
  list's index: Vol+ 0x10, Vol- 0x11, Mute 0x12, Play 0x13, Next 0x14, Prev 0x15, Stop 0x16,
  Player 0x17, Calculator 0x30, Computer 0x32, Email 0x34, Browser 0x23, Search 0x20, Brightness+
  0x38, Brightness- 0x39, then 0x21), 4 mouse `12 kind value` (FUN_004b14a0 / 14e0: buttons
  `12 00 mask`, left 1 right 2 middle 4 back 8 forward 0x10; wheel `12 01 01/ff`), 5 disable
  zeros, 6-8 `16 00 00 x`, 9 shortcut `13 mod key` (FUN_004b17d0: Ctrl+C, Win+D and the like),
  0x13-0x32 lighting and system functions (`02`..`0d`, `11`, `17`, `18`, `19`, `1a`).
- Macros (FUN_004b19d0, app command 0x18, wire 0x19): `01 19 SLOT 00 N LEN`, N 0-4, LEN 0x3a x4
  then 0x18, over a 0x100 block: header `00 mode-1 00 events*4 00 repeat 00 00` (mode 1 once, 2
  repeat times, 3 until pressed again, 4 while held), 62 events of `code type wait_hi wait_lo`:
  code = HID usage (the recorder maps VK -> Dec through AllKeysInfo.config qtDec) or mouse 1 L 2 R
  4 M (WM_ 513/516/519), type = down << 4 | mouse; the wait is the one stored on the next event
  (the time after this one, the last 0); under 0x100 as is, otherwise the decimal digits read as
  hex (300 -> 03 00, 1234 -> 12 34). Every macro packet waits for the answer (FUN_004b26f0: 100 ms,
  up to four sends). After both layers: Sleep(400), slots used..9 emptied (same five packets,
  zeros). Then, on magnetic boards, the advanced keys (app 0x2a, wire 0x22) emptied up to 0x28
  and SnapTap (app 0x90, wire 0x24, 0x28 bytes, enabled by a status byte the keyboard reports):
  both sent by this app since 1.1.45 (see the magnetic section below).
- Lighting (FUN_004e3af0, app command 6 = wire 7): `01 07 00 00 00 0e TYPE BRIGHT-1 SPEED-1 R G B
  DIR MODETYPE ON UPDATE COLOURFUL X ..`, bytes 62-63 = msecs & 0xffff (big endian as stored).
  Struct (XML ledKeyboardOrSide, ledType, ledBrightness, ledSpeed, ledModeR/G/B, ledDirection,
  ledModeType, ledOpenOrClose, ledUpdate, then two more ints); default item FUN_00498a80: Wave,
  3, 3, ff 00 00, 0 .., [11] = 1 (sent as COLOURFUL; Static forces it 0). Types (UI order):
  Static 0, Neon 3, Breath 1, Wave 2, Twinkle 9, Snake 5, Radar 4, Auto Ripple 0xe, Striation 0xf,
  Aurora 7, Ripple 8, Reactive 6, Cross 0xb, Fireworks 0x10, Speed Respond 0xc. ON sent 1,
  UPDATE 0 (meaning not found).
- Brightness / speed steps (kbd.rs `JlZone`, `Kbd::steps`): reported by the keyboard. FUN_00485bb0
  sends `01 0a 00..` (app command 9), and on its answer FUN_00485cc0 `01 02 00..` (app command 1);
  FUN_00487cc0 reads either answer from byte 6: ledTypes up to a5 or 5a, then two bytes, the speed
  count and the brightness count (keys: device +0x4a4 list, +0x4a8, +0x4ac; side: +0x4b4..).
  FUN_004dbf10 copies both to the lighting page (+0x68 / +0x74), and showing the keys or the side
  (FUN_004db900, FUN_004e71b0) sets the two sliders' interval counts from them (FUN_006238a0, 0 =
  unchanged; built with 5, FUN_004d65a0). Slider "Brightness" (+0x60) and "Speed" (+0x64) emit
  the position 0..count (onBackCurrentPositionNum_Brightness / _Speed, FUN_004e4390 / 43c0 store
  position + 1), and the packet carries the value - 1: the position. An empty side list hides the
  side ("The device has no atmosphere lamp"); the keys' list is stored and not read.
- Per-key colours (FUN_004e1cd0 -> FUN_004e2380, app command 8 = wire 9): the custom scheme's
  colours by key table position (row * 22 + col, the same positions as the key table), R G B
  each, 18 positions a packet `01 09 SLOT 00 N LEN RGB..` (N 0..7, LEN 0x36, the eighth 0x12 with
  the last 6), no answer waited for; then Sleep(5) and the lighting packet above built from the
  stored item, with no time in bytes 62-63. SLOT = the XML customLed index (5 schemes a profile:
  0 "Alphabets", 1 "WASD+Arrows", 2-4 "Custom n"). The custom mode is ledType 10 (FUN_004e5db0's
  keyboard list: ... Speed Respond 0xc, Musical Rhythm 100 (the PC's audio, streamed), Custom 10).
- Side LEDs (FUN_004e3e50, app command 7 = wire 8): the lighting packet with LEN 0x0d,
  `01 08 00 00 00 0d TYPE BRIGHT-1 SPEED-1 R G B DIR MODETYPE ON UPDATE COLOURFUL X`, COLOURFUL
  forced 0 for type 0, bytes 62-63 = msecs. Side types: Static 0, Neon 4, Breath 1, Wave 2,
  Collision 3, Close 5. Only the layouts with an EveryKeyInfo_Row00 (the side strip, 45 entries)
  have them: 7259DUSXYXRECPHERGB and 7554KUSHEXYXHJARGB.
  Dragonize keeps the side settings in 4 bytes past the light pairs (glen + 4: mode + 1, colour,
  brightness, speed; `jl_side_light`), sent after the keyboard's lighting once set.
- Magnetic switches (K617RGB-MP.exe). A firmware is magnetic when its name is in FUN_004898a0's
  list or has "HE" (all of ours): the app then asks 0x29 SUB 4, 9, 10 (`01 29 00 00 00 18 SUB`,
  wire 0x21). Answer SUB 4 (FUN_00487cc0): [7]/[10] travel in steps (low/high), [8] step in
  0.01 mm (0 = 10), [11] least trigger; SUB 9 [7] report rate, SUB 10 [7] debounce. DDevicePage
  metacall FUN_00624b20 names the writers: onMagnetsKeysApplyConfig(selMode, travel, travel, rt
  press, rt release) FUN_0049b3c0 = SUB selMode, 22 mask bytes from [7] (byte = column, bit =
  row of the 6 x 22 table), low bytes [29..33], high [33..37]; selMode from FUN_00515d30 =
  0 / 1 (Secondary sensitivity) / 0x0c (Quick trigger) / 0x0d (both); sliders (FUN_00512260):
  trigger from [11] (or 1) to the steps, rapid trigger 1 to steps / 2, mm = value * unit / 100.
  SUB 6 = reset sensitivity (FUN_0049bc30), SUB 5 [row col] = ask a key's live values,
  SUB 10 [1 n] debounce (onKeyAntiShakeCurrentNum), SUB 9 [1 n] report rate 1/2/4/8 kHz (the
  board restarts), SUB 7 [row col] calibrate a key, SUB 2 mask / SUB 3 = live travel display
  on / off (and calibration mode), SUB 8 / 0xf / 0x10 calibration (FUN_0049d160): all keys
  SUB 8 [7] 0 start, 1 stop; the keys pressed meanwhile ("Keys calibration") SUB 0xf start,
  0x10 stop, no mask (`jl_calibrate`, both offered with no key picked).
  0x92 dead zones: 5 packets `01 92 01 00 n len` (4 x 0x3a + 0x20 bytes, top/bottom per key in
  the order of the app's key map, FUN_0049e780); 0x91 axial type: 3 packets (0x3a, 0x3a, 0x10,
  FUN_0049e190); 0x90 SnapTap, 0x2a DKS (FUN_004b2880). Dragonize sends the trigger page's
  packet for each set of keys sharing settings (`jl_perf_packets`, travel asked with SUB 4 in
  `jl_identify`), and the debounce then the report rate once chosen (`jl_kbd_packets`; the
  driver's controls: debounce 8 positions sending the position, FUN_006238a0(7) /
  FUN_00514a50; rate 4 positions -> 1 2 4 8, FUN_00514ae0), and the dead-zone table once one
  is set (`jl_dz_packets`): read first (`01 26 00 00 00 01`, five answers [4] = 0..4 from [6];
  FUN_004ab0a0 lays them over the keys row by row, 22 a row), the keys set here laid over,
  sliders 0-10, 0 without an answer (FUN_004421b0's start). The switch (axial) types the same
  way (`jl_axial_packets`): `01 25 00 00 00 01` answers the types the board takes ([7] count,
  ids from [8]), then the app asks `01 25 02 00 00 01`, three packets 0x3a 0x3a 0x10, one id a
  place; written `01 25 01 00 n len` (FUN_0049e190). The 17 types (id, travel 0.1 mm, colour,
  name) are built in, FUN_0040daf0: 1 HM1 .. 17 CS1, 3.4 mm but FZ1 / GW1 3.9 and JY1 3.6. A
  new type wants a key calibration (the app says so). SnapTap (`jl_snap_packets`): 20 pairs of
  [1 mode Dec Dec], mode 0-3 (DSnapTapEventListItem's "Model" list), written whole on every
  Apply as `01 24 00 00 n 28`, two packets of ten (FUN_004a0120, the entry bytes read from the
  XML node at +0x88 mode, +0x8c and +0xd0 the keys' Dec); on / off `01 24 03 00 00 01 v`
  (FUN_0049e070), its state asked `01 24 02 00 00 01` (FUN_0049df60, answered as status and
  two key codes). Advanced keys ("senior keys", `JlAdv`): a key given one is [17 SLOT 00 00] in
  the base layer and its slot goes out as it is met, `01 22 SLOT 00 00 32` (app 0x2a) + [type ..]
  (FUN_004b2880, slots from 0, the counter at +0x7c4 starts at -1); the slots left up to 40 are
  emptied after the macros. Type 1 DKS: [7..10] the four travel points in 0.1 mm (the stroke
  slider 1-30, FUN_00604fb0 / 10; start 15 30 30 15, FUN_005ec140), then for each of four
  actions its key (a table entry) and four stage bytes (0 nothing, 1 tap, 2 / 3 held to the next
  point, DDksShowWidget). Type 2 MT: hold key, tap key, time / 10 (start 150 ms). Type 3 TGL:
  the key.
- Integrated: kbd.rs `jl_name`, `jl_light`, `jl_custom`, `jl_side_light`, `jl_code` / `jl_func`, `jl_tables` (key table and
  macros, both layers, slot clearing), Kbd.jl (firmware names), gen_jieli.py -> emu/jl_kbd.json
  (LedOpt.hw = ledType + 1; keys placed through the frame above, `Key::matrix` = position, default
  = the entry with nothing bound). Write-only like xyui: every Apply sends lighting, the table and
  the macros. Scan asks the name and lists the models that serve it (all Jieli models when it does
  not answer). Not on hardware.

## duilib mice and keyboards (DuiLib drivers, Evision firmware 320f:xxxx; 22 + 17 packages -> 15 + 8 entries)
- Decompile ghidra/out/duilib-m916plus.c (Redragon M916-PLUS.exe; Format() args are lost, use
  objdump on ghidra/bin/duilib-m916plus.exe). Classes by RTTI (vtable slot 166 = the light writer):
  CEevisionMouseDevice, CEevisionKeyboardDevice, CEevisionMousePadDevice, CEevisionHS6533Device.
- Device table FUN_00402810: rows of 11 words (vid, pid, ?, ?, class, .., usage page, usage, ..);
  class 2 = wired mouse, 6 / 0xa = 2.4 GHz, 1 = wired keyboard, 9 / 0xa = keyboard dongle, 3 = pad,
  0c76:1630 headset. Generators parse it from objdump (`mov reg, imm; mov WORD PTR ds:a, reg`).
  The ids are shared widely (22a4/226f: six mice; 5000, 511b/511c: several keyboards): scan lists
  every candidate, the selection dialog names the device. Mouse.json VID/PID (0c45:1007) is a stub.
- Transport = HidServ packets (kbd.rs `hs_packet`) on usage page 0xff1c / usage 0x92, chunks of
  0x38. 01 / 02 bracket every write; 0xaa = dongle linked ([8] = 0xff, only off the wired id).
- Info (cmd 3, 0x22 bytes): [0] 55aa, [5] keys, [7] the build's "initialised" flag (0 + 55aa =
  fresh: the driver writes the flag back with cmd 4), [9] sensor, [0xb] step, [0xc] max,
  [0xe] min. **The flag is per build**: 0x16 in the M916-PLUS one (FUN_004af040), 0x01 in the
  M916-LIT one (`cmp byte [ecx+0x153b],1` at 0x4ab794 / `mov byte [ecx+0x153b],1` at 0x4ab7cb,
  Redragon M916-LIT-1K.exe sha256 b9ef889b, download /fs/show/1767085636435331.zip; issue #3 -
  1.0.2 refused the mouse with "reports no configuration"). du.rs `init_flag` keeps the per-model
  value and `info` accepts any non-zero flag; a new duilib package has to be checked for its own
  value (the generator does not read it yet). DPI display FUN_004b8470
  (raw -> CPI): 3395 50r+50 (0..519), 8925 50r+50 / (r-50)*100+100 (0..149, one byte written to
  both stage bytes), 0x70 r+10 (0..45000), 3104 table-ish (0..max-10), 3325 / other r*step+min.
- Mouse settings (cmd 5/6): [0] active profile; profile block 0x57 at p*0x80 (FUN_004b2830 write,
  FUN_004af610 read): 01 mode 02 bright 03 4-speed 04 dir 05 colourful 06 R 07 G 08 B (the
  reader swaps G/B, the writer and the keyboard / pad code do not) 0b rate (0..3 = 125..1000 Hz)
  0c stage, 0e+9i seven stages [on, ?, dpi lo, dpi hi, ?, ?, R, G, B], 4d-50 sleep timers,
  51 debounce, 52 LOD, 53 linear, 54 ripple, 56 mode. Key table cmd 7 read / 9 write, 3 bytes per
  key, index = the skin's key_<n> = Mouse.json KeyList n (skin tooltips swap left/right).
- Key codes (FUN_00410db0 + tables 6d5d78 / 6d5d60 / 6d5cf0 / 6d5cd8 / 6d5938): 10 mask mouse
  (01 L 02 R 04 M 08 back 10 fwd), 13 1/2/3 DPI + / - / cycle, 20 mask usage key (Ctrl+O = 20 10
  12 in the office table), 30 lo hi consumer, 40 1/2/4 power/sleep/wake, 14 interval count fire,
  11 / 12 swing / wheel, 70 / 71 macro, keyboards: a0 01 Fn, d0 a2 n macro keys M1-M5.
- Keyboard light block (CEevisionKeyboardDevice FUN_0049cb30 / FUN_0049e770): 0x2d bytes at
  p*0x19, same field order as the mouse; modes = default_light.json group 0 "value" (group 1 =
  mouse). Key table as the mouse (126 entries).
- Integrated: du.rs (mice: DPI, stages, rate, buttons; sensor table from the mouse's own info at
  runtime, models.rs `table`), kbd.rs `du_*` (keys + lighting), gen_duilib.py -> emu/du_mice.json
  (--compx), gen_duilib_kb.py -> emu/du_kbd.json (--kbd).
- Mouse lighting (2026-12-12, M916-LIT build = ghidra/bin/duilib-m916lit.exe): the reader
  FUN_004aba70 copies the block and turns byte 01 into the index of the first
  default_light.json group 1 entry whose "value" it is; the sliders (FUN_00470010 brightness,
  FUN_00470100 speed, both 0..4 in LightControl.xml) store raw, the writer puts 4 - speed in 03.
  What the page shows per mode (FUN_00415eb0 / FUN_004164f0 / FUN_004169b0 / FUN_00416e70, one
  per device kind, switch on the combo index) goes by the mode's name: static colour +
  brightness, mix_color / mix_color_breathe / 4color_* brightness + speed, off nothing, the rest
  all three. gen_du_lights.py -> src/du_lights.in (16 mice); du.rs lights_to_profile /
  lights_from_profile; 04 direction and 05 colourful (deng_7color_check) stay as read. 350 models,
  39 tests, M801 identical. Not on hardware.

## BYDUI mice (DeviceDriver.exe + BYDUI.dll + DeviceDriver.pdb; M998-ULT 372e:1060 USB / 105f 2.4 GHz)
Decompile with symbols: ghidra/out/m998ult.c (DeviceMainDlg::Set* / Get*, DriverComm, ProtocolData).
Interface usage page 0xff00 usage 1 (0xff06 = the TFT screen). Feature report 3, 64 bytes:
`03 CHK 50 LEN TAG CMD AT DATA..`, CHK = sum of bytes 2..63; the driver then GETs report 3 until byte 2
(status 0 ok / 1 fail / 2 busy) is 0 and byte 4 echoes TAG (any value; the driver uses fixed ones).
- read `4f`: AT = page; keys 0..3 (TAG 5+n), configuration 0x40+n (TAG 10+n); 10 bytes from answer[6].
- keys: `31` AT 0 / 10 (10 bytes), `32` AT 20 (4 bytes); single key `30` AT 4*k (SetMouseSideKeyData, byte0 | 0x80).
- configuration: `35` single field (rate AT 1, sensor AT 3 len 3, sleep AT 8), block `36` AT 0/10/20/30
  (TAG 0x90+n) then `37` AT 50 len 1 (SetMouseProfile; bytes 40..49 are not sent), `3a` current DPI.
- config bytes: 0 ic_type (2 = 30000 max, raw cpi above 30000), 1 rate wired | 2.4G << 4 (0..6 =
  125..8000 Hz), 2 (stage+1) << 4 | count, 3 lift-off, 4 debounce, 5 sensor flag & 0x3f | e-sports << 6,
  8 sleep, 11+2i stage i LE16 cpi*2/100-1 (8 stages), 27+3i colour.
- key bytes (GetMouseData): 01 b n 00 mouse (1 L, 2 R, 3 M, 4 fwd, 5 back, 6/7 wheel; n=2 double click),
  05 v DPI (1 +, 2 -, 4 cycle), 00 mods k2 k1 keyboard (HID usages; modifiers as mask), 02 00 hi lo
  consumer, 03 01 01 n macro, 00 00 00 00 off. Default table: L, R, M, back(slot 3), fwd(slot 4), DPI cycle.
App: src/bd.rs reads both areas, writes only changed blocks in the driver's order, reads back.
Macros: see "BYDUI mice: written" below. Screen: see "BYDUI mice: the screen" below. Not done: lighting (menu light=0).

## MosArt mice (C++Builder + JVCL TJvHidDevice; M690 "2645", M688 "2613", M691; 062a:415e)
Decompiles ghidra/out/mosart-m690.c / -m688.c / -m691.c (same send code, tables per exe; Ghidra loses
the Borland register arguments: read call sites with gs/Disasm.java / Callers.java). Output report 5,
`05 CMD P1..P5` rest 0, then wait for an input report (FUN_004080b0). Write-only.
- `b2 i R G B L` stage i (6), colour 0..9, L = level code (table 05 04 00 01 02 03 -> M690/M691 800 1200
  1600 2400 3200 4800, M688 500 1000 2000 3000 4000 7200). `31 RATE LIGHT SPEED 0 0` rate 1/2/4/8 =
  125/250/500/1000. `53 k ff a5 C 0` key k = function code C (after table T: L b5 R b6 M b7 back b8 fwd b9,
  media 9e..a5), `53 k 0 0 0 0` key's own function, `51 off d0..d3` + `52 80` = a key record (Disable).
- Apply: 6x b2, 31, keys, b2 of the current stage. Keys: M690/M691 13 records (UI shows 8 / 9), M688 10.
  Native functions kept as [0, n]: 2 DPI+, 3 DPI-, 4 fire, 5 ALT, 6 CTRL, 7 SHIFT, 8 HOME. Keyboard keys,
  combos and macros go as key records, decoded below.
- Lighting (FUN_00408358, from Apply 0x4087d4): `31 RATE LIGHT SPEED`, LIGHT = DAT_0062b61e[level]
  (00 01 02 04) | 8 when "Motion Wakeup" (radio 0x62b5bc, profile +0x8b6; not lighting), SPEED =
  DAT_0062b622[speed] (00 10 20 40). Radios Standard Mode / Breath Mode (+0x8b8), sliders Light
  (+0x8ba) / Breath Speed (+0x8b9), both 0..3 (0x40b22d / 0x40b32c). Breath Mode with speed > 0
  sends level 3 + its speed, else the level + speed 0. Same tables in the M688 exe; the M691's
  skin has no Light / Breath controls.
- Key records (FUN_00408398, decompile redone 2026-12-15 from 288-MIRAGE_M690): each key's 0x58-byte
  entry (0x654cbc + key * 0x58 + profile * 0x8ec) holds at +0x25 a 0x33-byte record `CAT MENU CODE k N
  N^5a M0..M4 E0..E39`; CODE != 0 sends `53 k ff a5 T[CODE]`, N = 0 `53 k 0 0 0 0`, else `51` from
  byte 3 (k N N^5a M0..M4 then the events through T = table 0x62ab09: IBM key numbers, b5..b9 mouse
  buttons, 9e..a7 media) and `52 80`. Bit i of M = event i presses. The combo / fire / macro
  manager / select macro dialogs (FUN_00408860 -> FUN_00416ee0, copy at 0x659870) append events
  with FUN_00414880 (key, press), up to 0x28: no delays reach the mouse. Menu templates
  0x62a18c (47 x 0x33): e.g. Copy = `05 24 00 00 04 5e 03 .. 7f 03 03 7f` (LCtrl, C, C, LCtrl),
  double click = `00 10 .. 04 5e 05 .. 87 87 87 87`, Disable = `08 38 00 00 01 5b` + one 0.
  Integrated: mo.rs keys / combos `[3, usage, mods]`, macros `[5, n]` + events in blocks.

## libdc mice (Qt + CEF qcef.exe, HTML UI view/, libdc.dll Delphi; M805 "FRC-ZYB", M906 "FRC-ZMA"; 04d9:b0d2)
Decompile ghidra/out/libdc.c. Exports dcWrite / dcWriteProp / dcReadProp -> FUN_00500c0c / 00500df8 /
00500ee8: header `CMD bb aa ADDR_lo ADDR_hi LEN_lo LEN_hi 0` (4 write by address, 6 write property,
7 read property), FUN_00501504 puts the report id in front (dropping the 0), FUN_00501474 picks id 2..6
for total 16/64/256/1024/2048 bytes, HidD_SetFeature (FUN_004fe74c). Reads: header in report 2, then
GetFeature of the size for LEN+8, data at 8. The UI (view/js) writes properties only: ids = driver.xml
`index` (4 mode, 40 rate 8/4/2/1, 49 DPI count, 50 current DPI, 52+i stage [en, x lo, x hi, y lo, y hi]
value ceil(cpi/50), 62+n button [4 function bytes, play type, count, delay lo, hi]); function codes =
driver.xml `code` (01 xx mouse, 02 mods usage key, 03 00 lo hi consumer, 04 macro). Values are hex
strings without 0x (getInt16). M906 DPI 250..4000, M805 100..14400 (js.js). Lighting (context.js
setLight): property 42 (pLights1, current mode) `R G B MODE 0 INTENSITY SPEED 0 0 0`, MODE 1 constant /
2 breathing / 3 colour shift / 0 off, INTENSITY 1..3, SPEED 5 / 3 / 1 = slow / medium / fast (index.html). Device check in the UI: Version prefix FRC-ZMA-V1.0.1 / FRC-ZYB-V1.7.0.00.

## CDrv8832 (OemDrv ac3d8a3f, M712 258a:1007, Cfg [OPT] MsFw=10) -> Proto::Sino8832
Decompile ghidra/out/sino-ms-ac3d8a3f.c. Apply by MsFw (FUN_0040d710): 3 FUN_0040e290, 5/7 FUN_0040ea70,
8 FUN_0040db90, 9 FUN_0040fe10, 10 FUN_0040f310 (Apply_M_CJ_8832_1). FindDev FUN_0040bc90 opens four
collections of usage page 0xff00 usage 1 told apart by feature length (LAB_0040bb40.. : matrix 0x479 /
0x429 for MsFw 2,3,8; general 0x51 / 0x3b; notify; mode). Reports (FUN_0040c380 get / FUN_0040c2b0 set,
id first): 4 general, 6 matrix, 8 mode. General (FUN_0040e980): [1] low nibble = enabled count, [2] low
nibble = X/Y, [4..] 8 DPI codes (X/Y pairs when separate) & 0x7f | 0x80 disabled, [0x14..] LED, [0x2b..]
DPI colour indexes. Mode (SetMode FUN_0040c4f0): [1] mode + 1, [2..4] rate codes (0x125/0x250/0x500/0x1000
-> 1..4), [5] current DPI + 1. Report 6 (FUN_0040c2b0 copies the data after the id): 0x400 bytes of
macro buffers, then the matrix (FUN_0040d990/FUN_0040d400): 3 modes x 10 dwords (sino codes, 0x150 =
disabled); Apply copies the matrix to 0x400 of the buffer (`rep movs` to esp+0x4c0, the buffer at
esp+0xc0) and sends 0x478 bytes (0x428, one mode, for MsFw 2 / 3 / 8). The first release put the
matrix at 0. DPI codes = 86e99000's built-in table (3325: cpi/100-1).
- Macros (2026-12-12, sino.rs `s8832_record`, `s8832_matrix`): FillMatrix walks the keys of mode 1,
  2, 3 in UI order; each macro gets the next buffer id from 1 (FUN_00460e40, up to MacroBufferNum:
  8, 0x40 with Cfg [OPT] KbFw) and its record (vtable 0x5c71d4 slot 5 = FUN_0040d090) at the next
  0x80 bytes (MacroBufferSize, fixed 0x80 here); ids are cleared after Apply. The key: the keyinfo
  code (FUN_0040caa0, macro type 0 / 1 / 2 -> 0x190 / 0x290 / 0x490) with the id in bits 12-15:
  `90 MODE|ID<<4 00 00`. The record follows Cfg [OPT] MacProtocol (2 for the M712; 1 counts tens
  of ms up to 1270): count u16 BE (0 -> 00 01), per event `0x80 released | delay (0 -> 1), usage`
  up to 0x7f ms, else `.. | delay % 100, usage, delay / 100 (one byte), 03`; stops before the
  last 3 (5) bytes, ends `00 00`. Table DAT_005c6b10 (0x6b pairs): usages 04..31, 33..65, 85, 87,
  right-hand modifiers as left, Win e3, f0..f2 mouse buttons; an unknown key is written as usage 0.
  Emulated (tools/re/emu/s8832_macro_fixture.py, 300 random macros -> src/s8832_driver_macros.in).
  The other vtable (0x5c704c) holds the KeyboardDrv-style FUN_0040a600 with the same table.
- Lighting (sino.rs `lights8832_*`): Apply always rewrites general [0x14..0x2b] from the current
  effect (index at profile +0x7614, 0x38 bytes an effect from +0x7618: speed 1..3 (slider
  5d4..5dc), brightness 05 15 .. 85 / 0x100 shown "%x %%", direction 3 up / 4 down, check box,
  7 colours, mask; FUN_0042eae0 from the window, FUN_0042e690 to it). [0x14] = (effect + 1) << 4
  | level (speed; Steady: brightness 05..75 -> 1..8, else 9), None = 0; [0x15] Breathing = colour
  count, Colorful Streaming / Streaming = 0x80 for up, Response = 0x80 with the check box else
  the count; [0x16..] enabled colours R G B packed. Shown settings: [MS] LedOpt1..12 (speed,
  brightness, direction, check box, colour count; defaults DAT_0060de90, palette DAT_0060dea4
  ff0000 0000ff 00ff00 8000ff fac603 fa036a fa00fa). Effects tc_ms_led1..12. [MS] ShowEffect
  only animates a preview ([PAD] ShowEffect is the mouse pad's). Here: one colour for Steady /
  Breathing / Response, the driver's palette for Colorful Steady (5) / Flicker (2), direction
  down, check box off.
sino.rs s8832_*: reads 4 + 8, writes 4, 8, 6. Not on hardware.

## CDrv8948 (OemDrv 66995128, S101-4-DE combo mouse "M601RGB", 258a:1007, MsFw=3) -> Proto::Sino
- FindDev FUN_00412370 (PIDs 0x1007 / 0x28, m_hCmd / m_hData / m_hNotify on usage page 0xff00 usage 1),
  Apply_M_STD_8948_1 FUN_00416130. Same wire protocol as 86e99000: SendCmd FUN_00412cb0 = feature 5
  `05 cmd 0 0 0 0`, data FUN_00412e60 / FUN_00412f20 = feature 4 of 0x208 bytes, block at byte 8;
  general 0x11/0x21/0x31 len 0x7b (FUN_00413200), matrix 0x12/0x22/0x32 len 0x50 (FUN_004132b0).
- General encoder FUN_00414c00 = 86e99000's FUN_00415260 layout ([0] 100, [2] rate 1-4 | 0x80 X/Y,
  [3] enabled | position << 4, [4] disabled mask, [5..] 8 DPI codes, [0x15..] 8 colours); lighting
  per MsFw (FUN_004158d0 for low nibble 3) kept as the mouse holds it. DPI code FUN_00466c40 = table
  filled from Cfg DPISET / DPIHW (FUN_0046a7d0: without DPIHW code = index + 1). Gun data (FUN_004133f0,
  MsFw & 0xf0) unused by this Cfg. gen_sino.py VERIFIED.
- 258a:1007 is also the CDrv8832 M712: scan() picks Sino when the interface has feature report 5.

## BY8801 (OemDrv 7a7c5b20, Lavawolf M701, Cfg appdir BY8801, no VID / PID in the Cfg) -> Proto::Sino8801
- FindDev FUN_00432a00: "VID_258A&PID_1007" hard-coded, usage page 0xff00 usage 1, m_hDevice (feature 6,
  0x480 bytes) / m_hGeneral (feature 4, 0x9a) / g_hNotify; checks the password (general [0x93..0x99] vs Cfg
  PSD, all zero here = skipped) and the sensor index (general [0x47] >> 4, FUN_0042bd50: 1 5050, 2 3050,
  3 9800, 4 3320, 5 3330, 6 3360, 7 3610, 8 3212).
- Apply FUN_00408e50: general read-modify-write (rate code at [7] >> 4, stage count [0x46] low nibble, 16
  DPI codes [0x49..] & 0x7f | 0x80 disabled, LED [0x5c..0x60], colours [0x63..]); matrix report 6 = macro
  buffers [0..0x400], current mode + 1 at [0x400], 3 x 10 dwords at [0x401] (FUN_00408a10 puts the key
  number 1-10 in the low nibble), password at [0x479]. Data offsets after the report id.
- Key codes FUN_00408430: mouse 10 f0/f1/f2/f3/f4 (left/right/middle/forward/back), 20 f0 32 02 double
  click, key 60 mods usage usage2, 20 usage .. single key (kind 8 0xa4), 40 00/20/40 DPI cycle/+/-,
  40 n|80 DPI lock, 50 01 disabled, 50 02 / 50 06 others, macros 90.
- Macros (2026-12-12, sino.rs `record80`, `macro_buffers`): as the M712's CDrv8832 (above). Apply walks
  the keys of mode 1, 2, 3; each macro gets the next buffer id from 1 (FUN_0042fb20, up to 8,
  DAT_005c3fe0) and its record (FUN_00408b40) at the next 0x80 bytes; the key's code (0x190 / 0x290 /
  0x490 for macro type 0 / 1 / 2) gets the id in bits 12-15 and keeps its key-number nibble. The
  record counts delays in steps of Cfg [OPT] MinDelay (DAT_005c3fd8, 10 when absent, as here): `0x80
  released | max(delay, step) / step, usage` up to 0x7f steps, else `.. | delay % 100, usage, delay /
  100, 03`. Table DAT_00590288 (0x68 pairs): usages 04..31, 33..57, 59..63, 65, Win e3, right-hand
  modifiers as left, f0..f2. Emulated (tools/re/emu/s8832_macro_fixture.py ... 8801, 300 random
  macros -> src/s8801_driver_macros.in).
- DPI tables FUN_0042b550 (built-in, code = index + 1): 3610 = 400 800 1000 1200 1600 2000 2400 2800 3000
  3200 4000 4800 5600 6400 (all 8 in gen_sino.py T8801). The current DPI stage is in neither block.
- Photo: skins/key_nr.png cropped (callout numbers = K line order).
- Lighting (sino.rs `lights8801_*`): Apply FUN_00408e50 puts profile +0x740..0x747 in general
  [0x5c..0x60]: `TYPE << 4 | A, B, C, D | E << 4`, filled by FUN_00404980 from the four panels
  (each radio resets its panel to the defaults): steady with brightness (2/8/D 2, E 1..10 = 5..100 %,
  default 9), breathing (2/2/D 2, E 1..5 = 4..8 s, default 1), flicker (TYPE 4, B 1..10 Hz default 1,
  C count 1..10 default 3, effect combo 0x57bc -> A / D, E speed) and a timed one (TYPE 8, B 1..10 =
  0.5..5 s default 2, effect 0x5d2c, E, C 0). Effects (tc_adv_str16..23): 1 breathing 2/2, 2 steady
  8/2, 3 neon 4/0, 4 colourful flash 2/4, 5 seven-colour steady 8/4, 6 single breathing 2/1, 7 single
  steady 8/1. Combo tables DAT_005b8484 (brightness), 8574 (breath s), 8924 (Hz), 8834 (count), 8744
  (s). Here the last two keep effect, count and E as read (driver defaults when switched to).

## K598-KNS / K599 (MosArt 062a:8566 / 8556, C++Builder + JVCL; decompile k598kns.c) -> Kbd.mk
- Protocol and fields: src/kbd.rs header (MosArt part). Output report 8 `08 CMD ADDR_lo ADDR_hi LEN DATA`,
  echo on input report 8; 1 sync, 2 begin write, 3 read, 5 write, 7 end. Area 0 (0x18, feature 0x14),
  area 1 (0x6a, feature 0x15: 8 x 13 custom-mode key flags), area 2 (4 x 0x100 key-function blocks, not
  used: the skins comment the macro buttons out). Checksum u16 = 0x8032 + sum (FUN_00437d9c).
- Generator `fleet/gen_mk.py` (18 effects of the DFM list, flags DAT_006b697c). Lighting only; G-mode bits
  ([1]) and the side light ([0x12], [0x13]) are kept as read. Not hardware-verified.

## PixArt M709-1 (Qt + PXICtrl3169.dll, 093a:2534; decompile pxi3169.c) -> Proto::Pixart, src/pxi.rs
- EEPROM 0x2000 bytes of (register, value) pairs, accessed through registers 0x33/0x36/0x37 with feature
  report 5 (pxi.rs header). Unpack FUN_1001bce0 / pack FUN_1001ae70 give the value bits: DPI levels,
  count, default, report rate, button codes (13-bit stream). Button code maps = the static std::maps
  DAT_100cc0d0..e8 (initialisers FUN_10001020..200); UI names from the exe (name -> group << 8 | field at
  0x404c7d..0x405467). The app reads 0..0x600 and rewrites only changed 8-byte rows + the XOR checksum
  row; it refuses when the register bytes are not where FUN_1001ae70 puts them.
- Generator `fleet/gen_pxi.py`. DPI LED mode: JSON BreathingMode = profile [0xab] & 7 (and [0xcb]),
  the index in the exe's QML combo (DPI Breathing+Segment Colors Cycler, Current DPI LED Breathing,
  Rainbow, DPI LED Always ON, LED OFF; setter 0x4397d0 writes the index as is; default 1). DPI
  colours (palette index per level) kept as read.
  Not hardware-verified.

## Magnetic K729RGB-M (MFC "Redragon Driver.exe" + mui.dll, 19f5:af08 / af28; decompile k729m.c) -> Kbd.mg
- Protocol: src/kbd.rs header (magnetic part). Commands seen: 1 begin, 2 end, 4 active profile, 5 / 6
  settings block (0x20 at profile << 6), 7 / 8 key map (0x200), 9, 0xa / 0xb per-key RGB (0x180 at
  profile * 0x200), 0xa0 (0x400 at profile * 0x400: switch performance table), 0xa1 / 0xa3 / 0xa5 / 0xa7,
  0xd macros, 0xdd / 0xde, 0xee. SQLite tables (t_light_data, t_key_perf_data ...) name the fields.
- Generator `fleet/gen_mg.py`: 22 effects and the per-key mode last (music left out), 87 keys of layouts/K729RGB-M.xml. Not hardware-verified.
- Keys and macros (decompile redone 2026-12-15, "Redragon Driver.exe" of 811-OTIIM_MAGNETIC_K729RGB-M),
  written by kbd.rs `mg_packets`. Not hardware-verified.
  - Layers: a key table is 0x200 (0x90 entries of 3 bytes), layer n at n << 9, read with 7 and
    written with 9, ten reports of 0x38 and the last 8. The profile (0x9b8, cmd 4 answer, 0..3) has
    its keys on layer profile * 4 (0x9b4, FUN_00435000). FUN_00435000 also gives each profile
    three Fn layer tabs, ids profile * 4 + 1..3 (an `f0 ff n` key switches to one); the selected
    tab's id is the layer read and written, over zeros for every id but 0 (ported 2026-12-15:
    kbd.rs mg_add_layer, the matrix holds the four layers one after the other).
  - Switch settings (2026-12-15, ported: kbd.rs mg_perf / mg_perf_table, Keys > Travel): a0 reads
    and a1 writes 0x400 at profile * 0x400, 0x13 transfers (0x38, the last 0x10). 8 bytes a slot,
    the key table's slot (0x80): [0] switch type & 0x1f, written | 0xa0 (0x8fc: 0 only on ids
    fe24 below firmware 0x103 and fe25 below 0x101), [1] key mode (t_key_perf_data key_mode; the
    rapid-trigger presets 0xc9..0xcc set 1), [2..4] actuation - 1 (9 bits), [4] + bit 0 of [5]
    rapid-trigger press - 1, [5] >> 1 press dead zone (5 bits, written only when its state and
    value are set; read back as set), [6] / [7] the same for release. Units 0.01 mm: the
    switches' travel (SetKeyStrokeInfo, DAT_00586e74) is 340 for types 0..4, presets 0.75 mm /
    0.10 mm with 0.05 mm rapid trigger. FUN_00430750 writes zeros with every key of the layout
    from its database (filled from the read, FUN_0042afe0) laid over.
  - Entries (FUN_0042e290): 1 disabled `10 00 00`; 2 key `10 modbits usage`, a modifier alone `10
    bit 00` (FUN_0046bb00: e0 1 .. e7 0x80); 3 macro `70 n v`; 5 mouse `20 bit 00` (UI 1 left 1, 2
    middle 4, 3 right 2, 7 forward 0x10, 8 back 8; 4 `20 01 01`, 5 / 6 wheel `21 00 01 / ff`); 6
    consumer `30 lo hi`; 0xc `f0 lo hi` (Fn: `f0 ff 01`, the layouts' 0x1ff); 0xe..0x13 `90..95`.
  - Slots: the driver has no table of them. The layouts' key_index / light_index are parsed with
    _wtoi and the result dropped (0x432a3f, 0x432a85), and they repeat (Esc, PtSc, ScLk, Pause all
    16). FUN_0042a060 reads layer 0 and files each entry under the key it stands for (map +0x9d4:
    `10 bit ..` the modifier, `10 .. u` usage u unless 0 / ff, `f0 ff n` n << 8 | 0xff); a key of
    the layout (`code`) is then written at the slot filed under its code. kbd.rs `mg_slots` does the
    same with the table it reads.
  - Write (FUN_0042bab0): 1, the base is layer 0 as read when the profile is 0 and zeros otherwise,
    every key of the profile encoded over it, ten 9s at layer << 9, 2.
  - Per-key colours, mode 0 "Custom Light" (config_func 0x111): read with 0a (FUN_0042b460) and
    written with 0b (FUN_0042d540, after a 100 ms wait) at profile << 9, seven reports (the last
    0x30), R G B at each key's slot for the first 0x80 slots (the colours are COLORREFs, byte 0 red:
    the palette buttons are 0x505ff red, 0x12fbff yellow). The write is zeros with every key's
    colour laid over. Off on this keyboard is ff, not 0 (kbd.rs `off_hw`).
  - Macros (FUN_0042c3f0), written with 0d inside 1 / 2: 32 offsets of 16 bits, then from 0x40
    each macro's events `delay_lo delay_hi flags code`, delay at least 1. Key pressed `40|2 usage`,
    released `2 usage` (usage by the VK table FUN_0046b3b0), modifier `40|1 bit` / `1 bit`, mouse
    `c2 n` / `82 n`; the last event, a key's release, also gets 0x80. The recorder (FUN_0043aeb0)
    puts the interval on the event before it, so the delay is the time after an event. Its mouse
    codes are 1 left, 2 middle, 3 right, and 7 / 8 for a side button going down / up whichever
    it is (FUN_00467a20 from the raw input flags), so the side buttons are not offered. The image
    goes out 0x38 at a time and the rest (an empty write when nothing is left) at 0, 0x800, 0x1000
    and 0x1800, one copy a profile. A key's `70 n v`: n the macro's place in the list, v the repeat
    field (FUN_0043a9d0): 1..255 times (over 255 becomes 99), 0 "press cycle" (while held), ff
    "switch cycle" (until pressed again).
  - Photo: keybord_bg.png is the case alone, the driver draws the keys; gen_mg.py draws them on it
    (rectangle + (70, 70)).

## Still unsupported (2026-11-06)
- M601-3 / S101-3 (Config.exe + hid.exe + REDRAGON_MOUSE.sys, PixArt 093a:2530): a kernel filter driver
  does the remapping on Windows (DeviceIoControl); nothing to port without reversing the .sys.
- NOEXE (no driver in the download): S139, K552W-RGB-JPTI, K617GGB-RGB-M.

## Layout variants, and why the generator used to lose them (2026-12-11)

`gen_kbd.py` deduplicated on `(name, vid, pid)`. That is right for the many
packages that ship the same product twice, and wrong for a **layout variant**:
the vendor's European build of the K762-RGB-PRO declares the same name and the
same ids as the PK build, the same password, and a different key set (106 keys
against 105, with slots 10 and 75 the other lacks and without its slot 80).
The first package met won and the other was dropped in silence.

The signature now includes the sorted matrix slots, which surfaces exactly
four products with real variants and nothing else:

| product | key counts |
|---|---|
| K618RGB-PRO | 94, 118 |
| K762-RGB-PRO | 105, 106 |
| K649-RGB | 82, 83 |
| K653-RGB | 96, 97 |

Two of those pairs answer different passwords, so each is identified on its
own. The K618 and K762 pairs share one password, and the app offers both and
asks, which is what it already does for the ids several products share.

## The last audit finding, and where its DPI ladder actually was (2026-12-11)

`audit_registry.py` reported the M914 / M914W, `CID 0x33 MID 0x05`, in two packages, and
`gen_sino_old.py` was dropping it because `dev_table()` knew `DPISET`, `0x3395` and `0x3104`
and returned `None` for anything else. Its `Cfg.ini` declares the sensor but not the ladder:

    VID=0x25A7  PID=0xFA7B  CID=0x33  MID=0x05
    Sensor=0x3325  DPIH=35  DM=5  DPI=500,1000,2000,3000,5000  DR=0x125

**Borrowing a sibling's ladder does not work, and I proved that before looking further.**
Within the `CID 0x33` family the four products declaring `Sensor=0x3395` do share one
520-step ladder, byte-identical, so the ladder looked like a function of the declared sensor.
But the products declaring `Sensor=0x3325` split into a 54-step group (M913, M801P-RGB,
M686-RGB, to 10000 cpi) and a 160-step one (M808-KS, to 16000), and nothing in the packages
separates them: same `Sensor`, same `DR=0x125`, same `DM`, and `DPIH=46` on both sides.

**The ladder is per driver build, and it is plain data in the binary.** No emulator needed.
In the M914's own `OemDrv.exe` the code compares the sensor against `0x3325` and then walks
two parallel arrays of 4-byte values, cpi at `0x5de718` and register at `0x5de970`, with the
loop bounded at `0x95` entries of which 49 are filled: 200..5000 cpi, step 100. That stops
exactly where the package's own `DPI=500,...,5000` list stops. Those 49 pairs are `T3325` in
`gen_sino_old.py`, read with a PE section walk rather than Ghidra.

**The build had to be trusted before the product could be written to.** The M914's build,
`6124669c`, was not among the three known DEV_n builds, and adding it on the strength of a
matching 32-byte prologue would have meant shipping an entry whose write path nobody had
checked. Byte comparison is the wrong test here: these functions begin by loading a stack
cookie whose address differs per build. Decompiling the three that matter settled it:

- `SendCommand` at `0x4523a0`: report 8, 17 bytes, the CompX checksum (`'U'` minus the odd
  and even sums), `HidD_SetFeature` with 3 retries and `Sleep(50)`
- `GetData`: `ReadFile` of `0x11` bytes with the buffer's first byte set to 9, the input report
- `CheckPsd`: command 1 as `01 00 00 00 08` followed by 4 bytes of `(rand %% 100) + 1`

All three are the DEV_n protocol, so `6124669c` joins `DEV_BUILDS` on evidence.

With that entry in place the audit is clean: **213 entries agree with their package, 0
disagree, 0 packages without an entry.**

`emu/sino_old_builtin.json` is now optional rather than required at startup. It belongs to
the Lowerdev builds, and demanding it meant a DEV_n product could not be generated without
a dump it never needed.

## Macro, Game and ScreenParam: what is decoded and what is not (2026-12-11)

Sizes and command numbers were already confirmed (`Macro = 5` at 4 x 0x900, `Game = 6` at
0x200 per index with the index in `arg`, `ScreenParam = 0x0b` at 0x20). These are the
contents, read out of the G5 driver de7646c7.

### The macro block container -- decoded

`CDevG5KB`'s own logger gives the layout away. It prints each entry as
`Macro[%d]: addr=0x%x(%d), size=0x%x(%d include name size), name=` and then the data, and the
code behind it (`FUN_0048cf77` region) reads:

- a directory at the start of the block, **4 bytes per entry**: `u16 addr`, `u16 size`.
  `addr` is the record's offset inside the block, `size` its whole length, name included
- at `base + addr`: `u8 name_len`, then the name as UTF-16 (`FUN_00407c10` prints it wide),
  then the data at `base + addr + 1 + name_len` running for `size - name_len - 1` bytes
- the whole block goes out through vtable slot 0x58 with the total size, not per entry

Named declarations that belong to this: `MacroBufferSize` (1024 per the KB.ini files) and
`MacroInsertMask`.

### The macro action, in memory -- decoded

The editor holds actions as a count at `+0x58` and an array at `+0x5c`, **12 bytes each**:

    u16 code | u16 flags | u32 delay | u32 param

`code < 0xf5` is a key and `>= 0xf5` is not (only then is `param` read); `flags & 1` marks
the variant that takes `delay + 3`. The delays accumulate, so each item's `delay` is relative.

### The macro action on the wire -- decoded

`FUN_0048be50` is the serializer, one macro at a time, and it writes a record as

    u8 name_len (bytes, the name capped at 0x1e wide chars) | name UTF-16 | action * 4 bytes

Each action is **4 bytes**:

    byte 0 = kind << 4 | (delay >> 16) & 0xf,  plus 0x80 for a release (flags == 0), kinds 0-2
    byte 1 = (delay >> 8) & 0xff
    byte 2 = delay & 0xff
    byte 3 = the HID usage, or the button bit, or the parameter

`delay` is clamped to `0xfffff`, so it is 20 bits held big-endian across the low nibble of
byte 0 and then bytes 1 and 2. **Corrected 2026-12-11** (this said kind 1 for an ordinary key,
which a write would have got wrong on every key): `kind` is **0 for an ordinary key** (its VK
looked up in the 0x70-pair table), **1 for a modifier** (VK 0x10-0x12, 0x5b/0x5c, 0xa0-0xa5,
mapped by a switch to 0xe0-0xe7), **2 for a mouse button** (editor codes 0xf0-0xf4 = bits 1, 2,
4, 8, 0x10), 3 and 4 for the editor codes 0xf8 and 0xf9, and 5 for 0xf5 / 0xf6 (the second
negating its parameter); 3-5 carry no release bit. `flags & 1` is the press: the editor's own
timeline (`FUN_00402880`, InitByMacro) opens a bar on an action with it and closes the bar of the
same key on one without, so the `0x80` the device holds marks the release, as `g5::macros`
already read it. On the device whose object has 1 at `+0x10` of the one at `+0x10`, buttons 4
and 5 swap (0xf3 -> 0x10, 0xf4 -> 8). An action whose usage cannot be resolved is dropped with
`StMacro_To_HdMacro: get wrong hid` rather than written.

All of this is no longer a reading: `tools/re/emu/g5_macro.py` runs `FUN_0048be50` itself under
emulation against a model of it, and 9300 random macros (names up to 40 characters, every code
0-0xff, delays across the clamp, both device types) agree byte for byte.

That makes a directory entry's `size` exactly `1 + name_len + 4 * actions`, which is what its
logger means by "include name size".

### The VK to HID table -- extracted

Byte 3 comes from a `switch` for the modifiers (VK 0x10/0xa0 -> 0xe1 and so on) and otherwise
from a table of 0x70 pairs at `DAT_00605fd0`, stored `[hid, vk]` and read with stride 2. All
112 are filled. Reading it needs no Ghidra, only a PE section walk, and it checks out against
the obvious entries: hid 0x29 with VK 27 (Escape), hid 0x3a with VK 112 (F1), hid 0x64 with
VK 0xe2.

### How a key is bound to a macro -- decoded

In the editor's own array a key whose byte 3 is 5 is a macro binding. On the way out the
writer clears that byte and ORs the macro's buffer id in, less one:

    matrix[idx * 4 + 3] = 0
    matrix[idx * 4] |= (buffer_id - 1) << 24

Buffer ids are handed out from 1 as macros are met, and running past `MacroBufferSize` logs
`!!!!Macro buffer too small` and stops rather than overwriting. The writer also refuses to
send unless the sizes it recorded add up to the data it collected, which is a useful check to
copy rather than invent.

### The Game block -- decoded

Not a key table, which the shape had me assume four times: 0x200 bytes with three indices is
exactly Matrix's shape. The `ColorGroup[%d]` branch of `CDevG5KB::ApplySetting` builds it by
walking the keys and writing each one's colour into **three separate channel planes**, indexed
by that key's **LED index** rather than its matrix slot:

    plane[GameRGBIndex[channel] * 0x3f + led_index] = that channel of the key's colour

`GameRGBIndex` in a product's KB.ini therefore says which plane carries which channel, the way
`RGBIndex` does for ordinary lighting. All 108 products that declare it declare `0,1,2`, so
the registry does not carry the field; one that departed from it would read with its planes
swapped. The driver sends `nLedNum * 3` bytes and only for the groups whose dirty bit is set,
so the command's `arg` is the colour group, 0 to 2. The plane stride is a literal `0x3f`, not
the LED count, and `g5::game` reads it the same way instead of deriving it.

Four approaches led nowhere first, each worth recording because each looked reasonable:
`callers:48aeb0` finds only the vtable entry, `str:SetGame failed` only the three transports,
`str:GameRGBIndex` only the KB.ini parser, and of the 459 `call [reg+0x68]` sites in `.text`
none is in the apply region. What worked was re-reading the apply function already in hand and
asking which vtable slots it calls. The vtable is at `0x60eb7c`, with `SetGame` at slot 0x68
(`0x48aeb0`) and `GetGame` (`0x48af10`) next.

### What is read but not written

Correction (2026-12-15, K762-RGB-PRO OemDrv v2.0, `CDevG5KB::ApplySetting` FUN_0049c010): a plane
is **0x7e** bytes, not 0x3f. The decompiler steps a 16-bit pointer there (`puVar10 + 0x3f`); the
byte pointers beside it step `bVar * 0x7e`, a group is 0x17a (three planes), and SetGame (vtable
0x74) sends 0x17a bytes with the group as argument, for a group whose dirty bit (+0x2444) is set,
when flag 0x10 and the mode is the custom one, or flag 0x20. The LED index (key info +0xd) is the
key's `[KEY]` slot, the last number of `Kn=`, so `Key::matrix`. That build's KB.ini: Fw=26,
GaoshouGroupNum=1, GameRGBIndex=0,1,2, GaoshouIndex=18 (LedOpt19 = hw 21).

The length across builds: every CDevG5KB package in the fleet (115 Fw=24, 19 Fw=26 KB.ini) has
GaoshouGroupNum=1 and GameRGBIndex=0,1,2, so group 0 with planes 0,1,2 is all of them. The newer
OemDrv builds send the group as 0x17a bytes, a literal (K762-RGB-PRO 20251111, K786-WL 20261202,
which is Fw=24). Older ones send `nMatrixLen * 3` from the same buffer (K688-RGB-PRO 20240715,
FUN_0048ece0: SetGame is vtable 0x68 there, `(group, buf, dev[0xa6] * 3)`, dev[0xa6] the config's
byte at +0x2ff4); the planes are 0x7e apart in both. Dragonize sends 0x17a, as the current driver
does to the same keyboards.

Written since then: `g5_read` reads group 0 into the window's per-key colours (`g5::game_colours`,
`KbConfig::game`), the Keys tab paints them, and `g5_write_colours` reads the group again, lays the
painted keys over it (`g5::game_block`), sends it and reads it back, by cable (command 6, `g5::read_game` / `write_game`). Not over the dongle: CDev3632 has no SetGame
and its ApplySetting sends no colour group (the `ColorGroup[%d]` string has two callers, the 916KB
and G5 ApplySettings), so the driver never writes them that way. The macros were
in the same place until 2026-12-11; they are written now (section "G5 macros written" below).

### ScreenParam -- what it is for

Not a parameter block in the sense I had assumed. The declarations around it are `ScreenCX`,
`ScreenCY`, `MaxScreenFrame` and `RGBScreen`, and the driver writes `%sscreen_img%d.png`, so
these are the keyboards with a small RGB display. Dragonize dumps the 0x20 bytes.

Written (2026-12-15, OemDrv.exe of K762-RGB-PRO v2.0 20251111): only by InitScreenParamThread
(FUN_0045a130, 2 s after the keyboard opens and when KB.ini has SendTimeOnOpenKB), through
FUN_00472530 into CDevG5KB vtable +0x54 = SetScreenParam (FUN_0049a480): command 0x0b,
argument 0, 14 bytes, no answer waited for:

    VOL 00 00 YEAR(LE16) MONTH DAY HOUR MINUTE SECOND DAYOFWEEK 00 00 00

VOL is the default endpoint's master volume in percent (FUN_0047db50, IAudioEndpointVolume);
the last three bytes are whatever the stack held. See the screen section below.

### Every remaining family read, and the fit rule corrected (2026-12-11)

`audit_emu.py` is that sweep, kept runnable: it compares every generator dump under `emu/`
against the registry and says `360 agree, 4 differ, 1 with no entry`, the four being the two
double-drawings below reported out of two dumps each. Run it after any registry edit.

With the keyboard families done, the rest of the fleet was compared the same way, build by
build, against what `emu/` already holds. Nothing had to be emulated again:

| family | builds read | result |
|---|---|---|
| sino keyboards (`kbd.json`, `kbd_add`, `kbd_var`, `kbd_s176`) | 124 | 122 agree rectangle for rectangle, 0 missing |
| VIA (`gen_via.py`) | 4 | all four agree, and the registry's fifth (K751) is a keyboard whose definition is no longer in the fleet |
| compx mice (`compx.json`, `compx_add.json`) | 45 | every id in an entry |
| sino_old, xyui, bydui, libdc, mosart, pixart mice | 23 | every id in an entry |
| st / mk / mg keyboards | 6 | every id in an entry |
| duilib mice | 20 | two ids in no entry: see below |

`gen_via.py` was never broken. It takes `OUT.json PHOTO_DIR`, and running it with one argument
is what produced the `IndexError`.

**The fit rule has a second half.** The rule derived for HidServ and xyui -- use the vendor's
drawing as it is, and resize one wider than 650 -- made 108 of the sino keyboards agree but put
the K585-PRO at 5 rectangles of 47. Its entry's picture is 361x300 and the package's is 403x335:
the drawing is fitted into **650 x 300**, not just 650 wide. With the height in the rule the
K585-PRO agrees to the pixel, and nothing that agreed before changes, since no other package's
drawing is over 300 tall.

The two sino builds that still differ are both the vendor shipping two drawings of one keyboard,
which is the same thing the K630-RGB does:

- **K539** (package `640-_Anubis_K539-PRO`) is the `k607p-kbs` entry: 87 keys, identical
  defaults, identical glen 0x88, the same 22 lighting modes, and two rectangles 3 px apart. The
  entry now carries the name `K607P-KBS / K539-PRO`, because a K539-PRO owner had no way to
  guess which model to pick.
- **K631RGB-PRO** (package `645-CASTOR_PRO_K631RGB-PRO-P`) is the `k631-rgb` entry: 68 keys on
  both sides, 66 shared slots, built from a 628x210 drawing while this package draws 674x229.

### The K598P, which has no password (2026-12-15)

Its Cfg.ini (package `772-K598P-KBS-M`, OemDrv build 1c1026da, 258a:0049) has `;PSD=...`
commented out, and gen_kbd.py left `psd` empty, so gen_models.py skipped it as incomplete. The
drivers read an absent PSD as six zeros and then skip the check: KeyboardDrv compares the
answer to `05 81` only when the first word of its PSD is non-zero (0x445101), and the 1c1026da
build has no GetPassword at all; it only sends `05 01 p0..p3 00 00 00` (SET feature 9 bytes,
three tries 200 ms apart, then 20 ms, FUN_00443e50) before a write when its PSD is non-zero,
which it never is here. So any keyboard of the id is taken. gen_kbd.py now gives an absent PSD
as zeros; the entry (`k598p`) carries `[0; 6]`, which no keyboard answers, so it is listed with
the other candidates whenever the password names none of them. K539 and K631RGB-PRO also have no
PSD and come out the same, but they are the `k607p-kbs` and `k631-rgb` entries (above).

### The mouse in four keyboard combos (2026-12-11)

`320f:221c` and `320f:221d` are in no entry, and they are the mouse that ships with the
K654-RGB, K670-RGB, K771BGP and K774-WL. One mouse: both packages give the same nine buttons and
the same render, with 221c the wired link and 221d the 2.4 GHz one.

`du_mouse_entry.py` writes it. Everything but the picture is the vendor's, and each mapping was
checked against the M694-RGB entry first:

| field | where it comes from | checked |
|---|---|---|
| sensor | the package's 520-step cpi table is the registry's `0xb03c`, entry for entry | identical |
| dpi | `(0, 519)`, the ends of that table | identical |
| off | the key's index in the package's table | identical |
| defaults | `(p1 << 8) \| type` | reproduces all seven of the M694-RGB's |

The picture is the one approximation. The registry's mouse pictures are all 189x270 with the
callout marks placed by hand, so the writer fits the package's own render into 189x270 and
carries each rectangle's centre through the same fit. Run against the M694-RGB it lands within
a few pixels of the hand-placed marks (94 vs 95, 82 vs 81, 92 vs 93, the worst 134 vs 145),
which is also what shows that the registry's picture is that render. Only the drawing is
approximate: a button is addressed by its `off`, which is read from the package.

## G5 macros written (2026-12-11)

The block, read out of `FUN_0048c220` (the assembler `CDevG5KB::ApplySetting` calls before it
sends anything) and `FUN_0048aa10` (SetMacro):

- SetMacro is AccessData command 5, argument **0**, the whole block in one go, `total` bytes:
  there is one Macro block, not one per layer (`dump` still asks arguments 0-3, to see what a
  keyboard answers for the others). GetMacro (`FUN_0048aa60`) has no caller: the Windows app never
  reads macros back, it keeps them itself.
- Block = directory of `u16 addr, u16 size` per macro, then the records. `addr` counts from the
  block's start (the running data offset plus `count * 4`).
- Buffer ids from 1, given in the order the keys bound to a macro are met walking layers 0-3 and
  each layer's editor keys; a macro bound to several keys is written once. Before each new macro
  the assembler stops if the data already taken has reached `MacroBufferSize` (1024 in all 82
  KB.ini that declare it).
- A key bound to a macro: `keyinfo_to_hardware_code` (FUN_0048b7c0, major 5) gives
  `03 mode count 00` from the macro object (`+0x0f` play mode: 0 -> `03 01 count`, 1 -> `03 02 01`
  "until the key is released", 2 -> `03 04 01` "until any key is pressed"; `+0x0e` the count),
  and the assembler puts `id - 1` in the last byte.

Dragonize writes it (`g5::macro_record` / `macro_block` / `macro_key`, `kbd::g5_macro_block`)
only over the cable, only when no key outside the window's layer 0 plays a macro (it would be
renumbered), and keeps the block it replaces beside the key table. The records are held to the
driver byte for byte (`g5_driver_macros.in`, 400 macros); the assembler and the binding are
read, not run, since the assembler walks the app's macro manager objects.

## CompX lighting (2026-12-12)

"Mouse Drive Beta.exe" of the M991RGB-PRO (ilspycmd 8.2 in the dotnet sdk 8.0 container) and the
HIDUsb.dll it carries (Costura `costura32.hidusb32.dll`, plain PE; Ghidra): `FlashDataMap` holds
`DPILed dpiLed` (mode, brightness, breathSpeed, enable) and `LedBar ledBar` (mode, color[3],
speed, brightness, enable). ProtocolDataParser puts them at flash 0x4c / 0x4e / 0x50 / 0x52 (one
value + check byte each) and 0xa0 (six bytes + check) / 0xa7 (enable + check); a field whose
check fails takes the defaults 2 / 0x80 / 3 / 1 and 1 / ff ff ff / 8 / 9 / 1. ProtocolDataUpdate
(FUN_10006d40) writes a field only when the window's value differs from what it parsed.
- Light bar (FormMain): customComboBox_LEDMode values 0..6 (language file: OFF, Rainbow Moving,
  Single color, Rainbow Fixed, Neon, Rainbow Flicker, Colorful Fixed); 0 -> enable 0, else
  enable 1 and mode = value. Speed and brightness trackbars 0..9 (shown + 1), RGB free.
  ValueConvert.SetLEDMode: colour on 2 and 3, speed on 1, 2, 4, 5, brightness on all but 0.
  Shown when Config.ini [Device1] DisplayLight = 1 (8 registry entries, `compx::BAR_KEYS`).
- DPI light (_2In1 / _3In1 "DPI Light Effects"): index 0 off (enable 0, mode kept), 1 fixed
  (brightness trackbar 1..10 -> DPIIndexToBrightness 16 30 60 90 128 150 180 210 230 255), 2
  flicker (speed 1..5). Hidden when SensorUI's third value is 0 (`compx::DPI_LIGHT_KEYS`, 18).
- Dragonize: `compx::lights_to_profile` / `lights_from_profile`, the Lighting tab lists the modes
  like a keyboard's (`Model::mouse_lights`); a saved profile that never held these lights
  (`Profile::lights_known`) writes none.
- Qt (hidusb) drivers (M913-WL.exe, FUN_0042f350): [Drive1] MouseLight, RecevieLight, OneLed and
  ThreeLed each show one frame (missing = 0); LightMode is read alongside (its value 2 everywhere
  = the DPI light's default, the effect combo FUN_00512d90 has the same off / steady / breathing
  0 / 1 / 2). The mouse frames write the same flash through HIDUsb.dll's ProtocolDataUpdate, so
  MouseLight = 1 joins BAR_KEYS (6) and a LightMode key DPI_LIGHT_KEYS (11). The receiver's own
  lights (HIDUsb UsbServer_Set4KDongleRGB cmd 0x14 `mode + 3 RGB`, SetDongleRGBBarMode 0x18,
  SetDongleIndicatorLed 0x2c: off / polling / battery / link / DPI) are off in every package
  (RecevieLight = 0), so not offered.

## CompX macros (2026-12-11)

Read out of three places that agree: HIDUsb.dll (M814W-WL package, 7f28887f; exports
`MacroKeyToBuffer` 0x10008440, `BufferToMacroKey` 0x10008510, `ProtocolDataUpdate`), the Qt
driver's object files, which ship with their symbols (`Buttoninterface::MacroDownLoadData`,
`FunctionSet::SetKeyFunction(int, KeyFunMap, MacroKey)` -> `m_Datamap.keys[k]` +
`m_Datamap.macroKey[k]` -> `ProtocolDataUpdate`), and the .NET "Mouse Drive Beta.exe" decompiled
with ilspycmd 8.2 in a `mcr.microsoft.com/dotnet/sdk:8.0` container (`DriverLib.KEY_CLASS`
KC_MacroKey = 6, `KEY_STATE` KeyDown 0 / KeyUp 1 / NULL 2, `HID_CODE_TYPE` Modify 0, Normal 1,
Media 2, Power 3, Mouse 4, MoveXY 5; `CustomKeyFunction.UpdateMacro`: `keys[k] = {6, k,
CycleTimes}`; `FormMain`: CycleTimes 1-250, 255 until any key pressed, 254 until released, 253
until this key pressed). Enum values come out of the metadata with `dnfile` too, without the
container.

- Flash: macro of button k at `0x300 + 0x180 * k` (ProtocolDataParser walks 16 of them),
  `0x21 + 5 * N` bytes written (`ProtocolDataUpdate` fills a 0x180 buffer with 0xff, runs
  MacroKeyToBuffer, writes that many).
- Layout in compx.rs (`macro_buffer`). The check byte covers 0x1f (the count) to the last
  action, not the name. A delay is the time after its action, 16 bits big-endian; the editor
  clamps it to 65535 (`MacroKeyDriver.InsertDelay`) and folds a delay row into the action
  before it (`AddMacroKey`, `Sorting`).
- BufferToMacroKey refuses a macro of fewer than 2 or more than 70 actions, and a name of 0 or
  more than 30 bytes, and the check byte.

Dragonize: `compx::macro_buffer` is held to MacroKeyToBuffer run under emulation
(tools/re/emu/compx_macro_fixture.py, 300 macros, byte for byte); a button bound to a macro of
the window gets `06 k cycles` and its macro is written first, and only when the mouse holds
other bytes there; reading a mouse names its macro buttons after the macros it holds.

## Sinowealth mouse macros (OemDrv 7875e77b, CDev8948; 2026-12-11)

vtable 0x5e8fb8 (RTTI .?AVCDev8948@@): slot 4 FUN_004140d0 = keyinfo_to_hardware_code, slot 5
FUN_00414810 = StMacro_To_HdMacro. CDev816 (vtable 0x5e8f8c) has its own (FUN_00410f80).

- Key code: macro (key type 5) `70 id mode loops`, mode from the macro object +0x10 (0 -> 1,
  1 -> 2, 2 -> 4), loops +0x68 (0 -> 1); fire / bullet (type 0xc) `60 id|0x80 mode loops`.
  The id is filled in by FUN_00415610: buffers from 1 by first appearance over modes 1..n and
  each mode's key list; bullets after the macros (or from 11 on firmware type 2).
- SetMacro FUN_00413960 (ecx = id, esi = record, length 0x1fe): feature report 4,
  `04 30 02 00 00 00 00 00 id` + 0x1fe bytes (FUN_00413430 sends 0x207 bytes). Apply sends
  the macros (20 ms before each), the bullets, then each mode's matrix.
- Record (FUN_00414810): count big-endian, then 3 bytes an action while it fits under 0x1fa
  (168 actions): `kind << 4 | (delay >> 8) & 0xf`, `| 0x80` when the action is a press of kind
  1, 5 or 6; delay low byte (0 written as 1); value. Kinds: 1 mouse button (f0-f4 -> 1, 2, 4,
  8, 0x10), 2 / 3 / 4 movements (f9/fa, f7/f8, f5/f6, value = parameter or its negation; 0
  falls to the key table), 5 key (HID from the VK table DAT_005e8618, 0x6c pairs), 6 modifier
  (Shift 2, Ctrl 1, Alt 4, Win 8; left and right alike).
- The mouse is never asked for its buffers; Dragonize keeps the window's macro names for keys
  that read back as `70 ..`.

Held to the driver: tools/re/emu/sino_macro_fixture.py runs FUN_00414810 on 400 random
objects, `sino::the_records_are_the_drivers_own` makes every record again.

## duilib mouse macros (M916-LIT build, Redragon M916-LIT-1K.exe; 2026-12-11)

HidServ commands of the build (FUN_00481c80 ..): 01 / 02 bracket, 03 info, 04 info back, 05 / 06
settings, 07 / 09 key table, 0a / 0b key table of keyboards per profile (offset index * 0x200),
0x12, 0x15 macro image, 0x17, 0x1a, 0x1b, 0x1c, 0xaa.

- Key (UI FUN at the CONCAT12(0x70/0x71) switch, case 9): `70 n mode` with mode the
  `keyset_macro_over_combo` index (0 Regular, 1 Release Stop, 2 Press Down, 3 Release
  Immediately), or `71 n times` for index 4 ("Stop after the specified number of times",
  `keyset_macro_cycle_edit` 1-255). The key table write FUN_004ac3f0 renumbers n by first
  appearance over the keys.
- Image FUN_004acd60 (command 0x15 from offset 0, between 01 and 02): `aa 55`, length, N; bytes
  6-0x0f never written (heap); directory of N offsets from 0x10; per macro event count (2 bytes),
  2 bytes never written, 4 bytes an event (FUN_00451200 from the JSON macro.config): Delay
  (2 bytes LE), Type | 0x80 if Action == "down", Button. Limits: 0x40 events a macro, length within
  info [6] * 0x80.
- Recorder: Delay = ms since the event before (0 for the first; GetTickCount), so a delay goes
  with the event after it. Types: 1 mouse (table 0x6d1e28: WM_LBUTTON 1, R 2, M 4, XBUTTON1 8,
  XBUTTON2 0x10), 9 modifier (table 0x6d1e88 byte 3: LCtrl 1 .. RWin 0x80), 0x0a key (byte 4 =
  usage; 105 usages, `du::recordable`).
- No command reads the image back.

Not emulated (the image is built from the JSON objects); du.rs follows the disassembly.

Keyboards (K719-RGB-PRO.exe of 83-GALATIN_PRO_K719WG-RGB-PRO, checked 2026-12-15): the same
keyset UI builds `70 n mode` / `71 n times` (case 9 of the CONCAT12 switch). CEevisionKeyboardDevice
numbers the macros over the key table by first appearance (FUN_004a0060) and its vtable slot 166,
FUN_004a0670, lays out the very image above (`aa 55`, length, N, offsets from 0x10, count + 2 unset
+ 4 bytes an event through FUN_0044e210) and sends it with FUN_00483110 = command 0x15 from 0 in
chunks of the device's size, between 01 and 02; refused past info [6] * 0x80. kbd.rs `du_macros`.

## xyui mouse lighting (DeviceDriver.exe b7c5782d, M821-AIR; XYUI.dll; 2026-12-12)
- FUN_0042c060 sends the current mode's t_light_data row: `fc MODE-1 brightness speed colorful
  direction R G B` (wired `08 fc ..`, dongle `bb aa 99 88 09 fc ..`), colour = color_value as a
  COLORREF (low byte R). Row defaults (FUN_0041b0c0, DAT_005708a0): direction 0, colorful 7,
  colorindex 0, color_value 0x51c9. Layout <light> attribute (FUN_0042b2c0 visibility): 1
  brightness slider 0x4e0, 2 speed slider 0x4e8, 4 direction radios, 0x20 RGB palette 0x4f8, 0x40
  eight colour buttons 0x514.. (ids 0x23c..0x243, FUN_0042cdc0 stores id - 0x23c in colorful;
  FUN_0043cfe0 colours ff0000 0000ff 00ff00 00ffff ffff00 ff00ff ffffff + colourful, as RGB),
  0x80 per-LED colours. Slider maxima = brightness_max / speed_max; XYUI.dll MSlider min 0
  (ctor: +0x148 = 0, +0x14c = 10), SetProgress clamps 0..max. Names: language/*.lan 901..913, 521.
- Integrated: xy.rs `lights_from_profile` (packet kept in the profile image, sent when it
  changes), gen_xy_lights.py -> src/xy_lights.in (5 entries; 1a2c:9fff split by package name:
  the S155-PRO family lists Flowing light first and gives Mixed color breathing the buttons;
  M602P-KS = M602U-KS but for those buttons, the M602P list kept). The 8th button (colourful)
  is not offered: the window's colour goes to the nearest of the seven.

## xyui mouse macros (DeviceDriver.exe, M821-AIR package; 2026-12-11)

- The driver keeps keys and macros in SQLite (t_mousekey_macro_data, t_macro_data, t_macrorecord).
  On apply (FUN_00426fa0 / the loop at 0x427xxx) a key with macro_type 3 (macro) or 7 (built-in
  shortcut) is sent with FUN_00426cb0 and no f6.
- FUN_00426cb0(key_code, type, id): a 0x200 buffer, of which 6 x 0x17 bytes go as commands
  f0..f5 (20 ms apart): [0] profile (list 0x4a0) | loop_type, [1] key_code, [2] play_times,
  [3] events (FUN_00427220 for a macro), then [usage, FUN_00421200(up, delay)] per record of
  type 2 (down) or 3 (up); other record types are skipped.
- t_macro_data (FUN_00408dd0, set at 0x4202xx): play_times 1-99 (edit 0x3f0); loop_type 0
  (radio 0x400, string 342 "Loop playback is normal"), 0x10 (0x404, 343 "Cycle until the button
  is released"), 0x20 (0x408, 344 "Loop until any key is pressed"); delay_type 1 / 2 / 3 with
  delay_time for the editor.
- FUN_00421200(up, ms): ms clamped to 31000; 0-10 -> 1, then count | unit << 5 with 10 ms
  (to 310), 50 ms (to 1550), 100 ms (to 3100, unit bits as for 50 ms), 1000 ms (to 31000,
  unit 3); bit 7 = up; a result under 2 is sent as 1.
- Built-in shortcuts (type 7, FUN_00427390): four events each, e.g. 1 = Ctrl+A (e0, 04), 7 =
  Win+E (e3, 08), all at 10 ms.

xy.rs builds the block for a window macro; the codecs are held to the driver under emulation
(tools/re/emu/xy_macro_fixture.py).

## Macros: what is known beyond the families already written (2026-12-11)

### BYDUI mice: the screen (src/tft.rs, 2026-12-15)

Dock software 1.0.0.5 (`Redragon M998 ULT-1.0.0.5.exe`, same ids 372e:1060 / 105f). Its
DeviceDriver.exe keeps a second interface of the same device: usage page 0xff06, usage 1,
output report length 0x40 (DriverComm::EnumerateDevice). DriverComm::SendDeviceTFTData sends
65 bytes through hid_write (SendTFTFeatureReport):

    09 50 CHK 3a CMD DATA..      CHK = low byte of the sum of bytes 3..63

then Sleep(m_tft_delaytime) (config.ini [DELAY] TIME=1); a failed write is retried after 100 ms,
3 times at most. The callers (DeviceMainDlg):

- `b2` Trd_SetTFTMode: byte 5 = m_cur_tft_mode = !LCDModeButton::GetCheck. The button's two
  texts are SetInfoDesc(865 "Animation" = m_startup_desc, 866 "System" = m_sysinfo_desc), and
  DrawControl lights the startup text when m_bDown: 0 = boot animation, 1 = system information.
- `b1` Trd_SetTimeSyns (GetLocalTime): bytes 5, 6 = 0, 7 = wYear % 2000, 8 month, 9 day,
  10 hour, 11 minute, 12 second, 13 wDayOfWeek.
- SetLCDRGB565Data, the "Write to Screen" button: `a0` with byte 6 = frames (at most
  m_gif_maxframes 150) and byte 8 = the "All Frames Delay" box (default 100, one byte); then
  for each frame f, (240 * 135 * 2) / 0x38 + 1 = 1158 reports `a3` with byte 5 = f, bytes 6..7 =
  the piece number big endian and 0x38 bytes of the frame from byte 8, read from a zeroed 0x1c300
  buffer; the 16-dword copy puts the next piece's first byte in byte 64, after the checksum;
  then `a1` with the bytes of `a0`. A cancelled write sends `a2` instead.
- m_tft_width 0xf0, m_tft_height 0x87 (constructor).

The frame (BYDUI.dll LCDViewList::GetImageRGB565Data, from its .pdb): the image is drawn by GDI+
on a 240 x 135 top-down 32-bit DIB filled black, in the rectangle of LCDViewList::GetImageRect:
unscaled and centred when it fits; when wider than the screen and either short enough or wider
than 1.69 : 1, scaled to the width; otherwise to the height. Each pixel becomes
`R & f8 | G >> 5`, `(G & fc) << 3 | B >> 3`, i.e. RGB565 big endian.

### G5 keyboards: the screen (src/tft.rs, 2026-12-15)

The packages with `RGBScreen=1` in KB.ini [OPT] (all Fw=26, 258a:019d, the password decides):

| package | password | siScreen | MaxScreenFrame |
|---|---|---|---|
| K720-RGB-PRO | 06 .. 25 | 240,135 | 100 |
| K725-RGB-PRO | 06 .. 3c | 240,135 | 80 |
| K746-RGB-PRO | 06 .. 58 | 240,135 | 40 |
| K761-RGB-PRO | 06 .. 75 | 240,135 | 40 |
| K762-RGB-PRO | 06 .. 7c | 240,135 | 40 |
| K768-PRO | 06 .. ab | 240,135 | 40 |
| KS98 Ultra (K759 entries) | 06 .. 57 | 240,240 | 80 |

`DrawFrameTime` is in none of them, so the frame thinning below never runs. Text tc_screen19:
images go over USB only.

The burn thread (FUN_004a27a0, OemDrv.exe of K762-RGB-PRO, class `CDevG5KB`, vtable 0x624824):

1. vtable +0x50 SetGIFParam(gif 0, frames, delay, 1) (FUN_0049cfc0): AccessData (FUN_00499460)
   command 0x0d, argument 0, 5 bytes `FLAG << 6 | GIF, FRAMES lo, hi, DELAY lo, hi`, sleep 20 ms
   first; then waits for an answer (below) whose byte 3 must be non-zero.
2. for each frame: FUN_004a24f0 turns the image (GDI+ bitmap of siScreen) into RGB565 big endian,
   rows from the top, `R >> 3 << 11 | G >> 2 << 5 | B >> 3`; vtable +0x4c (FUN_0049cfa0) =
   AccessData_Page (FUN_0049cc20): 512-byte pages, each `ID 0c 00 FRAME SEQ 00 LEN(LE16) DATA`
   (SEQ counts the frame's pages from 0) by HidD_SetFeature (3 tries, 100 ms apart), then an
   answer whose byte 3 is non-zero and byte 4 = SEQ; otherwise the same page again after 25 ms.
   A 240 x 135 frame is 127 pages, the last 0x1b0 bytes.
3. Sleep(50), SetGIFParam(0, frames, delay, 0) (2 when cancelled).

If more than 6 frames and the delay is under DrawFrameTime, FUN_004a2660 keeps an evenly spaced
subset; the delay sent is `delay - DrawFrameTime`. The delay is the "Playback interval (ms)"
box.

Answers: the reader thread (FUN_00498c30) ReadFiles 8-byte input reports from the same handle
and queues those with byte 1 = 0x0a and byte 2 = 6; FUN_00498df0 takes the next within 8 s.

Not reproduced: the driver's dialog lets the user drag and zoom the image inside the screen
(tc_screen1/2); Dragonize scales it to fit, centred on black.

### BYDUI mice: written (src/bd.rs, 2026-12-11)
`DeviceMainDlg::SetMouseKeyMacroData` numbers the profile's macro keys (m_mapMacroIndex: macro id
-> counter in key order), calls `SetMouseMacroData`, sleeps 100 ms, then writes the keys
(`31` / `32` blocks) with `03 mode count n` (GetMouseData: mode 1 = play `count` times, 4 = until
released, 2 = until any key; the window's third loop radio, "until the trigger key is pressed
again", is macro_type 3, which GetMouseData writes as mode 1 count 1).
- image (up to 0x2000, refused past 4000 bytes): directory of 4 bytes a macro (offset LE16,
  size LE16 = 1 + 4 events), then per macro `06 'A' 'B' 'C' 'D' 'E' 'F'` and 4-byte events:
  flags, delay after it (big-endian; delay records add onto the event before them, a leading
  delay onto the first event's, a trailing one is dropped, the last event keeps 00 01), code.
- records (RecordInfo.type_): 1 delay (value = ms), 2 / 3 key down / up (flags 00 / 80, | 10
  for VK a0..a7, 5b, 5d; code = GetFlashKeyCode(VK): A..Z, 1..0 and a 90-entry table, all plain
  HID usages, modifiers e0..e7), 4 / 5 mouse down / up (flags 20 / a0, code = button bit 1 L,
  2 R, 4 M, 8 back, 10 forward: OnMacroInsertEventValueMessage), "Scroll Up" / "Scroll Down" in
  the name -> 50 .. 01 / ff; 6 / 7 wheel (50, 01 / ff). The window records 990 events a macro.
- framing (DriverComm::SendFeatureReport, the same 64-byte report 3, CHK = sum of 2..63):
  `03 CHK 65 3a TAG DEV CMD TAG' LEN DATA` with DEV = m_dev_cmd (0 cable, 1 dongle:
  UpdateDeviceList / GetMouseStatusData); answer as for `50`: byte 2 status, byte 4 = TAG.
- cable: (200 ms) `TAG 1 CMD 57 01 LEN 6: 57 03 len_lo len_hi` and `TAG 3 CMD 55 03 LEN 9:
  55 00 00 00 00 00 10` (both answered, SetMacroConfigData), then 25 bytes a report `TAG 0
  CMD 50 04 LEN n` (not answered, 30 ms apart; LEN = what is left on the last), after every
  40th `TAG 50+i CMD 51 TAG LEN 3: 51 sum_lo sum_hi` (16-bit sum of those 1000 bytes; i = the
  report's index), at the end `TAG 60 .. 51 60 03 51 sum` of the rest and `TAG 70 .. 5e 70 01 5e`.
- dongle (DEV 1 in every report; written since 2026-12-15): Start24GRFFastData (0x452210)
  first: 50 ms, `TAG 0 CMD 44 00 LEN 9: 44` unanswered, 50 ms, `TAG 1 CMD 57 01 LEN 6: 57 03
  len_lo len_hi` (sent again 100 ms later if the write fails, 3 times), then 30 GET_FEATUREs of
  report 3 50 ms apart, 50 ms, 30 more (they only feed the log). SetMacroConfigData then sends
  `TAG 2 CMD 52 02 LEN 2: 52 00` where the cable has `57`, and the rest as on the cable with
  50 ms (m_delay_time2) where the cable has 30 (m_delay_time).
- answers (SendFeatureReport 0x453710, wait = true): the report once, then up to 5 GET_FEATUREs
  with the delay before and after each; byte 2 status (0 ok, 1 failed, 2 busy), byte 4 = TAG.
  Its result is never looked at by these callers.

### PixArt mice: written (src/pxi.rs, 2026-12-12)
FUN_10016370 lays the driver's macro list into its settings struct: macro j's pairs at 0x408 +
0x100 j (j < 8) / 0xc08 + 0x200 (j - 8), name (8 bytes, 0xff-padded) 0xf0 / 0x1f0 further. Pairs:
play count (big-endian, 0 = 1), then per event `release << 7 | delay / 10, code` (keys: HID usage;
modifiers 0xe0 + bit; mouse 0xf0 + bit; f5 / f6 move, f7 wheel with value pairs), delay from
1270 ms on as 0x7f and a big-endian pair of delay / 10. FUN_1001ae70 compiles all ten into the
EEPROM (after filling 0x900..0x1b00 with 0xff): macro j at 0x900 + 0x100 j (14 events), 0xf00 +
0x200 (j - 6) (30), 0x1300 + 0x400 (j - 8) (62); header `7f 02 70 00 73 60 71 S 72 T 29 hi 70
n|80 73 n>>7|60` (S, T from 0x9f0 + 0x100 j whatever the slot, n = count - 1), 16 bytes an event
`6d d 6e d>>8 6a 48 6a 40 50 R ...regs 50 R|1` (d = delay + 10 ms; keys in six rollover slots,
register 0x0d - slot; modifiers register 0x52 = mask; mouse 0x4f and register 0x50's high bits
= the bit-reversed button state), trailer `50 R 6a 40 ff ff ff 00` + name. R = register 0x50
state, a global (DAT_100cc0cc, 0 in a fresh process) carried from macro to macro. A button plays
macro j with code 0 and mask j = 1 << button (FUN_1001d230 type 6, value 0x47 + j). One play
mode: N times. tools/re/emu/pxi_macro_fixture.py runs the compiler on 120 random structs.


## Sinowealth mouse lighting (OemDrv 86e99000, CDev8948; 2026-12-12)
- Effect table (FUN_00476890 from `L"LedOpt%d"`): 15 entries of 16 dwords at 0x651c10: present,
  label, firmware mode, speed flag, brightness flag, direction flag, ?, colour count, 8 colours.
  Built-in for MsFw & 0xf = 3 / 6: modes 1-9, 10 when ShowReaction (=2: 7 colours), 11 when
  ShowOneStream, then 0 (off); speed on 1 3 4 5 8 9 10, brightness on 2, direction on 1, colours
  2:1 3:7 6:6 7:2. Cfg [MS] LedOpt<n> = mode, label, speed, brightness, direction, ?, count,
  colours (from the 8th value, R G B) replaces entry n-1. The list (FUN_0043c6a0): first EffectNum
  entries (0 = the leading present ones) whose LedMask bit is clear.
- Page (FUN_0043d5e0): speed slider (control 0x3d8, SetRange 1..3), brightness slider (0x1648,
  1..4), direction radios (0x2a1c / 0x2b80), colour buttons by count (ShowLEDColor). Slider
  position = the stored value (FUN_0046d150 with [effect+0] / [effect+4]).
- Encoder FUN_004159a0 (profile effect i at +0x24e8 + 0x3c i: +0 speed, +4 brightness, +8
  direction (3 -> 0x2f = 1), +0x10 eight colours, +0x30 colour mask; general block):
  [0x2d] mode; 1 0x2e hi bright lo speed, 0x2f dir; 2 0x30 hi bright, 0x31-33 colour (RGBIndex
  order); 3 0x34, 0x35 count, 0x36.. colours; 4 0x4b; 5 0x4c; 6 0x4d hi, 0x4e.. colours in
  ColorfulSteadyIndex slots; 7 0x6c, 0x6d.. 2 colours; 8 0x73; 9 0x74; 10 0x75 lo speed; [0x7a]
  = LedOffVal when the mode is 0, else 0. Only the current effect's slot unless ApplyAllLed.
  The driver never reads the lighting back; sino.rs decodes the same slots. FuncFeatures +
  match_funcs: encoder and page identical (mnemonic hash) in the other verified builds but
  1e0b64f3 (M601RGBV1), whose encoder inlines both branches with the same slots.
- Names: text.xml tc_ms_led<mode> (FUN_0043db30: 0 -> tc_ms_led10, 8 -> tc_ms3_led8, 10 ->
  tc_ms2_led13, 11 -> tc_ms_led11). gen_sino_lights.py -> src/sino_lights.in (17 mice; M601RGB =
  the S101-4 combo's CDrv8948 build 66995128, below). Only Steady's one colour is edited;
  the multi-colour modes keep theirs, direction stays as read.
- CDrv8948 66995128 (M601RGB, 2026-12-15): older table at 0x622f84 (Cfg reader FUN_0046b500),
  10 effects of 14 dwords: speed, brightness, direction, check box, colour count, 8 colours; no
  mode or label. Built-in for MsFw >> 8 = 0: speed on 1 3 4 5 8 9, brightness on 2, direction on
  1, colours 2:1 3:7 6:8 7:2; LedOpt<n> = those five values then colours. Encoder FUN_00415180
  (= 86e99000's FUN_004159a0 by match_funcs): effect i is mode i + 1, the tenth is 0 (off);
  [0x7a] = LedOffVal, default 3 in this build. List FUN_00436c70: the ten effects whose LedMask
  bit is clear; names FUN_00438060: tc_ms_led<i + 1>, tc_ms3_led8 for the eighth when MsFw & 0xf
  = 3. Page FUN_00437ac0: sliders 0x3d8 (speed, 3) / 0xce8 (brightness, 4), direction buttons,
  colour buttons by count. The M601RGB's Cfg sets LedOpt6 = 0,0,0,0,5 (Colorful Steady: 5).
- BY24G (2026-12-12): same slots 0x10 further on (mode 0x3d .. 10 at 0x85), [0x90] = 0xa5, no
  0x7a. LedOpt<n> = speed, brightness, direction, ?, colour count, colours (no mode number); the
  list is text.xml tc_led_mode<n>; mode byte = place in the list + 1, the off effect 0, every
  effect's slot written each time. 987426b5 / c1111b9b (encoder FUN_0040b9a0, page
  FUN_004165c0, sliders FUN_0043d7c0 range 1..n: brightness 0x268 4 steps -> effect +8, speed
  0xb84 3 steps -> +4): all named effects, the last off. 030c3779 / ff62fb10 (FUN_0040b980, logs
  "pAdv->nCurMode=%d, gVar.nOFFIndex=%d"): LedMask, OFFIndex (-1 = last), LightUI / LightHW
  and SpeedUI / SpeedHW step tables (defaults 1-4 / 1-3), SubFw = 1: Steady's colours go to
  0x5e as a palette with the chosen one in 0x40's low nibble (not edited). M811 / M690:
  LedMask 0xff8 = Colorful Streaming, Steady, Breathing only (no off), steps 0-4. Encoders and
  page identical by mnemonic hash: c1111b9b = 987426b5, ff62fb10 = 030c3779.
