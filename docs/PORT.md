# The port from Rattle

This document uses ASD-STE100 Simplified Technical English where possible.

enfilade is a port of [spacedepth](https://github.com/ReuHomi/spacedepth) v0.5.1 (commit `c25df83`), which is written in Rattle.
The aim: the same input files give the same output files, the same exit status, and notes for the same things.
Only the name is different: the program is `enfilade`, and its messages start with `enfilade:`.
The work had two stages.

## Stage 1: the same code (commit `357983c`)

| Change | Reason |
|---|---|
| The contracts are comments and `debug_assert!`s | Rust does not prove them |
| Functions that have conditions are private | in Rattle the compiler checks each call |
| `overflow-checks = true` in the release profile | Rattle proves that nothing overflows; Rust would wrap silently |
| `atan2` and `log2` come from the crate `core-math` | they are correctly rounded, so each platform gives the same bytes |
| No constant needs a 64-bit `usize` | 32-bit targets |

The expected files in `tests/expected` come from the Rattle program. The output was the same, byte for byte, on the tests, on 19 larger runs
(up to 4332 cells and 1874 axial lines; all modes) and on 52 runs with small and faulty plans. The plans of the larger runs are not in this repository
because of their licence.

**atan2.** The Rattle program v0.5.1 uses a function `atan2` that is not always correctly rounded. In the fast angular method, another last bit can choose
another, equally valid, path; on the example plan 4 values differ, by at most 1.4 × 10⁻⁵ (relative). For the comparison, the Rattle program was
built with its functions `atan2_nearest` and `log2_nearest`. All other output is the same with both.

## Stage 2: a structure to extend

The code was written again in modules ([ARCHITECTURE.md](ARCHITECTURE.md)), with faster algorithms and several threads. It was compared with the program of
stage 1: the tests, the 19 larger runs, and more than 10 000 runs on random plans and edge lists, a part of them faulty. The CSV and GeoJSON
files, the messages and the exit status were the same in all of them.

These differences remain, all for faulty or unusual input:

1. The arguments are checked before the files are read. With more than one fault, the message (and so the exit status) can be about another one.
2. A number between 0 and about 10⁻⁴⁵ in a DXF file is read as 0. The original refused some of these.
3. A merge link can go to a space that the seed does not reach ([SPEC.md](SPEC.md), section 4.2, rule 6). The original gives an error.
4. With `--metric`, a path of 18446744073 units or more is an error. The original gives a value that is too small.
5. With `--angular`, a note tells that two linked points are too far apart (9007199 units or more). The original leaves the columns empty without a note.
6. The words of the messages are different ([ARCHITECTURE.md](ARCHITECTURE.md), "Messages"), and there is a note before a grid of more than 50000 cells.

Time (4 processor cores, one run each):

| Run | Stage 1 | Stage 2 |
|---|---|---|
| gallery.dxf, `plan`, grid 0.04 (4332 cells) | 5.5 s | 0.55 s (1.9 s on one core) |
| gallery.dxf, `axial` (1874 lines) | 3.3 s | 0.67 s |
| 2308 walls, `plan` | 42.6 s | 3.0 s |
| floor.dxf, `--angular-exact`, grid 0.5 | 80 s | 10.5 s |
| a path of 4000 vertices | 16.5 s | 0.05 s |

## What is not checked

- The proofs of the original do not cover this code.
- 32-bit targets: the Rust code compiles, but the program was not built or run there. The program was run only on x86-64 Linux.
- The Rattle program, not this one, was compared with depthmapX 0.10.0 ([SPEC.md](SPEC.md), notes).
