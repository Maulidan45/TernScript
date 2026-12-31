# Vercel integration target (not deployed)
User asked about Vercel on 2026-12-29. Official documentation confirms
static frontend deployment via configurable output directory, and the
beta Container Runtime can run OCI HTTP servers built from a Dockerfile.
Sources:
- https://vercel.com/docs/builds/configure-a-build
- https://vercel.com/kb/guide/docker
- https://vercel.com/docs/migrate/workloads
- https://vercel.com/changelog/bring-your-dockerfile-to-vercel-functions

TernUI/SSG + WebAssembly artifacts can use static hosting. TernWeb native
Linux server needs a stateless container adaptation with explicit operator
network grant, configured PORT, and a non-root runtime. Preserve permission
manifest, TLS trust, scoped authorization, strict per-request deadlines and
concurrency controls; do not bypass security restrictions to bind the port.
Persistent local SQLite volume semantics must not be assumed on Vercel;
use configured remote PostgreSQL/MongoDB or other supported remote DB.
Need reproducible Dockerfile + Vercel build configuration, local test of
PORT and non-root, actual authorized Vercel deployment and smoke tests.
No account or production deployment performed. Container beta pricing
and limits must be rechecked before deployment.

Local prebuilt static preview staged separately: 2 SSG pages 835/773 B,
CSS 1290 B, playground HTML 684058 B, Vercel Other/public/skip install
and build/security headers. Four exact local HTTP artifact checks and
four real Chrome page/navigation checks passed. Public Rust/TernScript
license notices included. Actual Vercel deployment not attempted.
Current TernWeb requires exact 127.0.0.1:port manifest/runtime grants;
container public listener needs deliberate secure boundary design.
