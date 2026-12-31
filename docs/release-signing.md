# Offline publisher signature prototype

An unsigned SHA-256 checksum manifest detects corruption, but cannot identify
who published an archive. This prototype signs an exact canonical versioned
artifact manifest with Ed25519 using installed OpenSSL (no new TernScript
runtime dependency, no registry/network operation). Verify using an expected
version and out-of-band pinned DER SHA-256 public-key fingerprint. Treat a
fingerprint supplied with the same untrusted download as untrusted. Private
key must be held by the maintainer, never stored in source or the release.

Local developer example, with keys stored OUTSIDE source and release paths:

```sh
openssl genpkey -algorithm ED25519 -out /secure/maintainer-key.pem
openssl pkey -in /secure/maintainer-key.pem -pubout -out /secure/maintainer-pub.pem
python3 release_sign.py fingerprint --public-key /secure/maintainer-pub.pem
python3 release_sign.py sign --root ./release --version 1.0.0 \
  --private-key /secure/maintainer-key.pem --manifest ./release/release.json \
  --signature ./release/release.sig ternscript-1.0.0.zip sbom.cdx.json
python3 release_sign.py verify --root ./release --version 1.0.0 \
  --manifest ./release/release.json --signature ./release/release.sig \
  --public-key /trusted/maintainer-pub.pem --fingerprint EXPECTED_PIN
```

Working directory and containing paths must be trusted. Verification reads
regular files, rejects final symlinks, checks before/after fd metadata and
hashes exact bytes. This is not an assurance against an adversary with
same-account administrative or concurrent filesystem control. Verification
is a point-in-time check, not atomic execution/install of those same bytes.
Use separate key storage/access control, secure distribution of the public
key, independent security review and artifact/install verification. No
production key has been created or requested; tests use disposable keys only.

## Native offline package installation (Linux development candidate)

The CLI can verify and install the exact signed package bytes directly with
vendored `ring` Ed25519, without needing Python or OpenSSL on the installing
machine. A trusted publisher supplies the DER public key and its independently
pinned lowercase SHA-256. Conversion on the publisher machine:

```sh
openssl pkey -pubin -in /trusted/publisher.pem -outform DER -out publisher.der
ternscript pkg install-signed library-1.2.3.ternpkg \
  --manifest publisher.json --signature publisher.sig \
  --public-key-der publisher.der --fingerprint EXPECTED_PIN --version 1.2.3
```

The manifest must use the existing canonical format, domain and exact version.
All artifact entries are validated even if only one package is selected. The
native verifier rejects final symlinks, malformed DER/signature/JSON, changed
bytes and mismatched names/versions before installation. The validated package
snapshot is passed directly into the same package validator (no reopen of the
archive path). A valid signature never bypasses root grant policy or installs
an unsigned dependency implicitly. Existing `pkg install` remains an explicit
unsigned local development command. The local project parent must be trusted;
this is not a sandbox against another process with control of the same account.
Official key management, registry trust policy, Windows package CLI and
independent review remain pending. Tests use disposable keys only.

49 native signing/integration operations passed on x86-64 Linux, including
verification with an empty PATH for the installer, signed hostile manifests,
package tampering, root grant policy and actual locked native output 42.
