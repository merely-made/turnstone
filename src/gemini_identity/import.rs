//! An imported login never passes through an action, history, or the omnibar text.
use castellan_client::custody::GeminiLogin;
use rustls_pki_types::{CertificateDer, PrivatePkcs8KeyDer, pem::PemObject};
use std::{io::Read, path::Path};
use zeroize::Zeroizing;

const LIMIT: u64 = 64 * 1024;

fn read(path: &Path) -> Result<Zeroizing<Vec<u8>>, String> {
    let mut bytes = Zeroizing::new(Vec::new());
    std::fs::File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|_| "Could not read the selected login file.")?;
    if bytes.is_empty() || bytes.len() > LIMIT as usize {
        return Err("Choose a nonempty login file up to 64 KiB.".into());
    }
    Ok(bytes)
}

pub(super) fn decode(certificate: &[u8], key: &[u8]) -> Result<GeminiLogin, String> {
    let certificate = if certificate.starts_with(b"-----BEGIN ") {
        CertificateDer::from_pem_slice(certificate)
            .map_err(|_| "Choose a PEM certificate or DER file.")?
            .as_ref()
            .to_vec()
    } else {
        certificate.to_vec()
    };
    let pkcs8 = if key.starts_with(b"-----BEGIN ") {
        let mut private = PrivatePkcs8KeyDer::from_pem_slice(key)
            .map_err(|_| "Choose the matching unencrypted PKCS#8 key.")?;
        let bytes = private.secret_pkcs8_der().to_vec();
        zeroize::Zeroize::zeroize(&mut private);
        bytes
    } else {
        key.to_vec()
    };
    // Custody validates that the original key and certificate match before storing either.
    Ok(GeminiLogin { certificate, pkcs8 })
}

pub(crate) fn pick_login(origin: &str) -> Result<Option<GeminiLogin>, String> {
    let Some(cert) = rfd::FileDialog::new()
        .set_title(format!("Choose the client certificate for {origin}"))
        .add_filter("Certificate", &["pem", "crt", "cer", "der"])
        .pick_file()
    else {
        return Ok(None);
    };
    let Some(key) = rfd::FileDialog::new()
        .set_title(format!(
            "Choose the matching PKCS#8 private key for {origin}"
        ))
        .add_filter("Private key", &["pem", "key", "pk8", "der"])
        .pick_file()
    else {
        return Ok(None);
    };
    let login = decode(&read(&cert)?, &read(&key)?)?;
    let confirmed = rfd::MessageDialog::new()
        .set_title("Import Gemini login")
        .set_description(format!("Use this certificate and private key for {origin} on all your machines? This replaces the current login for this capsule."))
        .set_buttons(rfd::MessageButtons::YesNo)
        .show() == rfd::MessageDialogResult::Yes;
    Ok(confirmed.then_some(login))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_import_picker_preserves_the_exact_pair_and_refuses_wrong_pem_kinds() {
        let pair = rcgen::generate_simple_self_signed(vec!["capsule.test".into()]).unwrap();
        let cert = pair.cert.pem();
        let secret = Zeroizing::new(pair.signing_key.serialize_pem());
        let login = decode(cert.as_bytes(), secret.as_bytes()).unwrap();
        assert_eq!(login.certificate, pair.cert.der().as_ref());
        assert!(login.pkcs8 == pair.signing_key.serialize_der());
        assert_eq!(login, decode(&login.certificate, &login.pkcs8).unwrap());
        assert!(decode(cert.as_bytes(), cert.as_bytes()).is_err());
        assert!(decode(secret.as_bytes(), secret.as_bytes()).is_err());
        assert_eq!(format!("{login:?}"), "GeminiLogin([redacted])");
    }
}
