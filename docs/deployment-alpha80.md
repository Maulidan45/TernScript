# Alpha.80: deployment preview

This is a constrained Linux x86-64 deployment export, not an official
hosting-provider runtime or production certification. The existing native
loopback HTTP ABI and permission system stay unchanged. An optional Node HTTP
gateway routes provider ingress to one native TernScript process; TernScript
application logic is not transpiled or interpreted by Node. Frontend code built
by TernScript is WebAssembly. Node serves the selected assets and handles
bounded HTTP forwarding.

## Try the app
Use a trusted Linux x86-64 development machine with the existing LLVM 19
compiler prerequisites and TernScript's runtime archives.

    ternscript deploy examples/deploy_preview --target vercel -o demo-vercel
    ternscript deploy examples/deploy_preview --target railway -o demo-railway
    ternscript deploy examples/deploy_preview --target docker -o demo-docker

Each output directory is a self-contained deployment context with a native
ELF executable, optional Wasm UI, JSON route contract, launcher and Dockerfile.
No LLVM or Rust toolchain is installed in the deployed container. It uses
Debian trixie + Node + certificate/curl runtime libraries. The CLI exports
files locally; it does not log in to hosting providers or submit a deployment.
It refuses existing output directories.

Prerequisites for the generated context: set a unique 64 lowercase hex
operator bearer through the platform secret configuration (generate it with
`openssl rand -hex 32`; do not paste into source, chat, Git or logs), and
set `TERN_DEPLOY_TLS_TERMINATED=1` only when the container is behind trusted
HTTPS termination. Never expose a plaintext container endpoint publicly.
The gateway reads `PORT`, default 80 on Vercel or 8080 otherwise, validates
the value and refuses backend-port collisions. Direct local execution of
`node gateway.mjs` uses loopback by default. Health probes use /healthz
(no information about the private API or database beyond readiness).
All API requests are under /api + the original contract path and require a
single bearer header; only typed authenticated routes are exported.
A request to /api/double/21 returns 42 for the synthetic fixture.

### Vercel
Import a private repository containing the **generated** deployment directory
as project root. Choose Container preset if not auto-detected. The runtime
is beta; set PORT=80 (or configure a different port consistently) and the
two secrets/config settings described above. Use Preview deployment, not a
production hostname. Vercel may reclaim or scale instances down, so the
adapter rejects SQLite stores for Vercel and does not rely on local state.
The gateway terminates if its native backend exits so the platform can replace
an instance. The existing native per-instance connection quota remains.

Official docs: https://vercel.com/docs/functions/runtimes/container

### Railway / Docker
Import the generated directory with Dockerfile build, or build from that
context with ordinary Docker. Railway's PORT is injected at runtime. The
optional private SQLite database uses an explicit mounted persistent directory
whose owner is the container user (UID 10001), mode 0700, with the absolute
path configured as TERN_DEPLOY_STORE_DIR. No local store is silently created.
Single-operator persistent data is not a horizontally replicated database.
Configure persistent storage and TLS outside the app. A public URL must not
bypass the HTTPS ingress.

For the SQLite demonstration:
    ternscript deploy examples/deploy_notes --target railway -o demo-notes

The Firestore cloud connector supports explicitly granted, read-only authenticated HTTP using nonfatal `db.firestore_cloud_try_get_int` (Result<Int,Int> error 1 missing, 2 unavailable). Write/delete in HTTP callbacks remain denied. It requires a
runtime-only TERN_DEPLOY_FIRESTORE_TOKEN held in a private mode 0600 file
and exact project/auth and cloud HTTP read grants. A real cloud token, project,
expiration and renewal policy remain operator responsibilities. PostgreSQL,
MongoDB and other connectors are deliberately rejected by this preview
rather than loosening their existing permission boundaries. A generic
DATABASE_URL adapter is not implemented.

### Scope and tests
- UI files are a fixed allowlist; no arbitrary project tree, Git history,
  environment files, private key file or source code is exported.
- Routes are an exact method/prefix + bounded numeric ID contract, no proxy
  target from an incoming request, no external redirect, and request/response
  sizes bounded. Gateway does not synthesize credentials for application calls.
- Native backend remains loopback; secrets are runtime-only and not included
  in the exported contract. It is a single shared operator bearer, not user
  login/session/multi-tenant auth.
- Test with `python3 tests/test_deploy_alpha80.py` using the compiled CLI,
  runtime libraries, Node, and Chromium/Playwright. The browser test needs
  actual Chromium execution and may be explicitly skipped using
  TERN_DEPLOY_SKIP_BROWSER=1; a skip is not a pass.
- Verified on an isolated Vercel Hobby project on 30 Dec 2026: Production native/Wasm demo and protected Preview compiled from source in a multi-stage Docker build (26s). Public Production health, Wasm byte identity, bearer success/rejection, bounded request paths, real Chromium UI 0→2; protected Preview cloud-build health, exact Wasm, API authenticated 42 and unauthorized 401. Automation bypass created for testing was removed; Preview redirected unauthenticated users to Vercel login. No actual Railway external hosting yet. A subsequent separately authorized Firebase Spark Jakarta and Vercel Hobby Preview test on 30 Dec 2026 validated a real Firebase ID-token read: authenticated score 42, missing-document and denied-path nonfatal results, bearer rejection, and 7 real Firestore HTTPS control checks. All 16 checks passed; temporary identities and access were removed and rules restored to deny-all. No live write or IAM-OAuth claim.
- For a source-based starter, run `python3 scripts/package_deploy_starter.py --toolchain PATH_TO_VERIFIED_DEVELOPER_ZIP --sha256 TRUSTED_COMPLETE_SHA256 --output NEW_STARTER_ZIP`. The multi-stage Dockerfile builds app source in the cloud and omits compiler from runtime. Verified a separate source-based starter connected to an isolated Vercel demo project. A Git push automatically triggered a Preview that cloned the exact commit, built native/Wasm in 26s, and real browser verified the Wasm counter and API 401. No manual compiler install on developer machine.
- Alpha.79 soak was cancelled at user request, not passed. Do not claim 1.0.
