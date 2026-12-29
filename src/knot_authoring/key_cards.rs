use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gemot_site::named::reader_keys;
use insigne::document::directory::Directory;
pub use crate::key_card::{CARD_EXTENSION, KeyCard};
use crate::key_card::VERSION;
use zeroize::Zeroizing;

const NO_KEY: &str = "That key card has no key for shared links. Ask for a new one";

/// What a profile gives so its owner can be named on a link, and can open one.
pub trait ReaderKeys: Send + Sync {
    fn card(&self) -> Result<KeyCard, String>;

    fn reader_secret(&self) -> Result<Zeroizing<[u8; 32]>, String>;
}

struct Held {
    directory: Directory,
    persona: uuid::Uuid,
}

impl KeyCard {
    pub fn new(persona: String, devices: Vec<String>) -> Result<Self, String> {
        let card = Self {
            version: VERSION,
            persona,
            devices,
        };
        card.readers()?;
        Ok(card)
    }

    fn held(&self, mut directory: Directory) -> Result<Held, String> {
        let refused = |error: insigne::document::PersonaError| {
            format!("That key card can't be used: {error}")
        };
        directory.take_persona(&self.persona).map_err(refused)?;
        for device in &self.devices {
            // A device this persona has since dropped is no reason to refuse the rest.
            let _ = directory.take_device(device);
        }
        let mut people = directory.personas();
        let (Some(persona), None) = (people.next(), people.next()) else {
            return Err("That key card is for someone else with the same name".into());
        };
        drop(people);
        Ok(Held { directory, persona })
    }

    pub fn readers(&self) -> Result<Vec<[u8; 32]>, String> {
        let held = self.held(Directory::new())?;
        let keys = reader_keys(&held.directory, &held.persona);
        if keys.is_empty() {
            return Err(NO_KEY.into());
        }
        Ok(keys)
    }

    /// Keeps the newer of each document the two cards hold for one person.
    fn updated_by(&self, newer: &Self) -> Result<Self, String> {
        let held = newer.held(self.held(Directory::new())?.directory)?;
        let texts = (held.directory.device_texts(&held.persona)).map(str::to_owned);
        Ok(Self {
            version: VERSION,
            persona: (held.directory.persona_text(&held.persona))
                .ok_or("That key card names nobody")?
                .to_owned(),
            devices: texts.collect(),
        })
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        let part = path.with_extension("part");
        std::fs::write(&part, bytes)
            .and_then(|()| std::fs::rename(&part, path))
            .map_err(|error| error.to_string())
    }
}

/// Keeps someone's card in `cards` as `name`, or updates the one kept there.
pub fn add_card(cards: &Path, name: &str, file: &Path) -> Result<PathBuf, String> {
    let card = KeyCard::read(file)?;
    card.readers()?;
    let kept = cards.join(format!("{name}.{CARD_EXTENSION}"));
    let card = if kept.exists() {
        KeyCard::read(&kept)?.updated_by(&card)?
    } else {
        card
    };
    std::fs::create_dir_all(cards).map_err(|error| error.to_string())?;
    card.write(&kept)?;
    Ok(kept)
}

/// The people a shared file is locked for. Its author is always one of them.
pub struct ForPeople {
    pub readers: Vec<[u8; 32]>,
    pub own: Zeroizing<[u8; 32]>,
}

impl ForPeople {
    pub fn with_keys(author: &dyn ReaderKeys, others: Vec<[u8; 32]>) -> Result<Self, String> {
        let readers: BTreeSet<_> = (author.card()?.readers()?)
            .into_iter()
            .chain(others)
            .collect();
        Ok(Self {
            readers: readers.into_iter().collect(),
            own: author.reader_secret()?,
        })
    }

    pub fn on_cards(author: &dyn ReaderKeys, cards: &[PathBuf]) -> Result<Self, String> {
        Ok(Self {
            readers: readers_of(&author.card()?, cards)?,
            own: author.reader_secret()?,
        })
    }
}

fn readers_of(own: &KeyCard, cards: &[PathBuf]) -> Result<Vec<[u8; 32]>, String> {
    if cards.is_empty() {
        return Err("Choose at least one key card".into());
    }
    let mut readers: BTreeSet<_> = own.readers()?.into_iter().collect();
    for path in cards {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let keys = KeyCard::read(path)
            .and_then(|card| card.readers())
            .map_err(|error| format!("{name}: {error}"))?;
        readers.extend(keys);
    }
    Ok(readers.into_iter().collect())
}
