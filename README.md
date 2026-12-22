# spacedepth-rs

Space syntax analysis from a floor plan (DXF): visibility graph analysis and axial analysis, in Rust.
The name is provisional.

This is a port of [spacedepth](https://github.com/ReuHomi/spacedepth), which is written in Rattle with a proved core. The output is the same
([docs/PORT.md](docs/PORT.md)). **The proofs of the original do not cover this code;** it is checked by tests.

```sh
cargo build --release        # needs Rust 1.85 and a C compiler (for core-math)
target/release/spacedepth_cli plan examples/floor.dxf 0.25 10 6 cells.csv --geojson cells.geojson
target/release/spacedepth_cli axial examples/floor.dxf 10 6 lines.csv --fewest --geojson lines.geojson
python3 tests/run.py         # the tests
```

The commands, options and columns are those of the [original](https://github.com/ReuHomi/spacedepth#what-it-does). [docs/SPEC.md](docs/SPEC.md) defines each measure
and gives its source.

## License

Copyright 2026 ReuHomi. Licensed under the [Apache License 2.0](LICENSE).
