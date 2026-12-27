//! Temporary participants are never linked to a profile or to other tabs.
//! An existing delegation still needs a fresh authenticated rejoin.
use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
const SLOT: &str = "turnstone.guest.tab.v1";
#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    seed: [u8; 32],
    scope: [u8; 32],
    delegation: SignedDelegationCertificate,
}
#[derive(Default)]
struct State {
    generation: u64,
    next: Option<bool>,
    active: Option<Saved>,
    link: Option<[u8; 16]>,
    dropped: Vec<[u8; 16]>,
    reloads: bool,
    status: String,
}
thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}
pub(crate) fn label() -> String {
    STATE.with(|s| s.borrow().status.clone())
}
pub(crate) fn temporary() -> bool {
    STATE.with(|s| s.borrow().active.is_some())
}
fn storage() -> Option<web_sys::Storage> {
    let w = web_sys::window()?;
    if !w.opener().ok()?.is_null() || w.top().ok()?? != w {
        return None;
    }
    w.session_storage().ok()?
}
fn clear() -> Result<(), String> {
    if let Some(store) = storage() {
        store
            .remove_item(SLOT)
            .map_err(|_| "Could not clear tab storage; close this tab")?;
    }
    Ok(())
}
pub(crate) async fn select(keep: bool) -> Result<(), String> {
    let generation = STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.active.is_some() {
            s.status = "Forget the current guest before switching identity".into();
            return None;
        }
        s.generation += 1;
        s.next = None;
        s.status = "Opening guest session…".into();
        Some(s.generation)
    });
    let generation = generation.ok_or("Forget the current guest first")?;
    {
        let allowed = keep
            && storage().is_some()
            && matches!(
                crate::resolve_storage_persistence().await,
                graphshell::browser_storage::StoragePersistence::Granted
            );
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if generation != s.generation {
                return Err("Guest choice changed".to_string());
            }
            s.next = Some(allowed);
            s.status = if allowed {
                "Temporary guest · through reloads · open invitation"
            } else {
                "Temporary guest · memory only · open invitation"
            }
            .into();
            Ok(())
        })
    }
}
pub(crate) fn forget(live: &mut Option<LiveRemote>) -> Result<(), String> {
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        state.generation += 1;
        state.next = None;
        state.active = None;
        state.reloads = false;
        if let Some(link) = state.link.take() {
            state.dropped.push(link);
            if live
                .as_ref()
                .is_some_and(|l| l.transport.shared_link == link)
                && let Some(mut l) = live.take()
            {
                l.session.disconnect();
                l.transport.writer.close();
            }
            RETIRED.with(|r| {
                r.borrow_mut()
                    .retain(|session| session.joined.shared_link != link)
            });
        }
        state.status = "Guest forgotten · earlier deposits keep their audience".to_string();
    });
    clear()
}
pub(super) fn discarded(link: &[u8; 16]) -> bool {
    STATE.with(|s| s.borrow().dropped.contains(link))
}

pub(super) struct Identity {
    seed: [u8; 32],
    scope: [u8; 32],
    generation: u64,
    pub(super) resume: Option<SignedDelegationCertificate>,
    keep: bool,
}
pub(super) fn for_invitation(
    url: &str,
    fragment: &str,
    enabled: bool,
) -> Result<Option<Identity>, String> {
    if !enabled {
        return Ok(None);
    }
    let scope: [u8; 32] = Sha256::digest(format!("{url}\0{fragment}").as_bytes()).into();
    STATE.with(|s| {
        let state = s.borrow();
        let generation = state.generation;
        let saved = state.active.clone().or_else(|| {
            if state.next == Some(false) {
                return None;
            }
            let wire = storage()?.get_item(SLOT).ok()??;
            serde_json::from_str::<Saved>(&wire).ok()
        });
        if let Some(held) = saved {
            if held.scope == scope {
                return Ok(Some(Identity {
                    seed: held.seed,
                    scope,
                    generation,
                    resume: Some(held.delegation),
                    keep: state.active.is_none() || state.reloads,
                }));
            }
            if state.next.is_some() || state.active.is_some() {
                return Err("Forget the old guest before using a different invitation".into());
            }
        }
        let Some(keep) = state.next else {
            return Ok(None);
        };
        let mut seed = [0; 32];
        graphshell_host::webrtc_join::fill_random(&mut seed).map_err(|e| e.to_string())?;
        Ok(Some(Identity {
            seed,
            scope,
            generation,
            resume: None,
            keep,
        }))
    })
}
impl Identity {
    pub(super) fn provider(&self) -> InMemoryProvider {
        InMemoryProvider::from_seed(self.seed)
    }
    pub(super) fn remember(self, session: &BrowserSession) -> Result<(), String> {
        STATE.with(|s| {
            let mut state = s.borrow_mut();
            if state.generation != self.generation {
                return Err("Guest choice changed during admission".into());
            }
            let saved = Saved {
                seed: self.seed,
                scope: self.scope,
                delegation: session.joined.delegation.clone(),
            };
            let written = self.keep
                && storage().is_some_and(|store| {
                    serde_json::to_string(&saved)
                        .ok()
                        .is_some_and(|wire| store.set_item(SLOT, &wire).is_ok())
                });
            if !written {
                clear()?
            }
            state.active = Some(saved);
            state.link = Some(session.joined.shared_link);
            state.reloads = written;
            state.next = None;
            state.status = if written {
                "Temporary guest · through reloads"
            } else {
                "Temporary guest · memory only"
            }
            .into();
            Ok(())
        })
    }
}

pub(super) fn rejoined(prior: [u8; 16], session: &BrowserSession) -> Result<(), String> {
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        if state.dropped.contains(&prior) {
            return Err("Guest was forgotten".into());
        }
        if state.link == Some(prior) {
            state.link = Some(session.joined.shared_link);
            let keep = state.reloads;
            let saved = state.active.as_mut().ok_or("Guest retired")?;
            saved.delegation = session.joined.delegation.clone();
            if keep {
                let wire = serde_json::to_string(saved).map_err(|e| e.to_string())?;
                if !storage().is_some_and(|store| store.set_item(SLOT, &wire).is_ok()) {
                    state.reloads = false;
                    state.status = "Temporary guest · memory only".into();
                    clear()?;
                }
            }
        }
        Ok(())
    })
}
