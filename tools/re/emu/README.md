# Running the vendor's own code

The protocols in `src/` were read out of the Windows drivers with Ghidra. That says what a
function does as far as a reading of it goes; it does not say the reading is right. These
scripts run the function itself, under [unicorn](https://www.unicorn-engine.org/), and compare
what it writes with what Dragonize writes, over every input that matters.

Nothing here needs Windows, the driver installed, or the device.

## Setting up

```sh
python3 -m venv ~/.cache/dragonize-re/venv
~/.cache/dragonize-re/venv/bin/pip install unicorn capstone pefile
```

The drivers are the packages `tools/re/fleet/fetch_all.py` downloads. Treat them as untrusted:
run the scripts from this directory with `python -I`, and pass the driver's path as an argument.

## What is here

- `pe_emu.py` maps a 32-bit PE at its image base and calls one function in it. Imports are not
  resolved; a call into an unmapped page stops with its address, and `stub` covers a function
  pointer the code calls through.
- `k2h.py DIR DRIVER.exe OUT.json` runs both `keyinfo_to_hardware_code` of OemDrv build
  de7646c7 -- CDev916KB's (`FUN_004872f0`), whose output is what the registry holds, and
  CDevG5KB's (`FUN_0048b7c0`), whose output is what an `Fw=24` keyboard holds -- over 67636 key
  bindings: every major/minor, every modifier byte with every virtual key, two-key combos, and
  the parameterised kinds.
- `k2h_fixture.py K2H.json src/g5_driver_keys.in` turns that into the table `g5.rs` is tested
  against, asserting on the way that the plain keys follow one formula for all 256 modifier
  bytes.
- `g5_macro.py DIR DRIVER.exe SEED COUNT` runs the macro serializer (`FUN_0048be50`) on random
  macros and compares each with a model of it, byte for byte.
- `g5_macro_fixture.py DIR DRIVER.exe src/g5_driver_macros.in` writes the driver's virtual-key
  table and 400 random macros with the record the serializer made of each, which
  `g5::the_records_are_the_drivers_own` makes again in Rust.

- `compx_macro_fixture.py DIR HIDUsb.dll src/compx_driver_macros.in` runs MacroKeyToBuffer,
  which HIDUsb.dll (the CompX mice's driver library) exports, on 300 random macros and keeps
  what it made, which `compx::the_macros_are_the_drivers_own` makes again in Rust. `memcpy` is
  the one import it calls; `Emu.memcpy` does its work (`stub(..., fn=...)`).

- `sino_macro_fixture.py DIR OemDrv.exe src/sino_driver_macros.in` runs the macro serializer
  of the Sinowealth mice's OemDrv (7875e77b, CDev8948 vtable slot 5 = FUN_00414810) on 400
  random macro objects, with the driver's VK -> HID table, held by
  `sino::the_records_are_the_drivers_own`.

- `xy_macro_fixture.py DIR DeviceDriver.exe src/xy_driver_macros.in` runs the xyui mouse
  driver's event codecs over their whole range: FUN_00421200 (release bit + delay byte) over
  -20..=33000 ms and FUN_0044fba0 (virtual key -> HID usage) over 0..0x300, held by
  `xy::delays_are_the_drivers_own`.

## What it found

- A mouse button put on a key of a CDevG5KB keyboard went out in the registry's own shape,
  `07 00 00 f0`, where the driver writes `01 01 01 00`. Kind 7 in that block is a Fn-layer
  function, so the key would have done something else entirely.
- The eleven media keys whose usage needs two bytes (media player 0x183, mail, calculator, the
  web keys) were refused on those keyboards, and read back from one as the wrong key, because
  the high byte was dropped.
- The macro wire format had been written down with ordinary keys as kind 1. They are kind 0;
  kind 1 is the modifiers alone, 2 the mouse buttons. 9300 random macros now agree with the
  driver byte for byte.
- With the format proved, keys of a CDevG5KB keyboard on its cable can be bound to macros:
  `g5::macro_record` is the driver's serializer, `g5::macro_block` its block assembler
  (FUN_0048c220: directory of `u16 addr, u16 size`, buffer ids in the order the keys come up),
  and the key entry `03 mode count id-1` is its `keyinfo_to_hardware_code` (mode 1 = count
  times, 2 = until released, 4 = until any key).
- The driver offers twenty media functions on these keyboards, where the window offered eleven.
- CompX mice (58 entries) can be given macros. Button k plays the macro at 0x300 + 0x180 * k
  (`06 k cycles`, KC_MacroKey of the .NET driver; cycles 1-250, 253 until pressed again, 254
  while held, 255 until any key), in the bytes MacroKeyToBuffer makes, now held to it.
- Sinowealth mice (OemDrv CDev8948) can be given macros: a buffer each, numbered by first
  appearance over the modes' keys, sent before the matrices; the key holds `70 id mode loops`.
- xyui mice can be given macros: one 0x8a-byte block a key, sent as f0..f5; the delay byte
  steps 10 ms to 310, 50 ms to 1550, 100 ms to 3100 with the same unit bits as the 50 ms
  steps (the driver cannot tell those apart), 1 s to 31 s.
