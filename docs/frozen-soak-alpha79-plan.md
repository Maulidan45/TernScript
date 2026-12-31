# Alpha.79 frozen representative 72h soak (plan, not started)

Start only after alpha.78 scoped security review/real-app regression and
alpha.79 exact candidate is built, verified, committed and backed up. No source
changes during the official window. No paid infrastructure or Akalira VPS.
Linux x86-64 native single-operator loopback reference profile; existing public
multi-tenant/native mobile limitations remain. Do not claim universal 1.0.

## Preflight and freeze
- Exact candidate Git commit, complete artifact SHA256, native embedded Todo
  executable SHA256 (compact fullstack profile), source/contract/manifest and
  trusted compiler/runtime SHA256. Build the executable BEFORE timer starts
  from candidate fixture; explicit loopback port and connection cap 10,000.
- Separate private synthetic TernDB store, owner-only path, no operator data.
  Select worker count 4 and bounded 4-8 clients, ~16 read burst per cycle,
  a validated write and transition per cycle, exact expected eight slots.
  Controlled restarts before 9,000 accepted requests or fixed cap, verify all
  acknowledged state after each restart. No public listening or external calls.
- Capture candidate digest/config seed, exact thresholds before start. Pass:
  full 72h monotonic elapsed plus wall clock continuity, zero unexpected
  errors/responses/deadlines, no uncontrolled resource growth or OOM,
  every restart correct, unchanged binary/config/hash, exact SQLite integrity
  and final acknowledged rows; expected rejections separate from errors.
  Establish RSS/disk bounds from alpha.77/78 rehearsal (e.g. RSS under 32 MiB,
  store under 4 MiB format cap, sample log bounded; justify applicable).
  Avoid claiming million simultaneous connections; record cumulative correct
  request count and measured workload/admission.

## Durable monitoring
- Unique run ID, immutable candidate SHA, UTC start, monotonic/boot-time clock,
  system boot ID, heartbeat and per-interval timing every <=60 seconds.
  Record elapsed, process alive, counts, errors, latest exact snapshot/check,
  sampled peak RSS/CPU/disk, latency percentiles/restart count and gap maximum.
  Detect unplanned scheduler/host gap or suspend via wall/monotonic/boottime
  divergence and cycle heartbeat; do not count interruption as continuous.
- Use isolated persistent cloud computer only if it can retain running process
  while user device closes. Schedule monitor wakes with exact saved run ID,
  report path and candidate digest, run checks even when user is offline.
  Upload periodic compact evidence/checkpoints to Library; never replace old
  run evidence with a new run. A missing process/report, changed boot ID,
  unexpectedly stale heartbeat or unexplained gap fails/interruption; start
  a new 72-hour official window from verified same/fixed candidate, no partial
  elapsed credit. Controlled server restarts are not host/harness resets.
- User asked real-time updates: Activity reflects latest actual result;
  communicate start, significant milestones, any errors/interruption and
  verified completion, not pretend completion or excessive unchanged alerts.
  User may request an exact progress check any time. Report actual expected
  finish time only for confirmed live uninterrupted window.
- Final check: exact run ID and candidate hashes, continuous elapsed at least
  259,200 seconds, zero errors, final SQLite integrity and acknowledged data,
  durable final logs and summary. No code change to turn a failed result into
  pass. Independent audit/physical OS/public multi-user deployment still
  distinct from this narrow initial support scope.
