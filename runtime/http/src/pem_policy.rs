//! Preserve strict recognized-section policy while using maintained Rustls PEM parsing.
use rustls_pki_types::{
    pem::{PemObject, SectionKind},
    CertificateDer, PrivateKeyDer, PrivatePkcs1KeyDer, PrivatePkcs8KeyDer, PrivateSec1KeyDer,
};
use zeroize::Zeroizing;

// Typed PEM iterators silently skip other recognized kinds. Use a catch-all
// item so cert files cannot contain keys/CSRs/CRLs etc. and vice versa.
struct Section(SectionKind, Zeroizing<Vec<u8>>);
impl PemObject for Section {
    fn from_pem(kind: SectionKind, der: Vec<u8>) -> Option<Self> {
        Some(Self(kind, Zeroizing::new(der)))
    }
}
#[allow(clippy::result_unit_err)]
pub fn certificates(bytes: &[u8], max: usize) -> Result<Vec<CertificateDer<'static>>, ()> {
    let mut out = Vec::new();
    for item in Section::pem_slice_iter(bytes) {
        let Section(kind, der) = item.map_err(|_| ())?;
        if kind != SectionKind::Certificate || out.len() >= max {
            return Err(());
        }
        out.push(CertificateDer::from(der.to_vec()));
    }
    if out.is_empty() {
        return Err(());
    }
    Ok(out)
}
// Used by HTTP server profiles, not CA-only Redis/MariaDB profiles.
#[allow(clippy::result_unit_err)]
pub fn private_key(bytes: &[u8]) -> Result<PrivateKeyDer<'static>, ()> {
    let mut selected = None;
    for item in Section::pem_slice_iter(bytes) {
        let section = item.map_err(|_| ())?;
        if selected.is_some()
            || !matches!(
                section.0,
                SectionKind::RsaPrivateKey | SectionKind::PrivateKey | SectionKind::EcPrivateKey
            )
        {
            return Err(());
        }
        selected = Some(section);
    }
    // Validate the entire file before materializing any private-key object.
    // Raw bytes for rejected multi-item files are zeroized by Section.
    let Section(kind, der) = selected.ok_or(())?;
    Ok(match kind {
        SectionKind::RsaPrivateKey => PrivateKeyDer::Pkcs1(PrivatePkcs1KeyDer::from(der.to_vec())),
        SectionKind::PrivateKey => PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(der.to_vec())),
        SectionKind::EcPrivateKey => PrivateKeyDer::Sec1(PrivateSec1KeyDer::from(der.to_vec())),
        _ => return Err(()),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    const CERT: &[u8] = b"-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n";
    const KEY: &[u8] = b"-----BEGIN PRIVATE KEY-----\nAQID\n-----END PRIVATE KEY-----\n";
    #[test]
    fn recognized_sections_fail_closed() {
        assert_eq!(certificates(CERT, 1).unwrap()[0].as_ref(), &[1, 2, 3]);
        assert!(certificates(KEY, 8).is_err());
        assert!(certificates(&[CERT, KEY].concat(), 8).is_err());
        assert!(certificates(&[CERT, CERT].concat(), 1).is_err());
        assert!(certificates(b"", 8).is_err());
        assert!(certificates(
            b"-----BEGIN CERTIFICATE-----\n!\n-----END CERTIFICATE-----\n",
            8
        )
        .is_err());
        assert!(private_key(KEY).is_ok());
        assert!(private_key(CERT).is_err());
        assert!(private_key(&[KEY, CERT].concat()).is_err());
        assert!(private_key(&[KEY, KEY].concat()).is_err());
        assert!(private_key(b"").is_err());
    }
}
