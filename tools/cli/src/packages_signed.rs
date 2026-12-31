//! Offline pinned Ed25519 publisher verification for a package snapshot.
//! No external program or network is used. The caller must trust the project
//! directory and the out-of-band publisher key fingerprint. A signature is
//! neither permission to run package code nor evidence of its safety.
use crate::manifest::valid_version;
use ring::signature::{UnparsedPublicKey, ED25519};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

const DOMAIN: &[u8] = b"TernScript release manifest v1\0";
const SPKI: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];
const MAX_PACKAGE: usize = 4_000_000;
const USAGE: &str = "usage: ternscript pkg install-signed <archive> --manifest <file> --signature <file> --public-key-der <file> --fingerprint <64 hex> --version <X.Y.Z>";
fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn valid_artifact(s: &str) -> bool {
    if s.is_empty()
        || s.len() > 128
        || !s.as_bytes()[0].is_ascii_alphanumeric()
        || s.ends_with('.')
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return false;
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}
fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let before = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !before.is_file() || before.len() > limit as u64 {
        return Err("expected bounded regular file (no symlinks)".into());
    }
    let mut f = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| e.to_string())?;
    let m = f.metadata().map_err(|e| e.to_string())?;
    if !m.is_file() || m.dev() != before.dev() || m.ino() != before.ino() || m.len() > limit as u64
    {
        return Err("input identity or size changed".into());
    }
    let mut bytes = Vec::new();
    (&mut f)
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let a = f.metadata().map_err(|e| e.to_string())?;
    if bytes.len() > limit
        || bytes.len() as u64 != m.len()
        || a.len() != m.len()
        || a.mtime() != m.mtime()
        || a.mtime_nsec() != m.mtime_nsec()
        || a.ctime() != m.ctime()
        || a.ctime_nsec() != m.ctime_nsec()
    {
        return Err("input changed during read".into());
    }
    Ok(bytes)
}
fn exact_keys(value: &Value, keys: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|v| v.len() == keys.len() && keys.iter().all(|k| v.contains_key(*k)))
}

/// Authenticate one bounded manifest and one artifact, returning exact bytes
/// read and hashed from one held file; the installer never reopens the source.
pub fn verify_args(args: &[String]) -> Result<String, String> {
    if args.len() != 11 {
        return Err(USAGE.into());
    }
    let archive = Path::new(&args[0]);
    let name = archive
        .file_name()
        .and_then(|x| x.to_str())
        .filter(|s| valid_artifact(s) && s.ends_with(".ternpkg"))
        .ok_or("expected .ternpkg archive filename")?;
    let mut options = std::collections::BTreeMap::new();
    for pair in args[1..].chunks_exact(2) {
        if !matches!(
            pair[0].as_str(),
            "--manifest" | "--signature" | "--public-key-der" | "--fingerprint" | "--version"
        ) || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            return Err(USAGE.into());
        }
    }
    let version = options["--version"];
    let pin = options["--fingerprint"];
    if !valid_version(version) || version.split('.').any(|p| p.len() > 9) || !hex(pin) {
        return Err("expected exact X.Y.Z and lowercase pinned public-key SHA-256".into());
    }
    let der = bounded(Path::new(options["--public-key-der"]), 44)?;
    if der.len() != 44 || !der.starts_with(&SPKI) || hash(&der) != pin {
        return Err("Ed25519 DER publisher key or fingerprint mismatch".into());
    }
    let raw = bounded(Path::new(options["--manifest"]), 65536)?;
    let sig = bounded(Path::new(options["--signature"]), 64)?;
    if sig.len() != 64 {
        return Err("invalid Ed25519 signature length".into());
    }
    let mut message = Vec::with_capacity(DOMAIN.len() + raw.len());
    message.extend_from_slice(DOMAIN);
    message.extend_from_slice(&raw);
    UnparsedPublicKey::new(&ED25519, &der[SPKI.len()..])
        .verify(&message, &sig)
        .map_err(|_| "publisher signature verification failed")?;
    let doc = tern_json_core::strict_value(&raw).ok_or("invalid signed manifest JSON")?;
    if !exact_keys(&doc, &["format", "version", "artifacts"])
        || doc["format"] != "ternscript-release-v1"
        || doc["version"] != version
    {
        return Err("signed manifest schema or version mismatch".into());
    }
    let entries = doc["artifacts"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 64)
        .ok_or("invalid signed artifact count")?;
    let mut previous = "";
    let mut seen = BTreeSet::new();
    let mut selected = None;
    for entry in entries {
        if !exact_keys(entry, &["name", "size", "sha256"]) {
            return Err("invalid signed artifact schema".into());
        }
        let n = entry["name"]
            .as_str()
            .filter(|n| valid_artifact(n))
            .ok_or("invalid signed artifact name")?;
        let size = entry["size"]
            .as_u64()
            .filter(|s| *s <= 16 * 1024u64.pow(3))
            .ok_or("invalid signed artifact size")?;
        let digest = entry["sha256"]
            .as_str()
            .filter(|h| hex(h))
            .ok_or("invalid signed artifact hash")?;
        if n <= previous || !seen.insert(n.to_ascii_lowercase()) {
            return Err("unsorted or duplicate signed artifact names".into());
        }
        previous = n;
        if n == name {
            selected = Some((size, digest));
        }
    }
    // Schema above permits only ASCII strings and integer values. serde_json's
    // ordered object map and compact encoding equal the signer canonical format.
    let mut canonical = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
    canonical.push(b'\n');
    if canonical != raw {
        return Err("non-canonical signed manifest".into());
    }
    let (size, digest) = selected.ok_or("package not listed in signed manifest")?;
    if size > MAX_PACKAGE as u64 {
        return Err("signed package exceeds size limit".into());
    }
    let bytes = bounded(archive, MAX_PACKAGE)?;
    if bytes.len() as u64 != size || hash(&bytes) != digest {
        return Err("signed package bytes mismatch".into());
    }
    let bundle = tern_json_core::strict_value(&bytes).ok_or("invalid signed package JSON")?;
    let package_name = bundle["name"]
        .as_str()
        .ok_or("signed package name missing")?;
    if bundle["version"] != version || name != format!("{package_name}-{version}.ternpkg") {
        return Err("signed package name or version mismatch".into());
    }
    String::from_utf8(bytes).map_err(|_| "signed package must be UTF-8".into())
}
