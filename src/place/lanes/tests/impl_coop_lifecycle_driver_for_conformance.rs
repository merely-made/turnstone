use super::*;

impl coop::LifecycleDriver for ConformanceDriver {
    fn invite_wrong_target(&mut self) -> Result<(), String> {
        self.founder.0.command(PlaceWorkerCommand::Invite {
            session: self.founder_session,
            generation: 1,
            directory: self.host.clone(),
            prekey: self.member_prekey.clone(),
            access: crate::place::PlaceInviteAccess::Reader,
            lifetime_ms: Some(1),
        });
        match self.await_invited() {
            Ok(_) => Ok(()),
            Err(reason) => Err(reason),
        }
    }

    fn invite(&mut self) -> Result<(), String> {
        self.founder.0.command(PlaceWorkerCommand::Invite {
            session: self.founder_session,
            generation: 1,
            directory: self.host.clone(),
            prekey: self.member_prekey.clone(),
            access: crate::place::PlaceInviteAccess::Writer,
            lifetime_ms: Some(Self::GRANT_LIFETIME_MS),
        });
        let invite = self.await_invited()?;
        let grant = crate::place::projection_host::decode_grant(
            invite
                .projection_grant
                .as_ref()
                .ok_or_else(|| "a writer invitation carries its grant".to_string())?
                .verified_bytes("projection grant")
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        self.grant_expires_at_ms = grant.certificate.expires_at_ms;
        self.invite = Some(invite);
        Ok(())
    }

    fn join(&mut self) -> Result<(), String> {
        let invite = self
            .invite
            .clone()
            .ok_or_else(|| "invite must run before join".to_string())?;
        self.release_member();
        let identity = Arc::new(RootIdentity::Local(Self::member_identity()));
        let (worker, updates) = spawn_place_worker(Arc::new(|| {}), identity, self.clock.clone());
        let session = SessionId::new();
        worker.command(PlaceWorkerCommand::Join {
            session,
            generation: 1,
            directory: self.guest.clone(),
            invite,
        });
        let deadline = Instant::now() + Duration::from_secs(60);
        let outcome = loop {
            if Instant::now() > deadline {
                break Err("join never answered".to_string());
            }
            match updates.recv_timeout(Duration::from_secs(5)) {
                Ok(Update::PlaceJoined { result, .. }) => {
                    break result.map(|(_, snapshot)| snapshot);
                },
                Ok(_) => continue,
                Err(_) => continue,
            }
        };
        match outcome {
            Ok(snapshot) => {
                self.now_ms = crate::denizen::now_ms();
                self.snapshot = Some(snapshot);
                self.left = None;
                self.member = Some((worker, updates, session));
                Ok(())
            },
            Err(error) => {
                release(&worker);
                Err(error)
            },
        }
    }

    fn report(&mut self) -> coop::LifecycleReport {
        if let Some(retained) = self.left {
            return crate::place::contract::lifecycle_report(
                &crate::place::PlaceState::Left {
                    binding: self.binding.clone(),
                    retained,
                },
                self.now_ms,
            );
        }
        match &self.snapshot {
            Some(snapshot) => {
                crate::place::contract::lifecycle_report_from_snapshot(snapshot, self.now_ms)
            },
            None => crate::place::contract::lifecycle_report(
                &crate::place::PlaceState::Personal,
                self.now_ms,
            ),
        }
    }

    fn leave(&mut self) -> Result<(), String> {
        let Some(snapshot) = self.snapshot.take() else {
            return Err("not joined".into());
        };
        self.release_member();
        let retained = crate::place::PlaceLeftSummary {
            graph_nodes: snapshot.graph.nodes,
            chat_messages: snapshot.chat.messages,
            members: snapshot.moot.members,
        };
        crate::session::mark_place_left(&self.guest, &retained)
            .map_err(|error| error.to_string())?;
        self.left = Some(retained);
        self.now_ms = crate::denizen::now_ms();
        Ok(())
    }

    fn rejoin(&mut self) -> Result<(), String> {
        crate::session::clear_place_left(&self.guest).map_err(|error| error.to_string())?;
        coop::LifecycleDriver::reconnect(self)
    }

    fn restart(&mut self) -> Result<(), String> {
        self.release_member();
        Ok(())
    }

    fn reconnect(&mut self) -> Result<(), String> {
        self.release_member();
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let identity = Arc::new(RootIdentity::Local(Self::member_identity()));
            let (worker, updates) =
                spawn_place_worker(Arc::new(|| {}), identity, self.clock.clone());
            let session = SessionId::new();
            worker.command(PlaceWorkerCommand::Reconnect {
                contact: None,
                session,
                generation: 1,
                directory: self.guest.clone(),
                binding: self.binding.clone(),
            });
            let answer_deadline = Instant::now() + Duration::from_secs(60);
            let outcome = loop {
                if Instant::now() > answer_deadline {
                    break Err("reconnect never answered".to_string());
                }
                match updates.recv_timeout(Duration::from_secs(5)) {
                    Ok(Update::PlaceOpened { result, .. }) => break result,
                    Ok(_) => continue,
                    Err(_) => continue,
                }
            };
            match outcome {
                Ok(snapshot) => {
                    self.now_ms = crate::denizen::now_ms();
                    self.snapshot = Some(snapshot);
                    self.left = None;
                    self.member = Some((worker, updates, session));
                    return Ok(());
                },
                Err(error) => {
                    release(&worker);
                    let contended =
                        error.contains("already open") || error.contains("Cannot acquire lock");
                    if contended && Instant::now() < deadline {
                        std::thread::sleep(Duration::from_millis(25));
                        continue;
                    }
                    return Err(error);
                },
            }
        }
    }

    fn expire(&mut self) -> Result<(), String> {
        let expires_at = self
            .grant_expires_at_ms
            .ok_or_else(|| "no grant lifetime recorded".to_string())?;
        let now = crate::denizen::now_ms();
        if now < expires_at {
            std::thread::sleep(Duration::from_millis(expires_at - now + 250));
        }
        let (worker, updates, session) = self
            .member
            .as_ref()
            .ok_or_else(|| "member not live".to_string())?;
        let snapshot = converge_until(
            worker,
            updates,
            *session,
            "K3 conformance: the grant expires",
            |s| matches!(s.standing, crate::place::PlaceStanding::GrantExpired { .. }),
        );
        self.now_ms = crate::denizen::now_ms();
        self.snapshot = Some(snapshot);
        Ok(())
    }

    fn revoke(&mut self) -> Result<(), String> {
        let member_root = Self::member_identity().master_public_key().to_bytes();
        let request = self.take_request();
        self.founder.0.command(PlaceWorkerCommand::Author {
            session: self.founder_session,
            generation: 1,
            request,
            command: PlaceCommand::RevokeMember {
                member: member_root,
            },
        });
        authored(&self.founder.1, request)?;
        let (worker, updates, session) = self
            .member
            .as_ref()
            .ok_or_else(|| "member not live".to_string())?;
        let snapshot = converge_until(
            worker,
            updates,
            *session,
            "K3 conformance: the revocation reaches the member",
            |s| {
                matches!(
                    s.standing,
                    crate::place::PlaceStanding::MembershipRevoked
                        | crate::place::PlaceStanding::GrantRevoked
                )
            },
        );
        self.now_ms = crate::denizen::now_ms();
        self.snapshot = Some(snapshot);
        Ok(())
    }

    fn replay_duplicate(&mut self) -> Result<(), String> {
        self.release_member();
        let identity = Arc::new(Self::member_identity());
        let open = reopen_by_hand(&self.guest, &self.binding, &identity);
        let membership = pollster::block_on(open.moot.snapshot())
            .map_err(|error| error.to_string())?
            .membership;
        let head = *membership
            .auth_heads
            .first()
            .ok_or_else(|| "no retained membership operation to replay".to_string())?;
        let operation = pollster::block_on(open.moot.membership_store().get(&head.into()))
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "the retained membership operation is missing".to_string())?;
        let accepted = pollster::block_on(open.moot.membership_store().accept(&operation))
            .map_err(|error| error.to_string())?;
        drop(open);
        if accepted {
            return Err("a replayed membership operation was accepted as new".into());
        }
        Ok(())
    }
}
