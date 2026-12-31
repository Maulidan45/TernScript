# Beta.5 fixed-candidate stress and stability gate

The requested one-hour local high-load run is exactly 3,600 elapsed seconds of
32 clients and four native workers. The workload writes and reads synthetic
Todo records using a private SQLite store and loopback-only native server,
with controlled graceful restarts before the bounded connection budget and
at most every 300 seconds. Real request counts, error counts, p50/p95/p99,
peak backend RSS, store size, monotonic time/boot-clock continuity and final
SQLite integrity and exact records are required. Minimum 100,000 requests;
any unexpected error or interruption invalidates the run. Source, fixture,
compiler/runtime/executable, runner and freeze manifest are pinned. The 1h
mode is not the previously cancelled official 72h soak, not proof of millions
of simultaneous connections, and not production certification.

For stress-hour only, an authorized GitHub commit source ZIP can be used in
place of a clean Git checkout. Verify the full commit, official tree SHA,
trusted ZIP SHA256, regular file modes and all Git blob bytes independently;
reject additions/removals/tampering/links. Extract to a new directory, compile
with a separate CARGO_TARGET_DIR, re-check tree and prepare with the three
explicit archive/tree/digest arguments. The official 72h mode still requires
an exact clean Git checkout and exact 259,200-second duration. The snapshot
verification records byte provenance, not a Git signature or external audit.

The candidate must pass the full exact Linux/Windows/Docker and advisory
checks. The Docker notes reference test includes a bounded 600-read workload
with 12 clients outside the service cgroup, exact read results and whole
container peak/current memory if supported by the runner. Cgroup accounting
includes gateway, native backend, SQLite, filesystem cache and measurement
subprocess; backend RSS alone is not a hosting requirement. The test retains
private volume restart durability. Railway platform itself is not tested.
Do not claim 1.0 based solely on a beta number or one successful stress run.
