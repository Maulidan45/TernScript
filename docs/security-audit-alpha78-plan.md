# Alpha.78 – scoped application/security verification plan

Begin after alpha.77 verified local commit and authorized private main push.
Do not modify the candidate while alpha.77 regression is running. One alpha per
stage. No public deployment, customer data, paid resources, or model VPS.

Target initial deployment: Linux x86-64 native single-operator loopback
embedded Todo and separate existing TLS/scoped-user native API profile.
Untrusted local processes are outside the loopback application's trust boundary;
do not expose it publicly or behind an internet-facing reverse proxy. The UI
has no bearer/authenticated embedded mode. Windows PowerShell package and
physical ARM/macOS/mobile remain preview/unverified. Independent professional
review and 72h frozen soak must not be conflated with internal review.

1. Pin exact candidate commit, compiler/runtime/archive digests, Cargo lock
   and RustSec DB revision; scan no known advisory/informational warnings
   (offline yanked version status explicitly unverified).
2. Audit HTTP parser, admission and worker dispatcher, static asset bytes,
   Host/Origin/Sec-Fetch-Site, CSP, bounded request/body/response, TLS config,
   authentication grants/principal ownership, TernDB prepared parameters and
   private snapshot path/restore. Review compiler/effect boundaries and
   package install/signature/lock/no-overwrite behavior.
3. Native embedded adversarial test: 30 malformed/cross-origin raw framing
   inputs, 5 invalid JSON payloads, actual separate-origin Chrome fetch/POST,
   exact acknowledged database state and integrity. Historical actual .77
   initial runtime passed 74 checks; exact .78 rerun required.
4. Separate real TLS scoped-users example: actual authenticated identity,
   route permission, tenant isolation on queries and writes, credentials not
   exposed to Wasm or logs, key/manifest denial and user quota. Add a second
   scoped realistic app profile or test contract if existing examples leave
   a gap, no claim of public embedded authentication.
5. Review versioned installers: archive trust requires trusted SHA256 (not
   digital signature); path/size/symlink and no overwrite; verify actual local
   Linux operations. Windows preview review include bounded actual streaming
   bytes, reject reparse/collisions/unsafe paths, avoid claiming actual Windows
   execution until observed.
6. Record findings prioritized by impact and actual reproducibility; fix
   release-blocking confirmed deficiencies, repeat exact affected/full gates.
   Distinguish self-review and dependency advisory scan from an independent
   security audit. No vulnerability claims without evidence.
7. Actual two reference app operation checks and exact release artifact,
   backup/restore, rollback, permissions/data and post-load verification.
   Freeze only in alpha.79 after supported scope and thresholds agreed;
   representative continuous 72h from one fixed digest, full restart of
   official timer if environment interruption or code change.
