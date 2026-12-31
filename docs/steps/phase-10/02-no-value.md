# Phase 10 / 02 — A number that means "no value"

**Goal:** A sensor that is not connected is not shown as -3276.8 C and `good`.

**To do**
- A word in a source row for the raw number that means "no value" (`absent 0x8000`), for Modbus and MQTT; the
  number is what stands in the registers, before scale and offset, in the type of the row.
- The value then has the quality `bad`, raises no limit alarm, and trends have a gap, as for any `bad` value.
- NaN already counts as no value; say so. `read --raw` points at the usual ones (8000h, FFFFh, 80000000h).
- `review`: a value that can come out far outside its range because of such a number is not found; decide whether to. (Decided: no, D-109.)
- Card, language page, guide 8, golden tests; the meter without its sensor in `device-test.py`.

**Done when:** the meter as delivered shows no wrong value as `good`; mistakes made on purpose are found; push.
