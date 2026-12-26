# Movement storage and settlement

A plan owns exclusive access to the board until commit or drop. A stationary plan yields no moves. A single mover uses its slot directly, an attached group visits its bit mask in ascending slot order, and an overlay compares staged rows in board order. A discarded plan leaves the live world unchanged.

Each changed slot produces one origin, destination and pre-move occupancy. Capture occupancy before changing any rows. Mark resting units, publish the rows, settle departures, refresh ongoing effects, then process movement callbacks. Only consumers that request arrival hooks retain the historical unit rows. A suspended depth choice inserts new arrivals at the cursor before untouched arrivals. Already visited rows remain available for stop processing.

Keeping three entries inline accommodates the carrier and two passengers in the fixture. Larger batches use heap storage. A fixed array reserved forty snapshots even for empty continuations. Reducing a snapshot to an ID would lose pre-move information when a callback changes or removes that unit.

## Reproduction

Run both ignored tests in isolation on the same machine. Use the same release options for comparisons. The relocation baseline is commit `a4628d8` and the revised layout is `f2ebc22`.

```sh
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_DEBUG=0 \
  cargo test --locked --release --lib profile -- --ignored --nocapture --test-threads=1
```

Each sample averages 100 operations. The table gives p50 and p95 across 101 samples in nanoseconds per forced move, including planning and settlement. The carrier alternates between two sites. Cargo includes two nested passengers and an artifact. The five-unit board includes both avatars. These are synthetic cases on arm64 with rustc 1.97.1.

| Units | Cargo | Baseline p50 / p95 | Revised p50 / p95 |
| --- | --- | --- | --- |
| 5 | No | 363 / 445 | 263 / 267 |
| 5 | Yes | 702 / 777 | 567 / 577 |
| 16 | No | 530 / 584 | 468 / 493 |
| 16 | Yes | 1554 / 1742 | 1497 / 1887 |
| 40 | No | 971 / 1152 | 883 / 1028 |
| 40 | Yes | 4949 / 5258 | 4774 / 4924 |

The inline movement batch shrank from 6,088 to 480 bytes and the continuation from 6,464 to 856 bytes. The unit grew from 148 to 152 bytes with encapsulated sleep state. The 16-unit cargo case had a higher p95 in this run. Repeat measurements on an idle host before drawing conclusions about tail latency.

For future changes keep these fixtures allocation-free for the movement buffer up to three rows and the continuation below 1 KiB on this target. Investigate repeatable p95 increases above 10%. Require parity for ordered cargo, dropped plans, interrupted attacks, damage, and nested depth decisions. The clone probe reports live row bytes and whether the movement buffer spills. It excludes game setup and does not count unrelated engine allocations.
