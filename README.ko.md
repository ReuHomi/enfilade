# enfilade

*Rust로 만든 건물 평면과 게임 레벨용 공간구문론(space syntax) 분석 도구*

enfilade는 건물 평면이나 게임 레벨의 공간 구조를 측정합니다. 다른 모든 곳에서 볼 때 각 위치가 얼마나 깊거나 얕은지, 각 위치에서 얼마나 많은 공간이 보이는지, 그리고 다른 곳까지 걸음 수·거리(m)·방향 전환 횟수 기준으로 얼마나 먼지를 계산합니다. 가시성 그래프 분석(VGA)과 축선 분석(axial analysis)을 수행하며 결과를 CSV와 GeoJSON으로 출력합니다. 게임 레벨에서는 장애물이 시선, 이동, 또는 둘 다를 막을 수 있으며, enfilade는 **보이는 곳**과 **갈 수 있는 곳**을 구분해 측정합니다.

*앙필라드(enfilade)*: 여러 방의 문을 일직선으로 배치해 한눈에 모든 방이 꿰뚫어 보이게 하는 건축 기법.

- **논문에 근거한 지표.** 각 지표는 이 프로젝트를 위해 검토한 출판 논문에서 가져왔으며, 출처는 [docs/SPEC.md](docs/SPEC.md)에 정리되어 있습니다. enfilade에서 자체적으로 추가한 몇 가지 단순 집계와 규칙은 [따로 표시](#시선과-이동)했습니다.
- **게임 엔진 비의존.** 레벨은 두 가지 단순한 JSON 형식으로 입력받습니다. 2D용 [타일과 선](#레벨-파일) 형식 또는 2D/3D용 [점과 연결](#점과-연결-모든-엔진-2d-및-3d) 형식으로, 어떤 엔진이나 스크립트에서도 쉽게 생성할 수 있습니다.
- **정확한 기하 연산.** 좌표는 정수로 표현됩니다. enfilade가 계산하는 어떤 시선 판정도 부동소수점 반올림 오차에 영향을 받지 않습니다.
- **항상 동일한 출력.** 스레드 수와 관계없이 매번 같은 결과를 냅니다.

이 프로젝트는 핵심부가 증명으로 검증된 Rattle 기반 프로젝트 [spacedepth](https://github.com/ReuHomi/spacedepth)를 Rust로 이식한 것입니다. 같은 평면에 대한 출력은 원본과 동일합니다([docs/PORT.md](docs/PORT.md)). **원본의 증명은 이 코드에 적용되지 않으며,** 이 코드는 테스트로 검증합니다.

[빠른 시작](#빠른-시작) · [명령어](#명령어) · [레벨 파일](#레벨-파일) · [점과 연결](#점과-연결-모든-엔진-2d-및-3d) · [측정 지표](#측정-지표) · [시선과 이동](#시선과-이동) ·
[데이터 타입](#데이터-타입) · [설계](#설계) · [한계](#한계) · [English](README.md)

![레벨의 한 지점에서 보이는 곳과 걸어갈 수 있는 곳](docs/level_links.svg)

*[`examples/level.json`](examples/level.json)에서 검은 점을 기준으로 본 결과입니다. 물결 무늬는 연못으로, 건너편이 보이지만 걸어서 건널 수 없습니다. 줄무늬는 커튼으로, 통과할 수 있지만 너머가 보이지 않습니다. enfilade는 레벨의 모든 점을 이 방식으로 살펴보며 시선과 이동을 모두 측정합니다.*

![가시성 그래프와 투과성 그래프의 통합도](docs/level_integration.svg)

*각 지점의 통합도입니다(어두울수록 통합도가 높음). 연못 건너편은 가장 잘 보이는 곳 중 하나이면서, 동시에 가기 어려운 곳 중 하나입니다. 커튼은 오른쪽 지도에서만 방과 홀 사이에 짧은 통로를 만듭니다.*

| 가시성 그래프 분석(VGA) | 축선 분석(Axial analysis) |
|---|---|
| ![예제 평면 각 셀의 통합도](docs/floor_vga.svg) | ![예제 평면의 최소 축선도](docs/floor_axial.svg) |

*[`examples/floor.dxf`](examples/floor.dxf): 각 셀과 최소 축선도(fewest-line map) 선들의 Integration [HH]입니다. 여기서는 밝을수록 통합도가 높습니다.*

## 빠른 시작

```sh
cargo build --release        # Rust 1.88과 C 컴파일러 필요 (core-math용)

# 게임 레벨: 레벨 파일, 출력 경로
target/release/enfilade level examples/level.json level.csv --geojson level.geojson

# 평면도: DXF 파일, 격자 간격, 열린 공간의 시작점 좌표, 출력 경로
target/release/enfilade plan examples/floor.dxf 0.25 10 6 cells.csv --geojson cells.geojson

# 축선 분석: DXF 파일, 열린 공간의 시작점 좌표, 출력 경로
target/release/enfilade axial examples/floor.dxf 10 6 lines.csv --fewest --geojson lines.geojson

# 위와 같은 시각화 그림 생성
python3 examples/level_figure.py level.csv examples/level.json integration_hh,move_integration_hh level.svg
python3 examples/svg_map.py cells.geojson examples/floor.dxf integration_hh cells.svg
```

## 명령어

| 명령어 | 입력 | 출력 행 단위 |
|---|---|---|
| `enfilade level LEVEL.json OUT.csv` | 레벨 파일(타일과 선, 또는 점과 연결) | 시작점(seed)에서 도달할 수 있는 점, 또는 파일에 적힌 모든 점 |
| `enfilade plan PLAN.dxf SPACING X Y OUT.csv` | 평면도, 격자 간격, 시작점 좌표 | 시작점이 속한 공간에 포함되는 격자 셀 |
| `enfilade axial PLAN.dxf X Y OUT.csv` | 닫힌 평면도, 시작점 좌표 | 전체 축선도(all-line map)의 선 |
| `enfilade axial-drawn MAP.dxf OUT.csv` | 직접 그린 축선도 | 도면의 선 |
| `enfilade EDGES.txt OUT.csv` | 정점 개수, 그다음 줄마다 간선 `a b` 하나씩 | 정점 |

| 옵션 | 적용 명령어 | 설명 |
|---|---|---|
| `--seed X Y` | `level` | 파일에 지정된 시작점 대신 이 좌표에서 시작 (점과 연결 형식에는 사용 불가) |
| `--sources A,B,...` | `level`, `plan`, edges | 지정한 정점들(`index` 열의 번호) 중 가장 가까운 정점까지의 단계 깊이(step depth) 추가 |
| `--metric` | `level`, `plan` | 최단 미터법 경로, 직선 거리, 점 모멘트(point moments) 추가 (`--merge`와 함께 사용 불가) |
| `--angular`, `--angular-exact` | `level`, `plan` | 최소 총 회전각 추가: 빠른 근사 방식 또는 정의대로 계산하는 정확한 방식(느림) (2D 전용, `--merge`와 함께 사용 불가) |
| `--merge LINKS.txt` | `level`, `plan` | 나란히 그려진 층간 계단처럼 셀 쌍을 병합 (`x1 y1 x2 y2` 줄 형식). 반대편 공간도 함께 분석됨 |
| `--fewest` | `axial` | 전체 축선도를 최소 축선도(fewest-line map)로 축약 |
| `--radius R` | `axial`, `axial-drawn` | 국소 지표 계산 반경 (기본값 3) |
| `--geojson OUT` | edges 제외 전체 | 셀이나 선을 측정 지표와 함께 GeoJSON으로도 저장 |

특정 정점에서 정의되지 않는 지표는 빈 셀로 출력됩니다. 종료 코드는 성공 시 `0`, 잘못된 입력 시 `2`, 기타 오류 시 `1`입니다. 모든 메시지는 표준 오류(stderr)로 출력되며 `enfilade: error: PLACE: PROBLEM` 또는 `enfilade: note: PLACE: PROBLEM` 형식을 따르고, 경우에 따라 다음 줄에 `enfilade: help: ...`가 붙습니다.

## 레벨 파일

```json
{
  "format": "enfilade-level",
  "version": 1,
  "cell_size": 1,
  "kinds": {
    "#": { "sight": "block", "movement": "block" },
    "~": { "sight": "open",  "movement": "block" },
    "%": { "sight": "block", "movement": "open" }
  },
  "rows": [
    "..%..",
    ".~~~.",
    "....."
  ],
  "barriers": [
    { "kind": "#", "points": [[1, 2], [1, 3]] }
  ],
  "seed": [0.5, 0.5]
}
```

| 키 | 설명 |
|---|---|
| `cell_size` | 타일 한 변의 길이(소수점 이하 최대 9자리). 32비트 부동소수점 변환으로 생기는 `0.10000000149` 대신 `0.1`처럼 작성하세요 |
| `kinds` | 각 장애물 종류가 무엇을 막는지 지정. `.`은 항상 열려 있으므로 별도로 적지 않아도 됩니다 |
| `rows` | 타일 배열(한 문자당 타일 하나). `r`행 `c`열 타일은 `origin + (c, r) · cell_size`에서 시작합니다. 타일 바깥은 모두 막혀 있습니다 |
| `barriers` | `points`를 지나는 선분. `"closed": true`를 지정하면 마지막 점과 첫 점을 연결합니다 |
| `seed` | 서 있을 수 있는 지점. 여기서 도달할 수 있는 모든 영역을 분석합니다 |
| `subdivide` | 타일 하나당 n × n개의 점 배치 (기본값 1: 중심에 점 하나) |
| `origin` | 첫 번째 타일의 모서리 좌표 (기본값 `[0, 0]`) |

레벨 파일에는 `rows`, `barriers`, 또는 둘 다 있어야 합니다. 형식에 없는 이름이나 중복된 키는 오류로 처리하며 임의로 추측하지 않습니다. 상세 규칙은 [docs/SPEC.md, 4.6절](docs/SPEC.md)을 참고하세요.

## 점과 연결 (모든 엔진, 2D 및 3D)

또 다른 형식은 점들과 그 사이의 연결을 직접 지정하는 방식입니다. 레벨을 아는 프로그램(자체 레이캐스트와 이동 가능 지면 정보를 가진 게임 엔진 또는 스크립트)이 연결 관계를 계산해 넘겨주면 됩니다. 그러면 enfilade는 엔진 내부를 전혀 몰라도 되며, 계단·경사로·복층 구조도 예외 처리 없이 그대로 다룰 수 있습니다.

![홀에서 경사로를 통해 상부 갤러리로 이어지는 공간의 통합도](docs/two_floors.svg)

*[`examples/two_floors.json`](examples/two_floors.json): 홀, 경사로, 그리고 홀 위의 갤러리를 분리해 그린 그림입니다. 어두울수록 통합도가 높습니다. 홀 중앙과 경사로가 가장 잘 보이는 곳이고, 경사로 입구가 가장 가기 쉬운 곳이며, 갤러리는 걸어서 가기 먼 곳입니다.*

```json
{
  "format": "enfilade-links",
  "version": 1,
  "points": [[0, 0, 0], [4, 0, 0], [4, 0, 3]],
  "sight": [[0, 1], [0, 2]],
  "movement": [[0, 1]]
}
```

| 키 | 설명 |
|---|---|
| `points` | 모든 점이 동일한 차원으로 `[x, y]` 또는 `[x, y, z]` 형식. `z`는 높이입니다. 첫 번째 점의 번호는 `0`입니다 |
| `sight` | 서로 볼 수 있는 점의 쌍 |
| `movement` | 사이에 **직선 경로**가 있는 점의 쌍(꺾지 않고 곧장 걸어갈 수 있는 경우) |

내보내기 도구는 [`examples/make_two_floors.py`](examples/make_two_floors.py)처럼 두 가지 검사만 수행하면 됩니다.

```
points = 이동 가능한 지면 위에 일정 간격으로 놓은 지점들
모든 쌍 (p, q)에 대해:
    p의 눈높이에서 q의 눈높이로 쏜 광선이 아무것에도 막히지 않으면: sight에 [p, q] 추가
    p에서 q로 직선 이동할 때 계속 이동 가능한 지면 위에 있으면:       movement에 [p, q] 추가
```

이웃한 점만이 아니라 **모든** 점의 쌍을 검사해야 합니다. 깊이 1단계는 셀 하나가 아니라 시선 1회 또는 직선 이동 1회를 뜻하기 때문입니다. 쌍의 개수는 점 개수의 제곱에 비례해 증가합니다(예: 점 5,000개면 1,250만 쌍). 상세 규칙은 [docs/SPEC.md, 4.7절](docs/SPEC.md)을 참고하세요.

## 측정 지표

정점 $v$(셀, 점, 또는 축선)에 대해 $d(v, u)$는 $v$에서 $u$로 가는 경로의 최소 간선 수이고, $R(v)$는 $v$ 자신을 포함해 $v$에서 도달할 수 있는 정점의 집합입니다.

**깊이(Depth)**: Teklenburg et al. (1993), 수식 (1)~(7); $L$은 Turner et al. (2001), p. 114

$$k = |R(v)| \qquad TD = \sum_{u \in R(v)} d(v, u) \qquad MD = \frac{TD}{k - 1} \qquad L = \frac{TD}{k}$$

$$RA = \frac{2\,(MD - 1)}{k - 2} \qquad D_k = \frac{2\left\lbrace k\left[\log_2\left(\frac{k+2}{3}\right) - 1\right] + 1\right\rbrace}{(k-1)(k-2)} \qquad
RRA = \frac{RA}{D_k} \qquad \text{Integration [HH]} = \frac{1}{RRA}$$

$RA$는 0(모든 다른 정점이 보임)에서 1($v$에서 시작하는 일직선 형태) 사이의 값을 가집니다. $D_k$는 공간 크기 $k$가 미치는 영향 대부분을 보정합니다. 통합도(Integration)가 클수록 다른 모든 곳과 가까운 위치입니다.

**국소 지표(Local measures)**: Turner et al. (2001), pp. 109–110; Turner (2004), p. 16. $N_i$는 $v_i$의 이웃 집합이고, $k_i = |N_i|$는 연결도(connectivity)입니다.

$$C_i = \frac{\lvert\lbrace (j, l) : v_j, v_l \in N_i,\ e_{jl} \in E \rbrace\rvert}{k_i (k_i - 1)} \qquad
\text{control}_i = \sum_{v_j \in N_i} \frac{1}{k_j} \qquad
\text{controllability}_i = \frac{\lvert\lbrace u : 1 \le d(v_i, u) \le 2 \rbrace\rvert}{k_i}$$

**집합 $S$로부터의 단계 깊이(Step depth)**: Turner (2004), p. 12

$$d(S, u) = \min_{s \in S} d(s, u)$$

**미터법 지표(Metric measures)**: Turner (2004), pp. 13–14, 18. $\delta(v, u)$는 간선을 따른 최단 경로의 길이입니다.

$$\text{mean shortest path} = \frac{1}{k-1} \sum_{u \ne v} \delta(v, u) \qquad
\text{first moment} = \sum_{u \in N_v} \lVert p_v - p_u \rVert \qquad \text{second moment} = \sum_{u \in N_v} \lVert p_v - p_u \rVert^2$$

**각도 지표(Angular measures)**: Turner (2000), 5절; Turner (2004), p. 26. 각도 $\theta$만큼 꺾는 비용은 $\theta / 90^\circ$이며, $A(v, u)$는 $v$에서 $u$까지의 최소 총 회전량입니다.

$$T_v = \sum_{u \ne v} A(v, u) \qquad \text{angular mean depth} = \frac{T_v}{k - 1}$$

**축선의 선택도(Choice)**: Turner (2007). $\sigma(i, x, j)$는 $i$에서 $j$로 가는 최단 경로 중 $x$를 거치는 비율입니다.

$$\text{choice}(x) = \sum_{i}\sum_{j} \sigma(i, x, j) \qquad \text{choice}_{norm}(x) = \frac{\text{choice}(x)}{(n-1)(n-2)} \qquad i \ne x \ne j$$

각 지표의 적용 조건, 축선도 작성 규칙, depthmapX와의 알려진 차이점은 [docs/SPEC.md](docs/SPEC.md)에 나와 있습니다.

## 시선과 이동

Turner et al. (2001, p. 108)은 한 공간에 대해 *가시성 그래프(visibility graph)*("보이는 곳")와 *투과성 그래프(permeability graph)*("갈 수 있는 곳")라는 두 개의 그래프를 구성합니다. $V$를 시작점에서 도달할 수 있는 점의 집합, $B_s$를 시선을 막는 장애물, $B_m$을 이동을 막는 장애물이라 하면 다음과 같습니다.

$$E_s = \lbrace \lbrace p, q \rbrace : \overline{pq} \cap b = \emptyset \ \text{ for all } b \in B_s \rbrace \qquad
E_m = \lbrace \lbrace p, q \rbrace : \overline{pq} \cap b = \emptyset \ \text{ for all } b \in B_m \rbrace$$

$E_m$의 간선은 중간에 아무것도 없는 직선 경로입니다. 장애물에 스치듯 닿기만 해도 막힌 것으로 처리하므로, 어떤 경로도 벽 모서리를 파고들며 지나가지 않습니다.

| 장애물 | 시선 | 이동 |
|---|---|---|
| 벽 | 차단 | 차단 |
| 창문, 물, 구덩이, 낮은 엄폐물 | 열림 | 차단 |
| 연기, 커튼, 키 큰 풀 | 차단 | 열림 |

| `level` 출력 열 | 기준 그래프 |
|---|---|
| `connectivity`, `mean_depth`, `integration_hh`, … | 시선, $(V, E_s)$ |
| `move_connectivity`, `move_mean_depth`, `move_integration_hh`, … | 이동, $(V, E_m)$ |
| `metric_…`, `angular_…` | 이동(걸어갈 수 있는 경로여야 함) |
| `point_first_moment`, `point_second_moment` | 시선 |

두 집계 값은 각 그래프에서 한 점의 이웃 집합 $N^s$, $N^m$을 비교합니다.

$$\text{seen not walked}_i = |N^s_i \setminus N^m_i| \qquad \text{walked not seen}_i = |N^m_i \setminus N^s_i|$$

![예제 레벨에서의 두 집계 값](docs/level_counts.svg)

**논문에 없으며 enfilade가 추가한 요소:** 위 두 집계 값과 시선만 막는 장애물은 논문에 없는 기능입니다. 여기 인용된 어떤 문헌도 이 두 집계 값이 플레이어에게 어떤 의미를 갖는지 검증하지 않았습니다.

가운데 타일만 막혀 있는 3 × 3 타일 레벨을 손으로 계산하면 다음과 같습니다.

| 가운데 타일 | 위치 | `connectivity` | `move_connectivity` | `seen_not_walked` | `walked_not_seen` |
|---|---|---|---|---|---|
| 기둥 `#` | 모서리 | 4 | 4 | 0 | 0 |
| | 변의 중앙 | 2 | 2 | 0 | 0 |
| 연못 `~` | 모서리 | 7 | 4 | 3 | 0 |
| | 변의 중앙 | 7 | 2 | 5 | 0 |
| 커튼 `%` | 모서리 | 4 | 8 | 0 | 4 |
| | 변의 중앙 | 2 | 8 | 0 | 6 |
| | 커튼 안쪽 | 0 | 8 | 0 | 8 |

## 데이터 타입

| 타입 | 크레이트 | 내용 | 불변 조건 |
|---|---|---|---|
| `Graph` | `enfilade` | 압축 희소 행(CSR) 형식의 이웃 정보: `offsets: Vec<usize>`, `targets: Vec<u32>` | 모든 대상은 유효한 정점이며, 중복 간선이나 자기 루프가 없음 |
| `VertexMeasures` | `enfilade` | `global`, `within`(`DepthMeasures`), `local`(`LocalMeasures`) | 정의되지 않는 지표는 NaN이 아니라 `None` |
| `Point`, `Point3`, `Segment` | `enfilade-plan` | 나노 단위($10^{-9}$ 단위) `i64` 좌표 | $2^{62}$ 미만이므로 모든 정확한 판정 연산이 `i128` 안에 들어감 |
| `Blocks`, `Barrier` | `enfilade-plan` | `{ sight: bool, movement: bool }`; `Blocks` 정보를 가진 선분 | |
| `Grid` | `enfilade-plan` | `origin + (i, j) · spacing` 위치의 셀 중심 | 최대 65536 × 65536 셀 |
| `VisibilityMap` | `enfilade-plan` | `points`, 그래프 `sight()`, 그래프 `movement()` | 두 그래프의 정점 `v`는 모두 `points[v]`에 대응 |
| `AllLines`, `AxialMap` | `enfilade-plan` | 전체 축선도; 축선과 그 그래프 | |
| `Level` | `enfilade-level` | 타일과 선: 장애물, 간격, 격자 원점, 시작점 | |
| `LinkedPoints` | `enfilade-level` | 점과 연결: `points`, 그래프 `sight` 및 `movement` | 같은 위치에 두 점이 겹치지 않음 |
| `LevelFile` | `enfilade-level` | 파일 형식에 따라 위 둘 중 하나 | |

```rust
use enfilade::Graph;

let graph = Graph::from_edges(4, &[0, 1, 1, 2, 2, 3])?;   // 정점 4개로 이루어진 경로
let rows = graph.analyse(&[]);                            // 정점마다 VertexMeasures 하나씩 반환
assert_eq!(rows[0].global.total_depth, 6);                // 1 + 2 + 3
assert_eq!(rows[0].global.relative_asymmetry, Some(1.0)); // 선의 끝: 가능한 최대 깊이
```

```rust
use enfilade_level::Level;

let level = Level::from_json(&std::fs::read("examples/level.json")?)?;
let map = level.map(None, &[])?;                          // 파일의 시작점 사용, 병합 링크 없음
let (seen, reached) = (map.sight().analyse(&[]), map.movement().analyse(&[]));
```

## 설계

```
enfilade-cli                 인자 처리, 파일 입출력, 표 형식 출력(CSV, GeoJSON), 메시지
   |            \
   |         enfilade-level  레벨 파일 -> 장애물, 또는 -> 그래프
   |            /
enfilade-plan                장애물/벽 -> 점과 선 -> 그래프 (2D, 정확한 정수 연산)
   |
enfilade                     그래프 -> 측정 지표 (기하 연산 없음, 파일 입출력 없음)
```

1. **엔진은 외부에 둡니다.** 어떤 크레이트도 게임 엔진에 의존하지 않으며 앞으로도 의존하지 않을 것입니다. 엔진별 내보내기 도구는 위 JSON 형식 중 하나를 출력하는 별도 프로그램이며, 새 엔진을 추가해도 이 저장소는 수정할 필요가 없습니다.
2. **공간을 그래프로 바꾼 뒤에야 측정합니다.** `enfilade` 크레이트는 평면 구조를 전혀 모릅니다. 새로운 유형의 공간(3D, 육각 격자 등)을 추가하려면 `Graph::from_links`에 넘길 "`u`에서 `v`가 보이는가" 판정 함수만 있으면 됩니다. 크레이트 문서에 3D 예제가 포함되어 있습니다.
3. **판정은 정확하게, 부동소수점은 마지막에만.** 선분이 막혔는지 여부는 정수로 판정합니다. 깊이와 개수도 정수입니다. 마지막 나눗셈과 로그 계산에만 부동소수점을 사용합니다.
4. **생성과 동시에 한 번만 검증합니다.** 잘못된 내용을 담은 `Graph`나 `Point`는 아예 생성할 수 없으므로, 이를 사용하는 코드에서는 다시 검증할 필요가 없습니다.
5. **실행 스레드와 무관하게 같은 결과를 냅니다.** 부동소수점 덧셈은 정점 순서대로 수행하며, `atan2`와 `log2`는 정확히 반올림되는 구현(`core-math`)을 사용합니다.

모듈 목록과 확장 지점은 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)에 정리되어 있습니다.

```sh
cargo test --release --workspace   # 라이브러리 테스트
python3 tests/run.py               # 입력 파일부터 출력 파일까지 프로그램 전체 테스트
```

## 한계

- **enfilade의 자체 시선·이동 계산은 2D만 지원합니다.** 3D의 경우 점과 연결 파일을 생성하는 프로그램이 계산하며, 결과의 정확도는 해당 프로그램의 판정 품질에 따릅니다.
- **모든 연결은 양방향입니다.** 뛰어내린 뒤 다시 올라올 수 없는 구간 같은 단방향 이동은 아직 지원하지 않습니다.
- **보이지만 도달할 수 없는 곳**(예: 용암 속 섬)은 타일과 선 형식 레벨의 점으로 포함되지 않으므로 어떤 열에도 집계되지 않습니다.
- **타일과 선 형식 레벨에서 캐릭터는 점으로 취급됩니다.** 따라서 점이 통과할 수 있는 틈은 모두 지나갈 수 있습니다.
- **게임 엔진용 내보내기 도구는 아직 없으며**, Tiled와 LDtk 파일도 읽지 못합니다. 계획은 [docs/design/LEVELS.md](docs/design/LEVELS.md)에 있습니다.
- **축선 분석**은 DXF 파일만 읽을 수 있으며 평면이 닫혀 있어야 합니다. 호(arc)는 직선으로 근사해 읽습니다.
- **사람이 아닌 공간을 측정합니다.** 참고 문헌들은 사람이 건물과 거리를 이용하는 방식과의 상관관계를 보고할 뿐, 플레이어가 게임 레벨을 이용하는 방식에 대해서는 다루지 않습니다.

## 참고 문헌

- Turner, A., Doxa, M., O'Sullivan, D. and Penn, A. (2001). From isovists to visibility graphs: a methodology for the analysis of architectural space.
  *Environment and Planning B*, 28(1), 103–121. [doi:10.1068/b2684](https://doi.org/10.1068/b2684)
- Teklenburg, J. A. F., Timmermans, H. J. P. and van Wagenberg, A. F. (1993). Space syntax: standardised integration measures and some simulations.
  *Environment and Planning B*, 20(3), 347–357. [doi:10.1068/b200347](https://doi.org/10.1068/b200347)
- Turner, A. (2004). *Depthmap 4 — A Researcher's Handbook*. UCL, London. [UCL Discovery](https://discovery.ucl.ac.uk/id/eprint/2651/)
- Turner, A. (2000). Angular analysis: a method for the quantification of space. CASA Working Paper 23, UCL, London.
- Turner, A., Penn, A. and Hillier, B. (2005). An algorithmic definition of the axial map. *Environment and Planning B*, 32(3), 425–444.
  [doi:10.1068/b31097](https://doi.org/10.1068/b31097)
- Turner, A. (2007). From axial to road-centre lines: a new representation for space syntax and a new model of route choice for transport network analysis.
  *Environment and Planning B*, 34(3), 539–555. [doi:10.1068/b32067](https://doi.org/10.1068/b32067)

$RA$, $RRA$, $D_k$는 Hillier와 Hanson (1984) 및 Krüger (1989)에서 유래했으며, 여기서는 Teklenburg et al.을 통해 인용했습니다.

## 라이선스

Copyright 2026 ReuHomi. [Apache License 2.0](LICENSE)에 따라 배포됩니다.
