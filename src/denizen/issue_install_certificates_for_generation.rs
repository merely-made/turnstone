use super::*;

pub fn issue_install_certificates_for_generation(
    provider: &crate::identity::RootIdentity,
    subject: Subject,
    caps: &[(Cap, Mode)],
    issued_at_ms: u64,
    generation: u64,
) -> Vec<SignedDelegationCertificate> {
    let issuer = provider.master_public_key().to_bytes();
    let hex = subject.to_hex();
    let resource = residency_resource(&hex);
    let mut signed = Vec::new();
    for (cap, mode) in caps {
        let certificates = root_certificates(
            issuer,
            subject,
            cap,
            *mode,
            &resource,
            issued_at_ms,
            None,
            0,
            cert_nonce(&hex, cap, generation),
        );
        for certificate in certificates {
            match provider.issue_certificate(certificate) {
                Ok(cert) => signed.push(cert),
                Err(err) => {
                    tracing::warn!(?err, cap = %cap, "failed to sign an install certificate");
                },
            }
        }
    }
    signed
}
