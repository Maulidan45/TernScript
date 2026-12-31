# Alpha.65 lockfile audit

Official [RustSec cargo-audit](https://rustsec.org/) 0.23.0, SHA-256 verified official release.
Advisory DB Git commit `68db7fdd9c65f5d46021dca513da4ed7bc3771a7`, 1,709 advisories (retrieved 2026-12-29 UTC; repeat scan of this pinned snapshot).
Cargo.lock SHA-256 `346841d567201bc4f6163672ea1a3f4df8edfc3ad1ed4611321ca9238c88bc2c`; **82 components, zero vulnerability advisories and zero warnings**, exit 0.
First scan excluded yanked lookup; repeat scan with default yanked lookup enabled, using the freshly downloaded crates.io sparse-index cache, also returned exit 0 and no warnings.
This is an automated lockfile advisory assessment, not an audit of system libraries or independent application security review.
Replaced vulnerable serde_json and SQLite versions, removed rustls-pemfile.
Final integration, platform and production gates separate.
