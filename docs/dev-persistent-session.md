# Persistent local development sessions

`ternscript dev` (or `ternscript dev .`) now keeps the loopback frontend and
backend running while the developer works, including idle periods longer than
30 seconds. No periodic process restart or synthetic traffic is needed.
Stop the session with Ctrl+C. Closing the terminal, shutting down the machine,
or an actual backend failure can still stop the session.

The CLI explicitly scopes persistent lifetime to the verified plaintext
loopback backend address. The original app's connection count is still
validated; persistent local sessions use an effectively unbounded total
connection budget (signed 64-bit maximum). Existing request-size limits,
request deadlines, bounded workers, host/origin checks and permission checks
are unchanged. There is no additional external network or database permission.

Use `ternscript dev --bounded` for a finite local test that honors the
application's connection-count limit and existing idle policy. Directly
compiled native applications retain the documented production/operator
budget and idle settings; authenticated/TLS listeners do not opt into this
development-only lifetime override. A production deployment should use
appropriate independently configured service lifecycle management.

The fix requires a matching updated CLI and native HTTP runtime; replacing
website source alone does not fix an older installation.
