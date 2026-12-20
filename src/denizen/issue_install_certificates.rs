use super::*;

pub fn issue_install_certificates(
    provider: &crate::identity::RootIdentity,
    subject: Subject,
    caps: &[(Cap, Mode)],
    issued_at_ms: u64,
) -> Vec<SignedDelegationCertificate> {
    issue_install_certificates_for_generation(provider, subject, caps, issued_at_ms, 0)
}
