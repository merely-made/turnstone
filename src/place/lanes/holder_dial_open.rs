use super::*;

impl HolderDial {
    pub(crate) fn for_holder(mut self, holder: [u8; 32]) -> Self {
        self.holder = Some(holder);
        self
    }

    pub(crate) fn open(self) -> Result<(PlaceProjectionCarrier, PeerID), String> {
        let limits = HandshakeLimits::default();
        let transport = Arc::clone(&self.transport);
        let hello = self.hello;
        let ticket = self.ticket;
        let proof = self.proof;
        let (stream, peer, holder) = self.handle.block_on(async {
            let peer = transport
                .add_peer_ticket(&ticket)
                .await
                .map_err(|error| format!("import holder ticket: {error}"))?;
            // Authenticate the ticket before disclosing the member's invitation.
            let holder = proof
                .check(peer.to_bytes(), self.holder)
                .await
                .ok_or("the ticket and grant do not name listed place machines")?;
            let stream = dial_projection_session(&*transport, peer, &hello, &limits)
                .await
                .map_err(|error| format!("dial the holder: {error}"))?
                .map_err(|reason| format!("the holder refused this session: {reason:?}"))?;
            Ok::<_, String>((stream, peer, holder))
        })?;
        let carrier = NetworkCarrier::over(stream, CarrierRuntime::borrowed(self.handle));
        Ok((
            PlaceProjectionCarrier::new(carrier, proof, peer.to_bytes(), holder)?,
            peer,
        ))
    }
}
