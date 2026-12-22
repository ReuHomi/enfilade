# enfilade

Space syntax for floor plans and game levels, in Rust: visibility graph analysis and axial analysis from a DXF drawing.

*Enfilade*: rooms with their doors in one line, so that one sees through all of them.

This is a port of [spacedepth](https://github.com/ReuHomi/spacedepth), which is written in Rattle with a proved core. The output is the same
([docs/PORT.md](docs/PORT.md)). **The proofs of the original do not cover this code;** it is checked by tests.

```sh
cargo build --release        # needs Rust 1.88 and a C compiler (for core-math)
target/release/enfilade plan examples/floor.dxf 0.25 10 6 cells.csv --geojson cells.geojson
target/release/enfilade axial examples/floor.dxf 10 6 lines.csv --fewest --geojson lines.geojson
cargo test --release         # the tests of the library
python3 tests/run.py         # the tests of the program, from input file to output file
```

Except for the name of the program, the commands, options and columns are those of the [original](https://github.com/ReuHomi/spacedepth#what-it-does). [docs/SPEC.md](docs/SPEC.md) defines each measure
and gives its source. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) shows the parts of the code and how to extend them.

It uses all processor cores; the result does not depend on their number.

## 한국어

DXF 평면에서 가시성 그래프 분석과 축선 분석을 하는 Rust 프로그램입니다. 앙필라드(enfilade)는 문들을 일직선으로 놓아 여러 방이 한눈에 꿰뚫려 보이게 하는
건축 기법입니다. Rattle로 만든 [spacedepth](https://github.com/ReuHomi/spacedepth)를 옮긴 것으로 출력이 같습니다. 원본의 증명은 이 코드에 적용되지 않으며,
이 코드는 테스트로 확인합니다. 사용법은 위의 명령을 보세요.

## License

Copyright 2026 ReuHomi. Licensed under the [Apache License 2.0](LICENSE).
