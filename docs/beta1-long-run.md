# Beta.1 long-lived route-table service preview

The previous alpha.81 local stress passed 6,520,809 synthetic requests in
3,600.1 seconds with zero errors and exact SQLite state, but recycled the
process 719 times. This is not uninterrupted process-lifetime evidence.

Beta.1 extends only typed route-table listeners (including authenticated
routes and the embedded loopback app). Existing budgets of 1–10,000
connections and 30-second idle shutdown remain unchanged. A source must
explicitly select a finite budget between 10,001 and 500,000,000, and the
operator must set both `TERN_HTTP_LONG_RUN=1` and `TERN_HTTP_GRACEFUL=1`.
The extended profile has a fixed one-hour idle limit. The operator still
needs the existing exact listen and optional bearer/database grants. Per
request deadlines, validation, queue bounds, worker limits and authentication
are unchanged. This is not unbounded or public traffic certification.

Example:
```
use std.http
fn double(id:Int)->Int=id*2
print(http.serve_routes(8130,1000000,"GET","/double",double))
```
For an explicitly granted local test:
```sh
TERN_ALLOW_LISTEN=127.0.0.1:8130 TERN_HTTP_GRACEFUL=1 TERN_HTTP_LONG_RUN=1 ./app
```
For a local Docker/Railway/Vercel export with an explicitly larger source
budget, set `TERN_DEPLOY_LONG_RUN=1` on the gateway, in addition to existing
auth/configuration. The gateway passes only the exact extension grant to
the native child; the child's finite source budget remains authoritative.
The export itself does not publish anywhere. Platform hosting limitations
remain unchanged; no live deployment or new account changes are implied.

Linux/Windows installers accept exact alpha or beta version identifiers and
continue to verify the entire package digest, exact manifest and actual CLI
version before atomic no-overwrite publication. Windows core is still not
full Windows runtime parity.

## Evidence (latest 500-million configuration candidate)

* 260 Rust tests pass, zero failed, one ignored; fmt, Clippy pass.
* 20,023 real integration checks: serial and parallel each serve an exact
  10,005 connections before normal cap exit, 500,000,000 configuration starts,
  500,000,001 fails closed, and 31-second idle and scoped shutdown pass.
* Native synthetic Todo + SQLite benchmark: 60.071 s, 107,076 exact HTTP
  responses on 32 clients and four transport workers, same process ID and start
  ticks throughout, zero errors or restarts, peak RSS 3,297,280 bytes, final SQLite
  integrity and exact expected rows pass. Native binary SHA-256
  91019a74149212f3b041aa9e46e4c96c9d84bc0e539338b20089f17b6c7488e5.
  This demonstrates >10,000 lifetime connections but not 500m load, indefinite
  process stability, public traffic, or 500m concurrent clients.
* Local Vercel/Railway/Docker exports passed real native HTTP, auth, Wasm
  artifacts, SQLite restart persistence and invalid settings. Browser and live
  hosting not tested on beta.1.
* Existing `dist/ternscript-windows-x86_64-preview.exe` and
  `dist/ternscript-linux-arm64-preview` are historical alpha.79 binaries.
  They and the old cross-linked sample binaries are not beta.1 downloads.
  Packaging refuses to label them beta.1. Actual Windows CI must rebuild
  and test the beta core installer; Windows full native web and ARM hardware
  remain unverified.

* Final Linux core and compact fullstack selective packages verified in
  isolated directories without Rust/Cargo on PATH; native and Wasm builds
  pass. Core 1,685,098 bytes and compact fullstack 5,524,817 bytes. 25 actual
  installation/upgrade/corrupt archive denial checks and 99 source Todo
  CRUD/dashboard/persistence/Wasm checks pass. Historical Windows/ARM
  package generation correctly refuses stale preview executables.
