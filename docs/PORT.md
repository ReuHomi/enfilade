# The port from Rattle

This document uses ASD-STE100 Simplified Technical English where possible.

This program is a port of [spacedepth](https://github.com/ReuHomi/spacedepth) v0.5.1 (commit `c25df83`), which is written in Rattle.
The aim: the same input files give the same output files, the same notes and the same exit status.

## What changed in the code

| Change | Reason |
|---|---|
| The contracts are comments ("Requires", "Ensures"), and `debug_assert!`s where they are cheap | Rust does not prove them |
| Functions that have conditions are private; other code uses `Graph` | in Rattle the compiler checks each call |
| `overflow-checks = true` in the release profile | Rattle proves that nothing overflows; Rust would wrap silently |
| `atan2` and `log2` come from the crate `core-math` | they are correctly rounded, so each platform gives the same bytes |
| No constant needs a 64-bit `usize` | 32-bit targets |

## atan2

The Rattle program v0.5.1 uses a function `atan2` that is not always correctly rounded. In the fast angular method, another last bit can choose
another, equally valid, path; on the example plan 4 values differ, by at most 1.4 × 10⁻⁵ (relative). For the comparison, the Rattle program was
built with its functions `atan2_nearest` and `log2_nearest`. All other output is the same with both.

## How the port was checked (2026-12-22)

The files in `tests/expected` come from the Rattle program, not from this one. The output of this program was the same, byte for byte, on:

- the plans in `tests/` and `examples/`;
- 19 larger runs (up to 4332 cells and 1874 axial lines; all modes), with plans that are not in this repository because of their licence;
- 52 runs on small plans, faulty ones included, with their messages and exit status.

The Rattle program was itself compared with depthmapX 0.10.0 ([SPEC.md](SPEC.md), notes).
