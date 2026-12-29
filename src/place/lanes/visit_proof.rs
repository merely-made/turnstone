//! Both directions use local verified evidence, not a directory sent with the hello.
use super::*;
use chirograph::{Carrier, CarrierError, CarrierNotice, CarrierRequestBody, CarrierResponseBody};
use insigne::{delegation::PlaceLink, document::Role};

pub(crate) type SessionDirectory = gemot::moot::directory::PlaceDirectory<muniment::RedbBackend>;

pub(crate) struct VisitProof {
    directory: SessionDirectory,
    moot: [u8; 32],
    grant: DelegationCertificate,
    leaf: DelegationCertificate,
}

impl VisitProof {
    pub(crate) fn new(
        directory: SessionDirectory,
        moot: [u8; 32],
        grant: &DelegationCertificate,
        leaf: &DelegationCertificate,
    ) -> Self {
        Self {
            directory,
            moot,
            grant: grant.clone(),
            leaf: leaf.clone(),
        }
    }

    pub(super) async fn check(
        &self,
        serving: [u8; 32],
        expected: Option<[u8; 32]>,
    ) -> Option<[u8; 32]> {
        let writers = self.directory.live_snapshot().await.ok()?;
        let holder = writers.endpoint(self.moot, serving).ok()?;
        if expected.is_some_and(|root| root != *holder.master())
            || holder.key(Role::Author) != Some(&self.grant.issuer)
        {
            return None;
        }
        let guest = writers.endpoint(self.moot, self.leaf.subject).ok()?;
        let link = PlaceLink::listed(self.moot, guest)?;
        self.leaf
            .attenuates_in_place(&self.grant, link)
            .then_some(*holder.master())
    }

    pub(crate) fn current(&self, serving: [u8; 32], expected: Option<[u8; 32]>) -> bool {
        pollster::block_on(self.check(serving, expected)).is_some()
    }
}

/// Guard the visiting side too: its directory may change before the host hears.
/// Discard queued notices and in-flight replies once either endpoint is unlisted.
pub(crate) struct PlaceProjectionCarrier {
    carrier: Option<NetworkCarrier<IrohStream>>,
    proof: VisitProof,
    serving: [u8; 32],
    holder: [u8; 32],
}

impl PlaceProjectionCarrier {
    pub(super) fn new(
        carrier: NetworkCarrier<IrohStream>,
        proof: VisitProof,
        serving: [u8; 32],
        holder: [u8; 32],
    ) -> Result<Self, String> {
        let mut visit = Self {
            carrier: Some(carrier),
            proof,
            serving,
            holder,
        };
        visit.listed().map_err(|error| error.to_string())?;
        Ok(visit)
    }

    fn listed(&mut self) -> Result<&mut NetworkCarrier<IrohStream>, CarrierError> {
        if self.carrier.is_some() && !self.proof.current(self.serving, Some(self.holder)) {
            self.carrier = None;
        }
        self.carrier
            .as_mut()
            .ok_or(CarrierError::Lapsed(chirograph::SessionStatus::Revoked))
    }
}

impl Carrier for PlaceProjectionCarrier {
    fn request(&mut self, body: CarrierRequestBody) -> Result<CarrierResponseBody, CarrierError> {
        let reply = self.listed()?.request(body)?;
        self.listed()?;
        Ok(reply)
    }

    fn take_notice(&mut self) -> Option<CarrierNotice> {
        let notice = self.listed().ok()?.take_notice()?;
        self.listed().ok()?;
        Some(notice)
    }

    fn wait_for_notice(&mut self) -> Result<CarrierNotice, CarrierError> {
        let notice = self.listed()?.wait_for_notice()?;
        self.listed()?;
        Ok(notice)
    }

    fn shutdown(&mut self) -> Result<(), CarrierError> {
        self.carrier
            .take()
            .map_or(Ok(()), |mut peer| peer.shutdown())
    }
}
