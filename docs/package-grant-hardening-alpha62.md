# Package manifest capability hardening (development candidate)

Alpha.61's package pack/resolve paths used duplicate permission-field lists.
A package manifest could declare later-added fields, including hydration,
MariaDB write, MongoDB and Firestore permissions, contrary to the package
policy. This does not establish a runtime privilege bypass: the application
root manifest and runtime grants remain the authorization boundary.

The development source centralizes the predicate using an exhaustive Manifest
pattern with no `..`, so new fields must be classified before compilation.
Both the resolver and archive validator use it. Exact package versions now
require ASCII digits in each component (no leading sign or zero).

Targeted Linux release CLI evidence: 154 actual operations across 29 active
grant types, each tested through pack/add/install/lock/check; unsigned state
unchanged on denial. Inert permission settings and native locked output 42
remain valid; package archive integrity and deterministic binaries pass;
40 signer and 18 signed-install integration operations pass; 128 Rust tests
and Windows cross-Clippy pass. These are internal regression tests, not an
independent security audit.
