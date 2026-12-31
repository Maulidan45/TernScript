# Alpha.65 compact runtime measurement

Patched SQLite and Rust 1.89 increase the default reference database app size
by 72,768 bytes (+3.057%) over the historical 2,380,400-byte baseline.
Keeping that vulnerable dependency version is not an acceptable optimization.

| App | Default speed archive | Fresh compact archive | Reduction | Verification |
| --- | ---: | ---: | ---: | --- |
| TernDB memory | 2,453,168 B | 1,442,352 B | 41.20% | Native stdout 60 / 1 |
| Todo server | 4,030,128 B | 2,523,696 B | 37.38% | Native binary linked; not an independent compact runtime soak |

Both compact static archives were rebuilt with Rust 1.89 and the patched
lockfile using `CARGO_PROFILE_COMPACT_PANIC=abort cargo build --profile compact
--locked --offline -p tern-db -p tern-full`. Generated application build used
`--profile size` with explicit `TERN_DB_LIB` or `TERN_FULL_LIB` absolute archive
path. The default speed-oriented runtime is not replaced. These are local
executable measurements, not total installed closure, RAM or throughput claims.
Historical footprint guard failure remains visible in the report; a documented
new security baseline retains 1% future default growth and the actual compact
reference fits the historical budget.
