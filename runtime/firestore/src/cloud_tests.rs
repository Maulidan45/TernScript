//! Test-only routing to actual local HTTPS servers. Not a native application
//! feature and not a claim of Google service authentication.
use super::*;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{fs, path::Path, time::Instant};

fn fixture(port_key: &str, ca_key: &str) -> Fixture {
    let port = std::env::var(port_key).unwrap().parse().unwrap();
    let ca = CString::new(std::env::var(ca_key).unwrap()).unwrap();
    Fixture {
        port,
        ca,
        resolve: CString::new(format!("firestore.googleapis.com:{port}:127.0.0.1")).unwrap(),
        #[cfg(windows)]
        test_ca: true,
    }
}
fn write_private(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
#[test]
#[ignore = "requires isolated actual TLS fixture via tests/test_firestore_cloud_tls.py"]
fn actual_cloud_https_fixture() {
    assert_eq!(std::env::var("TERN_CLOUD_TLS_TEST").unwrap(), "1");
    let name = "tern-local-test";
    let path = std::path::PathBuf::from(std::env::var("TERN_FIRESTORE_TOKEN_FILE").unwrap());
    let id = b"eyJhbGciOiJSUzI1NiIsImtpZCI6InN5bnRoZXRpYy1maXh0dXJlLWtleSIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJodHRwczovL3NlY3VyZXRva2VuLmdvb2dsZS5jb20vdGVybi1sb2NhbC10ZXN0IiwiYXVkIjoidGVybi1sb2NhbC10ZXN0Iiwic3ViIjoic3ludGhldGljLXVzZXIiLCJpYXQiOjE3MDAwMDAwMDAsImF1dGhfdGltZSI6MTcwMDAwMDAwMCwiZXhwIjoyMjAwMDAwMDAwfQ.c2lnbmF0dXJl";
    let oauth = b"ya29.synthetic-cloud-token_1";
    let oauth2 = b"ya29.synthetic-cloud-token_2";
    let mut checks = 0usize;
    macro_rules! check {
        ($e:expr) => {{
            assert!($e);
            checks += 1;
        }};
    }
    std::env::set_var("TERN_FIRESTORE_CLOUD_AUTH", "firebase_id");
    write_private(&path, id);
    assert!(cloud_project(name));
    assert!(
        token_metadata_ok(id, Auth::FirebaseId, name),
        "synthetic fixture JWT local metadata"
    );
    assert!(
        private::private_file(path.to_str().unwrap(), 8193).is_ok(),
        "fixture private file"
    );
    assert!(
        token_header(path.to_str().unwrap(), Auth::FirebaseId, name).is_ok(),
        "fixture token header"
    );
    let blocked = std::env::vars_os()
        .filter(|(k, _)| {
            let k = k.as_encoded_bytes();
            k.starts_with(b"OPENSSL_")
                || k.starts_with(b"SSL_")
                || k == b"SSLKEYLOGFILE"
                || k == b"CURL_CA_BUNDLE"
                || k == b"CURL_SSL_BACKEND"
        })
        .map(|(k, _)| k)
        .collect::<Vec<_>>();
    assert!(
        blocked.is_empty(),
        "prohibited environment variable names: {:?}",
        blocked
    );
    let mut c = open_cloud(name, "firebase_id").unwrap();
    check!(cloud_base(&c) == "https://firestore.googleapis.com");
    c.fixture = Some(fixture("TERN_TEST_TLS12_PORT", "TERN_TEST_CA"));
    #[cfg(windows)]
    {
        // Real native CA path must reject our private, uninstalled fixture CA.
        c.fixture.as_mut().unwrap().test_ca = false;
        check!(get(&c, "scores", "probe").is_err());
        c.fixture.as_mut().unwrap().test_ca = true;
    }
    check!(get(&c, "scores", "probe").unwrap() == Some(31));
    check!(get(&c, "scores", "missing").unwrap().is_none());
    // Exercise the new compiler-facing nonfatal ABI against the real TLS fixture,
    // keeping the same exact connection and then confirming a read after denial.
    CONN.with(|slot| *slot.borrow_mut() = Some(c));
    let coll = CString::new("scores").unwrap();
    let mut out = -1;
    for (name, status, value) in [
        ("probe", 0, 31),
        ("missing", 1, 0),
        ("denied", 2, 0),
        ("probe", 0, 31),
    ] {
        let key = CString::new(name).unwrap();
        let rc =
            unsafe { tern_db_firestore_cloud_try_get_int(coll.as_ptr(), key.as_ptr(), &mut out) };
        check!(rc == status && out == value);
    }
    c = CONN.with(|slot| slot.borrow_mut().take().unwrap());

    for key in [
        "unauth",
        "denied",
        "badmissing",
        "wrongname",
        "badint",
        "duplicatefield",
        "noncanonical",
        "huge",
        "redirect",
        "rate",
        "servererror",
        "wrongctype",
    ] {
        check!(get(&c, "scores", key).is_err());
    }
    std::env::remove_var("TERN_ALLOW_FIRESTORE_CLOUD_WRITE");
    check!(insert(&c, "scores", "forbidden", 1).is_err());
    std::env::set_var("TERN_ALLOW_FIRESTORE_CLOUD_WRITE", "other-project");
    check!(insert(&c, "scores", "forbidden", 1).is_err());
    std::env::set_var("TERN_ALLOW_FIRESTORE_CLOUD_WRITE", name);
    check!(insert(&c, "scores", "newrecord", 31).unwrap() == 1);
    check!(insert(&c, "scores", "duplicate", 31).is_err());
    check!(insert(&c, "scores", "wrongvalue", 31).is_err());
    std::env::remove_var("TERN_ALLOW_FIRESTORE_CLOUD_DELETE");
    check!(mutate(&c, "scores", "forbidden", Scalar::Int(31), None).is_err());
    std::env::set_var("TERN_ALLOW_FIRESTORE_CLOUD_DELETE", name);
    check!(
        mutate(
            &c,
            "scores",
            "mismatch",
            Scalar::Int(30),
            Some(Scalar::Int(99))
        )
        .unwrap()
            == 0
    );
    check!(
        mutate(
            &c,
            "scores",
            "casrecord",
            Scalar::Int(31),
            Some(Scalar::Int(41))
        )
        .unwrap()
            == 1
    );
    check!(get(&c, "scores", "casrecord").unwrap() == Some(41));
    check!(
        mutate(
            &c,
            "scores",
            "stale",
            Scalar::Int(31),
            Some(Scalar::Int(99))
        )
        .unwrap()
            == 0
    );
    check!(mutate(&c, "scores", "staledelete", Scalar::Int(31), None).unwrap() == 0);
    check!(mutate(&c, "scores", "casrecord", Scalar::Int(41), None).unwrap() == 1);
    check!(get(&c, "scores", "casrecord").unwrap().is_none());
    check!(insert_scalar(&c, "scores", "boolflag", Scalar::Bool(true)).unwrap() == 1);
    check!(
        get_record(&c, "scores", "boolflag", deadline())
            .unwrap()
            .unwrap()
            .value
            == Scalar::Bool(true)
    );
    check!(
        mutate(
            &c,
            "scores",
            "boolflag",
            Scalar::Bool(true),
            Some(Scalar::Bool(false))
        )
        .unwrap()
            == 1
    );
    check!(
        get_record(&c, "scores", "boolflag", deadline())
            .unwrap()
            .unwrap()
            .value
            == Scalar::Bool(false)
    );
    check!(mutate(&c, "scores", "boolflag", Scalar::Bool(false), None).unwrap() == 1);
    check!(get_record(&c, "scores", "boolflag", deadline())
        .unwrap()
        .is_none());
    // A malformed commit acknowledgement is ambiguous and fails-stop.
    check!(mutate(
        &c,
        "scores",
        "badack",
        Scalar::Int(31),
        Some(Scalar::Int(32))
    )
    .is_err());
    let start = Instant::now();
    check!(mutate(
        &c,
        "scores",
        "budget",
        Scalar::Int(31),
        Some(Scalar::Int(32))
    )
    .is_err());
    check!(start.elapsed() < std::time::Duration::from_secs_f64(4.2));

    // Wrong hostname with same trusted CA, and wrong CA for correct host.
    // Neither should emit an HTTP request, asserted by fixture driver.
    c.fixture = Some(fixture("TERN_TEST_WRONGHOST_PORT", "TERN_TEST_CA"));
    check!(get(&c, "scores", "probe").is_err());
    c.fixture = Some(fixture("TERN_TEST_TLS12_PORT", "TERN_TEST_WRONG_CA"));
    check!(get(&c, "scores", "probe").is_err());
    c.fixture = Some(fixture("TERN_TEST_TLS13_PORT", "TERN_TEST_CA"));
    check!(get(&c, "scores", "probe").unwrap() == Some(31));
    let start = Instant::now();
    check!(get(&c, "scores", "stall").is_err());
    check!(start.elapsed() < std::time::Duration::from_secs_f64(4.5));
    // Each valid mode reads new token from the anchored file; no owner
    // or ambient Firebase/ADC/proxy config in cloud request.
    std::env::set_var("TERN_FIRESTORE_CLOUD_AUTH", "iam_oauth");
    check!(open_cloud(name, "firebase_id").is_err());
    check!(open_cloud(name, "iam_oauth").is_err()); // recognizably Firebase ID JWT
    write_private(&path, oauth);
    let mut c = open_cloud(name, "iam_oauth").unwrap();
    c.fixture = Some(fixture("TERN_TEST_TLS13_PORT", "TERN_TEST_CA"));
    check!(get(&c, "scores", "probe").unwrap() == Some(31));
    write_private(&path, oauth2);
    check!(get(&c, "scores", "probe").unwrap() == Some(31));
    std::env::set_var(
        "GOOGLE_APPLICATION_CREDENTIALS",
        "/nonexistent/never-read.json",
    );
    std::env::set_var("FIRESTORE_EMULATOR_HOST", "127.0.0.1:9");
    std::env::set_var("ALL_PROXY", "http://127.0.0.1:9");
    std::env::set_var("HTTPS_PROXY", "http://127.0.0.1:9");
    std::env::set_var("NO_PROXY", "");
    check!(get(&c, "scores", "probe").unwrap() == Some(31));
    for bad in [
        b"owner".as_slice(),
        b"OWNER",
        b"abc\r\nX-Injected: yes",
        b"abc\nsecond",
        b"abc token",
        b"=",
        b"abc=def",
        b"abc\0def",
    ] {
        write_private(&path, bad);
        check!(get(&c, "scores", "forbidden").is_err());
    }
    write_private(&path, oauth);
    #[cfg(unix)]
    {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        check!(get(&c, "scores", "forbidden").is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let link = path.with_file_name("hardlink");
    fs::hard_link(&path, &link).unwrap();
    check!(get(&c, "scores", "forbidden").is_err());
    fs::remove_file(link).unwrap();
    #[cfg(unix)]
    {
        fs::set_permissions(path.parent().unwrap(), fs::Permissions::from_mode(0o755)).unwrap();
        check!(get(&c, "scores", "forbidden").is_err());
        fs::set_permissions(path.parent().unwrap(), fs::Permissions::from_mode(0o700)).unwrap();
        let link = path.with_file_name("symlink");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        std::env::set_var("TERN_FIRESTORE_TOKEN_FILE", &link);
        check!(open_cloud(name, "iam_oauth").is_err());
        fs::remove_file(link).unwrap();
        std::env::set_var("TERN_FIRESTORE_TOKEN_FILE", &path);
    }
    #[cfg(windows)]
    {
        std::env::set_var(
            "TERN_FIRESTORE_TOKEN_FILE",
            path.with_file_name("missing-token"),
        );
        check!(open_cloud(name, "iam_oauth").is_err());
        std::env::set_var("TERN_FIRESTORE_TOKEN_FILE", &path);
        std::env::set_var("ssl_cert_file", "nonexistent");
        check!(open_cloud(name, "iam_oauth").is_err());
        std::env::remove_var("ssl_cert_file");
    }
    std::env::set_var("SSLKEYLOGFILE", "/nonexistent/never-write.log");
    check!(open_cloud(name, "iam_oauth").is_err());
    std::env::remove_var("SSLKEYLOGFILE");
    check!(open_cloud("demo-ternscript", "iam_oauth").is_err());
    check!(open_cloud("another-project", "iam_oauth").is_err());
    std::env::set_var("TERN_FIRESTORE_CLOUD_AUTH", "firebase_id");
    check!(open_cloud(name, "firebase_id").is_err()); // opaque token invalid JWT shape
    println!("Cloud transport: {checks} real HTTPS/permission/shape/mode/token tests passed; synthetic local fixture only.");
}
