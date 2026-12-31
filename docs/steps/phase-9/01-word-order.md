# Phase 9 / 01 — The order of the words

**Goal:** Many meters and inverters send a 32-bit value low word first. Today it is read as high word first
and a wrong number looks like a right one. The plant says which order a device has.

**To do**
- One word after a 32-bit TYPE, with the letters that manuals use: `order cdab` (words swapped),
  `badc` (bytes swapped), `dcba` (both); without it `abcd`, as before. Refused at a type of 16 bits and at bits.
- `ValueType` stays; `Source` gets the order; `encode` and `decode` in `stationowl-modbus` take it.
- The simulator serves each value in the order of its row; diff, print, lists, card, LANGUAGE.md follow.
- Examples stay as they are, except one that gets a device with `cdab`.

**Done when:** check.sh is clean and golden files of unchanged plants are identical; every type in every order
makes the round trip; `scripts/modbus-test.py` reads all four orders from pymodbus; push.

**Out of scope:** values of 64 bits (02); guessing the order.
