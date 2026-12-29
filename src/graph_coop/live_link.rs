use std::path::Path;

use gemot_site::folder::Folder;
use graphshell_host::coop::{Card, Contact, Invitation, TERMS, network, now_ms};

use super::guest::Visit;
use crate::knot_authoring::{ClipSigning, ForPeople, KeyCard, ReaderKeys, SharedClip, share_made};

const INVITATION: &str = "invitation.json";
const CONTACT: &str = "contact.json";
const INVITATION_TYPE: &str = "application/vnd.mere.graph-invitation+json";
const CONTACT_TYPE: &str = "application/vnd.mere.graph-contact+json";
const MOST_BYTES: usize = 64 * 1024;

/// A link to a graph on its owner's device. It holds an invitation, not a copy of the graph.
#[derive(Clone, Debug)]
pub(crate) struct LiveLink {
    invitation: Invitation,
    contact: Card,
}

/// The device to invite, when a key card lists exactly one that can join a graph.
pub(crate) fn guest_on_card(path: &Path) -> Result<Contact, String> {
    let card = KeyCard::read(path)?;
    let (persona, devices) = card.documents();
    let mut guests = devices.iter().filter_map(|device| {
        Contact::from_documents(TERMS.label, persona.to_owned(), device.clone()).ok()
    });
    match (guests.next(), guests.next()) {
        (Some(guest), None) => Ok(guest),
        (None, _) => Err("That key card has no device to invite. Ask for a new one".into()),
        _ => Err(
            "That key card lists several devices. Ask for the contact file from one of them".into(),
        ),
    }
}

impl LiveLink {
    fn new(invitation: Invitation, contact: Card) -> Result<Self, String> {
        contact.check(&TERMS, &invitation)?;
        Ok(Self {
            invitation,
            contact,
        })
    }

    /// Reads the two files Co-op writes to an invitation folder.
    pub(crate) fn exported(folder: &Path) -> Result<Self, String> {
        let missing = |_| "That folder has no invitation from Co-op".to_string();
        Self::new(
            network::read_json(&folder.join(INVITATION)).map_err(missing)?,
            network::read_json(&folder.join(CONTACT)).map_err(missing)?,
        )
    }

    pub(crate) fn within(folder: &Folder) -> Option<Result<Self, String>> {
        fn read<T: serde::de::DeserializeOwned>(bytes: Option<&[u8]>) -> Result<T, String> {
            let bytes = bytes.ok_or("This invitation is not complete")?;
            if bytes.len() > MOST_BYTES {
                return Err("This invitation is too large".into());
            }
            serde_json::from_slice(bytes).map_err(|_| "This invitation cannot be read".into())
        }
        let find = |media: &str| {
            folder
                .files()
                .find(|(file, _)| file.media_type == media)
                .map(|(_, bytes)| bytes)
        };
        let invitation = find(INVITATION_TYPE)?;
        Some(
            read(Some(invitation))
                .and_then(|invitation| Self::new(invitation, read(find(CONTACT_TYPE))?)),
        )
    }

    fn folder(&self) -> Result<Folder, String> {
        let bytes = |value: serde_json::Result<Vec<u8>>| value.map_err(|error| error.to_string());
        let files = vec![
            (
                INVITATION.into(),
                INVITATION_TYPE.into(),
                bytes(serde_json::to_vec(&self.invitation))?,
            ),
            (
                CONTACT.into(),
                CONTACT_TYPE.into(),
                bytes(serde_json::to_vec(&self.contact))?,
            ),
        ];
        Folder::new("Live graph", files).map_err(|error| error.to_string())
    }

    /// Signs the invitation as a file only its guest and its author can open.
    pub(crate) fn share(
        &self,
        signing: &ClipSigning,
        author: &dyn ReaderKeys,
        online: &Path,
        created_ms: u64,
    ) -> Result<SharedClip, String> {
        let (persona, device) = self.invitation.guest.documents();
        let guest = KeyCard::new(persona.to_owned(), vec![device.to_owned()]).map_err(
            |_| "Their contact file can't open shared links. Invite them with a key card",
        )?;
        let people = ForPeople::with_keys(author, guest.readers()?)?;
        share_made(signing, &self.folder()?, &people, online, created_ms)
    }

    fn ends(&self) -> Option<u64> {
        self.invitation.grant.certificate.expires_at_ms
    }

    pub(crate) fn page(&self) -> String {
        let Some(ends) = self.ends().filter(|ends| *ends > now_ms()) else {
            return "This invitation to a live graph has ended. Ask for a new one.\n".into();
        };
        let may = if self.invitation.write {
            "read and change"
        } else {
            "read"
        };
        format!(
            "This is an invitation to a graph on someone else's device. You may {may} it until {}.\n\n\
             It is not a copy. It opens only while their device is online, and joining connects \
             your device to theirs, so each can see the other's network address.\n\n\
             To join, choose **Join live graph** in the command bar.\n",
            local_time(ends)
        )
    }

    /// Keeps the invitation under `kept` and gives the name to open it by.
    pub(crate) fn keep(&self, kept: &Path) -> Result<uuid::Uuid, String> {
        // A replay must not erase newer knowledge kept under this graph id.
        if let Some(data_root) = kept.parent() {
            super::known_lists::heard_here(data_root, &self.invitation, &self.contact, None)?;
        }
        let graph = self.invitation.session;
        let visit = Visit::kept_in(kept, graph);
        let folder = kept.join(graph.to_string());
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        network::write_json(&visit.invitation, &self.invitation)?;
        network::write_json(&visit.contact, &self.contact)?;
        Ok(graph)
    }
}

fn local_time(ms: u64) -> String {
    jiff::Timestamp::from_millisecond(ms as i64).map_or_else(
        |_| crate::place::utc_ms(ms),
        |at| {
            at.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%B %-d, %Y at %H:%M %Z")
                .to_string()
        },
    )
}
