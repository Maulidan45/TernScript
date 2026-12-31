# @TERN_VERSION@ source starter: @TERN_TARGET@ (@TERN_EXAMPLE@)

Edit `app/server.tern` and (when present) `app/ui/main.tern`. Commit the
starter to your own private repository and import using the platform's
Dockerfile/container preset. The cloud build compiles native Linux and Wasm;
there is no need to install TernScript, LLVM, Rust or WSL on your workstation.
The running container has no LLVM or Rust. The selected archives support
bounded HTTP, SQLite and read-only Firestore deployment; other database
connectors are not automatically enabled by this starter.

Set runtime environment variables (never commit them):
- `TERN_DEPLOY_BEARER`: unique 64 lowercase hex characters, secret.
- `TERN_DEPLOY_TLS_TERMINATED=1`: only behind trusted HTTPS termination.
- `PORT`: supplied by the host, default 80 on Vercel and 8080 elsewhere.

For the `notes` example, attach an owner-private durable volume with UID 10001
and mode 0700, set `TERN_DEPLOY_STORE_DIR` to its absolute path. Vercel is not
supported for durable local SQLite. For the `firestore` example, configure a
separate test project and restricted read credential as documented in the
connector; never embed a token in source or the image. The frontend demo is
public; API calls require the operator bearer, not a user login system.

The compact `toolchain.zip` retains the required native runtime archives and
license notices. `toolchain.sha256` and its internal manifest detect accidental
corruption at build time; trust the original package hash separately. Review
any changes to source or Dockerfile before deploying. This is a beta adapter,
not an official platform runtime or production security certification.
