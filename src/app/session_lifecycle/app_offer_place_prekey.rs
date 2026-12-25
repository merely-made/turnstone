use super::*;

impl App {
    pub fn offer_place_prekey(&mut self, path: String) -> Vec<Effect> {
        if self.place.binding().is_some() {
            return self.refuse_place("leave this place before offering a pre-key elsewhere");
        }
        vec![Effect::ReadPlaceArtifact {
            path,
            kind: crate::action::PlaceArtifactKind::Card,
        }]
    }

    pub(crate) fn offer_place_prekey_for_card(
        &mut self,
        card: Box<crate::place::PlaceCardV1>,
        out: String,
    ) -> Vec<Effect> {
        if let Err(error) = card.validate() {
            return self.refuse_place(error);
        }
        self.next_place_generation = self.next_place_generation.wrapping_add(1);
        let generation = self.next_place_generation;
        self.pending_place_artifact = Some(super::super::PendingPlaceArtifact {
            generation,
            path: out,
            moot: card.binding.moot,
        });
        vec![Effect::OfferPlacePrekey {
            session: self.session_id,
            generation,
            moot: card.binding.moot.0,
        }]
    }

    pub fn invite_to_place(
        &mut self,
        path: String,
        access: crate::place::PlaceInviteAccess,
        lifetime_ms: Option<u64>,
    ) -> Vec<Effect> {
        if self.place.binding().is_none() {
            return self.refuse_place("open a place before inviting anyone");
        }
        if lifetime_ms.is_some() && access == crate::place::PlaceInviteAccess::Reader {
            return self.refuse_place("a reader invitation carries no grant to bound");
        }
        vec![Effect::ReadPlaceArtifact {
            path,
            kind: crate::action::PlaceArtifactKind::Prekey {
                access,
                lifetime_ms,
            },
        }]
    }

    pub(crate) fn invite_to_place_with_prekey(
        &mut self,
        prekey: Vec<u8>,
        out: String,
        access: crate::place::PlaceInviteAccess,
        lifetime_ms: Option<u64>,
    ) -> Vec<Effect> {
        let Some(binding) = self.place.binding().cloned() else {
            return self.refuse_place("open a place before inviting anyone");
        };
        let Some(generation) = self.place.generation() else {
            return self.refuse_place("open a place before inviting anyone");
        };
        self.pending_place_artifact = Some(super::super::PendingPlaceArtifact {
            generation,
            path: out,
            moot: binding.moot,
        });
        vec![Effect::InvitePlace {
            session: self.session_id,
            generation,
            prekey,
            access,
            lifetime_ms,
        }]
    }

    pub fn revoke_place_member(&mut self, member: [u8; 32]) -> Vec<Effect> {
        if !matches!(self.place, crate::place::PlaceState::Offline { .. }) {
            return self.refuse_place("open a place before revoking a member");
        }
        self.run_place_command(crate::place::worker::PlaceCommand::RevokeMember { member })
    }

    pub fn join_place_file(&mut self, path: String) -> Vec<Effect> {
        if self.place.binding().is_some() {
            return self.refuse_place("leave this place before joining another");
        }
        vec![Effect::ReadPlaceArtifact {
            path,
            kind: crate::action::PlaceArtifactKind::Invite,
        }]
    }

    pub fn join_place(&mut self, invite: Box<crate::place::invite::PlaceInviteV1>) -> Vec<Effect> {
        self.next_place_generation = self.next_place_generation.wrapping_add(1);
        let generation = self.next_place_generation;
        self.place = crate::place::PlaceState::Joining { generation };
        vec![Effect::JoinPlace {
            session: self.session_id,
            generation,
            invite,
        }]
    }

    pub fn reconnect_place(&mut self) -> Vec<Effect> {
        self.reconnect_place_with_contact(None)
    }

    pub(crate) fn reconnect_place_with_contact(
        &mut self,
        contact: Option<Box<crate::place::PlaceCardV1>>,
    ) -> Vec<Effect> {
        let Some(binding) = self.place.binding().cloned() else {
            self.events.push(AppEvent::PlaceRefused(
                "join a place before reconnecting".into(),
            ));
            return vec![Effect::Redraw];
        };
        if let Some(card) = &contact {
            if let Err(error) = crate::place::rendezvous::card_tickets(&binding, card) {
                return self.refuse_place(error);
            }
        }
        self.next_place_generation = self.next_place_generation.wrapping_add(1);
        let generation = self.next_place_generation;
        self.place = crate::place::PlaceState::Opening {
            binding: binding.clone(),
            generation,
        };
        vec![Effect::ReconnectPlace {
            session: self.session_id,
            generation,
            binding,
            contact,
        }]
    }

    pub fn rejoin_place(&mut self) -> Vec<Effect> {
        let Some(binding) = self.place.left_binding().cloned() else {
            self.events.push(AppEvent::PlaceRefused(
                "this session did not leave a place to rejoin".into(),
            ));
            return vec![Effect::Redraw];
        };
        self.next_place_generation = self.next_place_generation.wrapping_add(1);
        let generation = self.next_place_generation;
        self.place = crate::place::PlaceState::Opening {
            binding: binding.clone(),
            generation,
        };
        self.community_news
            .push((crate::communities::Event::Joined, binding.moot));
        vec![
            Effect::ClearPlaceLeftMark {
                session: self.session_id,
            },
            Effect::ReconnectPlace {
                session: self.session_id,
                generation,
                binding,
                contact: None,
            },
        ]
    }

    pub fn leave_place(&mut self) -> Vec<Effect> {
        let Some(generation) = self.place.generation() else {
            self.events.push(AppEvent::PlaceRefused(
                "this session is not in a place".into(),
            ));
            return vec![Effect::Redraw];
        };
        let retained = match &self.place {
            crate::place::PlaceState::Offline { snapshot, .. } => crate::place::PlaceLeftSummary {
                graph_nodes: snapshot.graph.nodes,
                chat_messages: snapshot.chat.messages,
                members: snapshot.moot.members,
            },
            _ => crate::place::PlaceLeftSummary::default(),
        };
        vec![Effect::LeavePlace {
            session: self.session_id,
            generation,
            retained,
        }]
    }

    pub(crate) fn finish_leave_place(
        &mut self,
        session: SessionId,
        generation: u64,
        retained: crate::place::PlaceLeftSummary,
        result: Result<bool, String>,
    ) -> Vec<Effect> {
        if self.session_id != session || self.place.generation() != Some(generation) {
            return Vec::new();
        }
        match result {
            Ok(_) => {
                self.place = match self.place.binding().cloned() {
                    Some(binding) => {
                        let left = (crate::communities::Event::Left, binding.moot);
                        self.community_news.push(left);
                        crate::place::PlaceState::Left { binding, retained }
                    },
                    None => crate::place::PlaceState::Personal,
                };
                vec![Effect::Redraw]
            },
            Err(error) => {
                let binding = self.place.binding().cloned();
                self.next_place_generation = self.next_place_generation.wrapping_add(1);
                let failed_generation = self.next_place_generation;
                if let Some(binding) = binding {
                    self.place = crate::place::PlaceState::Degraded {
                        binding,
                        generation: failed_generation,
                        error: error.clone(),
                    };
                } else {
                    self.place = crate::place::PlaceState::Failed {
                        error: error.clone(),
                    };
                }
                self.events
                    .push(AppEvent::PlaceRefused(format!("leaving place: {error}")));
                vec![Effect::Redraw]
            },
        }
    }

    pub fn reconcile_shared_graph(
        &mut self,
        shared: &crate::place::projection::SharedGraph,
    ) -> usize {
        let missing: Vec<String> = shared
            .addresses()
            .filter(|address| {
                self.graph_runtimes
                    .graph()
                    .get_node_by_url(address)
                    .is_none()
            })
            .map(str::to_string)
            .collect();
        let selected = self.graph_runtimes.selected_members();
        for address in &missing {
            self.graph_runtimes.visit(address);
        }
        if !missing.is_empty() {
            for member in selected {
                self.graph_runtimes.select_member(member);
            }
        }
        missing.len()
    }

    pub fn focused_address(&self) -> Option<String> {
        let member = self.graph_runtimes.focused_member()?;
        let (_, node) = self.graph_runtimes.graph().get_node_by_id(member)?;
        let url = node.url().trim();
        (!url.is_empty()).then(|| url.to_string())
    }

    pub fn run_place_command(
        &mut self,
        command: crate::place::worker::PlaceCommand,
    ) -> Vec<Effect> {
        let Some(generation) = self.place.generation() else {
            self.events.push(AppEvent::PlaceRefused(
                "this session is not in a place".into(),
            ));
            return vec![Effect::Redraw];
        };
        self.next_place_request = self.next_place_request.wrapping_add(1);
        vec![Effect::RunPlaceCommand {
            session: self.session_id,
            generation,
            request: self.next_place_request,
            command,
        }]
    }

    pub fn resync_place(&mut self) -> Vec<Effect> {
        let Some(generation) = self.place.generation() else {
            return Vec::new();
        };
        vec![Effect::ResyncPlace {
            session: self.session_id,
            generation,
        }]
    }

    pub fn set_place_collection(
        &mut self,
        selection: Option<crate::place::PlaceCollectionVersion>,
    ) -> Vec<Effect> {
        let Some(generation) = self.place.generation() else {
            self.events.push(AppEvent::PlaceRefused(
                "this session is not in a place".into(),
            ));
            return vec![Effect::Redraw];
        };
        vec![Effect::SetPlaceCollection {
            session: self.session_id,
            generation,
            selection,
        }]
    }
}
