# Alpha.50 planning: safe HTTP integration for optional document DB

Not implemented in alpha.49. Existing SQLite full-stack example remains
verified; optional remote/document drivers currently standalone only.

1. Start with Firestore **local demo emulator** in an actual native TernWeb
   authenticated loopback API, not live cloud IAM or unauthenticated
   public handlers. Local emulator is admin-bypass test data only.
   Runtime HTTP typed.rs has a serial dispatcher on original serving
   thread even when transport workers parallelize connections. Therefore
   existing thread-local singleton initialized before listener can be
   used safely by serial handlers; don't blindly make all clients Send.
2. Do not expose existing fail-stop DB operations inside user-controlled
   HTTP handlers: a missing document or transport timeout must not kill
   the server. Introduce specific nonfatal narrow read/conditional write
   wrappers, typed Result or Option plus error code, with actual
   compiler IR/ABI validation and bounded failure handling. E.g. C ABI
   status + out Int; compiler constructs a TernScript Result<Int,Int>
   using the existing aggregate representation. Open/config grant failure
   at startup may remain fail-stop. Existing driver watchdog currently
   kills standalone process (Mongo), so do not enable Mongo callbacks
   until bounded nonfatal transport/error behavior is independently verified.
3. Effects/manifest: mark unsafe fail-stop/open callback reachability
   through functions (existing effects Report tracks http_handlers).
   Keep fail-stop operation calls out of handlers and require explicit
   grant for authenticated loopback document-driver API. Avoid simply
   allowing every mixed runtime. Verify all listeners in a mixed program
   meet chosen policy, not merely the presence of one auth effect.
   Native linking can select HTTP/full runtime archive plus only the
   requested Firestore archive; existing CLI currently picks just one.
   Check symbol resolution, no other DB dependency included.
4. Frontend: existing dev rejects auth/TLS operator listeners and
   contract-client.mjs refuses authenticated endpoint metadata, rightly
   preventing operator bearer token exposure. Don't put database/admin/
   operator keys in frontend/Wasm or weaken the policy. An explicitly
   scoped local demo or a same-origin server-side gateway with proper
   user identity and CSRF/authorization is needed for interactive UI.
   A secure loopback authenticated API test is useful progress even
   if frontend gateway is not yet complete. SQLite full-stack remains
   available. Keep actual cloud service/Firestore IAM remote callbacks
   out until per-user auth and safe configuration designed and verified.
5. Actual tests: real isolated emulator and actual native HTTP API,
   wrong/no auth denied before DB work, missing/invalid/timeout DB
   operation returns bounded error not process death, subsequent good
   request succeeds, expected-value conflict + write/delete grant denial,
   no authorization tokens to browser, worker serial callback behavior,
   source/dist native/real Chrome when actual gateway available. Compare
   optional app sizes and keep unrelated runtimes unchanged. No real
   Google project or credentials until user grants authorized test project.
