# Scoped 1.0.0 build qualification
- [ ] Exact Linux and Windows developer package builds, installer checks and one-time setup smoke on native systems
- [ ] Exact 1.0.0 local reference full-stack and one-hour stress (not a 72-hour soak)
- [ ] Matching artifact checksums, notices, documented supported feature boundaries and release evidence
- [ ] Public distribution authorized by owner

The broader roadmap gates below remain separate and cannot be inferred from a scoped release.

# Release gates

See [RC.1 grouped acceptance](docs/rc1-release.md) for all five RC checks and current beta.5 evidence. This stable-release checklist is deliberately separate: a candidate passing the scoped internal checks is not general production certification.
- [ ] Native compiler covering the complete language spec, conformance & negative tests
- [ ] Ownership, safety, effect checker, permission verification
- [ ] Stable HTTP/TLS, concurrency, database and observability
- [ ] WASM browser frontend and reference full-stack apps
- [ ] Package manager, reproducible signed artifacts/SBOM, security audit
- [ ] Standard library, documentation and deployment
- [ ] Target-specific CI and verified binary archives for supported platforms
- [ ] Real performance, load and 72-hour soak tests
- [ ] Independent security review and no known critical/high vulnerabilities
- [ ] All requested 1.0 features validated; no placeholders
