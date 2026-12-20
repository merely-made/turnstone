use super::*;

impl HolderDial {
    pub(crate) fn open(self) -> Result<(PlaceProjectionCarrier, PeerID), String> {
        let limits = HandshakeLimits::default();
        let transport = Arc::clone(&self.transport);
        let hello = self.hello;
        let ticket = self.ticket;
        let (stream, peer) = self.handle.block_on(async move {
            let peer = transport
                .add_peer_ticket(&ticket)
                .await
                .map_err(|error| format!("import holder ticket: {error}"))?;
            let stream = dial_projection_session(&*transport, peer, &hello, &limits)
                .await
                .map_err(|error| format!("dial the holder: {error}"))?
                .map_err(|reason| format!("the holder refused this session: {reason:?}"))?;
            Ok::<_, String>((stream, peer))
        })?;
        let carrier = NetworkCarrier::over(stream, CarrierRuntime::borrowed(self.handle));
        Ok((carrier, peer))
    }
}
