// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use uuid::Uuid;

use super::{AskAnchor, AskKind, AskLine};
use crate::user_agent_decision::UserAgentRequestKey;

/// One Ask's identity for as long as it waits. Never reused within a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AskId(u64);

/// One prompt waiting on a person: what it asks, where it is anchored, the
/// line typed so far, and the last refusal of that line.
#[derive(Clone, PartialEq)]
pub struct Ask {
    pub id: AskId,
    pub anchor: AskAnchor,
    pub kind: AskKind,
    pub line: AskLine,
    /// Why the last answer was not taken, shown under the prompt.
    pub error: Option<String>,
}

/// What an Ask prints names its kind and never its content: a Micron form
/// carries every field the person has filled in, masked ones included.
impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ask")
            .field("id", &self.id)
            .field("anchor", &self.anchor)
            .field("kind", &self.kind.name())
            .field("line", &self.line)
            .field("error", &self.error)
            .finish()
    }
}

impl Ask {
    /// Whether typed or composed text goes into this Ask: its line, or a
    /// sign-in's draft.
    pub fn accepts_text(&self) -> bool {
        match &self.kind {
            AskKind::Decision(decision) => decision.accepts_text(),
            kind => kind.takes_line(),
        }
    }

    /// The typed line as it may be shown: bullets when the kind hides it.
    pub fn presented_line(&self) -> String {
        self.line.presented(self.kind.masked())
    }
}

/// Every waiting Ask, queued first in, first out per anchor, and which
/// anchor's Ask holds the keys.
///
/// The store never decides what an answer does. `resolve`, `reject_focused`
/// and `close_tile` hand the removed Asks back, and the app acts on each
/// one's [`AskKind`] or [`AskKind::rejection`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AskStore {
    next: u64,
    queues: BTreeMap<AskAnchor, VecDeque<Ask>>,
    focus: Option<AskAnchor>,
    /// The anchors that were drawn the last time the app looked (D64), so an
    /// anchor that has just come forward can be told from one that stayed.
    shown: BTreeSet<AskAnchor>,
}

impl AskStore {
    /// Queue `kind` on `anchor` behind whatever already waits there. A web
    /// decision the store already holds (the same engine request) is not
    /// queued twice; its existing id comes back.
    pub fn open(&mut self, anchor: AskAnchor, kind: AskKind) -> AskId {
        if let Some(existing) = kind.request().and_then(|request| self.request_id(request)) {
            return existing;
        }
        let id = AskId(self.next);
        self.next += 1;
        self.queues.entry(anchor).or_default().push_back(Ask {
            id,
            anchor,
            kind,
            line: AskLine::default(),
            error: None,
        });
        id
    }

    /// Queue `kind` on the anchor its own member gives it, or on `window`
    /// when no page asked.
    pub fn open_at_member(&mut self, kind: AskKind, window: usize) -> AskId {
        self.open(kind.anchor(window), kind)
    }

    /// How many Asks this store has ever opened. A change across an action
    /// says the action opened one.
    pub fn issued(&self) -> u64 {
        self.next
    }

    pub fn is_empty(&self) -> bool {
        self.queues.is_empty()
    }

    /// How many Asks wait, over every anchor.
    pub fn len(&self) -> usize {
        self.queues.values().map(VecDeque::len).sum()
    }

    /// The anchors that have an Ask to show, the window first.
    pub fn anchors(&self) -> impl Iterator<Item = AskAnchor> + '_ {
        self.queues.keys().copied()
    }

    /// The Ask `anchor` shows now: the oldest one waiting there.
    pub fn active(&self, anchor: AskAnchor) -> Option<&Ask> {
        self.queues.get(&anchor).and_then(VecDeque::front)
    }

    pub fn active_mut(&mut self, anchor: AskAnchor) -> Option<&mut Ask> {
        self.queues.get_mut(&anchor).and_then(VecDeque::front_mut)
    }

    /// How many Asks wait on `anchor`, the shown one included.
    pub fn queued(&self, anchor: AskAnchor) -> usize {
        self.queues.get(&anchor).map_or(0, VecDeque::len)
    }

    /// `1 of N` for an anchor with more than one Ask waiting.
    pub fn count_label(&self, anchor: AskAnchor) -> Option<String> {
        let queued = self.queued(anchor);
        (queued > 1).then(|| format!("1 of {queued}"))
    }

    /// Every waiting Ask, the window's first, each queue oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &Ask> + '_ {
        self.queues.values().flatten()
    }

    pub fn get(&self, id: AskId) -> Option<&Ask> {
        self.queues.values().flatten().find(|ask| ask.id == id)
    }

    pub fn get_mut(&mut self, id: AskId) -> Option<&mut Ask> {
        self.queues.values_mut().flatten().find(|ask| ask.id == id)
    }

    /// The Ask holding this engine request, wherever it waits.
    pub fn request_id(&self, request: UserAgentRequestKey) -> Option<AskId> {
        self.queues
            .values()
            .flatten()
            .find(|ask| ask.kind.request() == Some(request))
            .map(|ask| ask.id)
    }

    /// Whether page input to `member`'s tile is held back: an Ask on a tile
    /// blocks that tile's page and no other (Claude's reading of D35).
    pub fn blocks_page_input(&self, member: Uuid) -> bool {
        self.queues.contains_key(&AskAnchor::Tile(member))
    }

    /// Give the keys to the Ask shown on `anchor`. False when nothing waits
    /// there.
    pub fn focus(&mut self, anchor: AskAnchor) -> bool {
        if !self.queues.contains_key(&anchor) {
            return false;
        }
        self.focus = Some(anchor);
        true
    }

    /// The anchors the app last found drawn.
    pub fn shown(&self) -> &BTreeSet<AskAnchor> {
        &self.shown
    }

    /// Record which anchors are drawn now.
    pub fn set_shown(&mut self, shown: BTreeSet<AskAnchor>) {
        self.shown = shown;
    }

    /// Take the keys away from any Ask, leaving every Ask pending. This is
    /// all that opening the Omnibar, or focusing anything else, does to the
    /// store (D35).
    pub fn blur(&mut self) -> bool {
        self.focus.take().is_some()
    }

    pub fn focused_anchor(&self) -> Option<AskAnchor> {
        self.focus
    }

    /// The Ask that holds the keys.
    pub fn focused(&self) -> Option<&Ask> {
        self.focus.and_then(|anchor| self.active(anchor))
    }

    pub fn focused_mut(&mut self) -> Option<&mut Ask> {
        let anchor = self.focus?;
        self.active_mut(anchor)
    }

    /// Remove an answered Ask and hand it back. The next Ask on its anchor,
    /// if any, is shown and keeps the focus the answered one had.
    pub fn resolve(&mut self, id: AskId) -> Option<Ask> {
        let anchor = self.get(id)?.anchor;
        let queue = self.queues.get_mut(&anchor)?;
        let index = queue.iter().position(|ask| ask.id == id)?;
        let ask = queue.remove(index)?;
        if queue.is_empty() {
            self.queues.remove(&anchor);
            if self.focus == Some(anchor) {
                self.focus = None;
            }
        }
        Some(ask)
    }

    /// Remove the Ask holding this engine request, as when the engine
    /// withdraws it or its outcome arrives.
    pub fn resolve_request(&mut self, request: UserAgentRequestKey) -> Option<Ask> {
        let id = self.request_id(request)?;
        self.resolve(id)
    }

    /// Escape: remove the focused Ask and hand it back to be rejected. With
    /// no Ask focused this does nothing, whatever is pending (D35).
    pub fn reject_focused(&mut self) -> Option<Ask> {
        let id = self.focused()?.id;
        self.resolve(id)
    }

    /// The tile showing `member` closed: every Ask on it comes back, oldest
    /// first, to be rejected (D35).
    pub fn close_tile(&mut self, member: Uuid) -> Vec<Ask> {
        let anchor = AskAnchor::Tile(member);
        if self.focus == Some(anchor) {
            self.focus = None;
        }
        self.queues
            .remove(&anchor)
            .map(Vec::from)
            .unwrap_or_default()
    }

    /// `window` closed: every Ask anchored to it comes back, oldest first, to
    /// be rejected, as a tile's do when the tile closes.
    pub fn close_window(&mut self, window: usize) -> Vec<Ask> {
        let anchor = AskAnchor::Window(window);
        if self.focus == Some(anchor) {
            self.focus = None;
        }
        self.queues
            .remove(&anchor)
            .map(Vec::from)
            .unwrap_or_default()
    }

    /// Every tile Ask comes back, oldest first per tile, leaving window Asks
    /// where they are: a session being replaced takes its tiles with it.
    pub fn close_all_tiles(&mut self) -> Vec<Ask> {
        let tiles: Vec<Uuid> = self.queues.keys().filter_map(|a| a.member()).collect();
        tiles
            .into_iter()
            .flat_map(|member| self.close_tile(member))
            .collect()
    }

    /// Every Ask `matches` selects comes back, window or tile, oldest first
    /// per anchor, to be rejected. An anchor left empty goes, and the keys
    /// with it.
    pub fn close_matching(&mut self, matches: impl Fn(&Ask) -> bool) -> Vec<Ask> {
        let mut removed = Vec::new();
        for queue in self.queues.values_mut() {
            let (gone, kept): (VecDeque<Ask>, VecDeque<Ask>) =
                std::mem::take(queue).into_iter().partition(&matches);
            *queue = kept;
            removed.extend(gone);
        }
        self.queues.retain(|_, queue| !queue.is_empty());
        if self.focus.is_some_and(|anchor| !self.queues.contains_key(&anchor)) {
            self.focus = None;
        }
        removed
    }

    /// A session is being replaced: every tile Ask comes back, and so does a
    /// place question about the place being left. A rename stays: it names
    /// its session itself (Claude's reading, not ruled).
    pub fn close_for_session_change(&mut self) -> Vec<Ask> {
        self.close_matching(|ask| {
            ask.anchor.member().is_some() || matches!(ask.kind, AskKind::Place(_))
        })
    }

    /// Move one Ask to `window`, behind whatever already waits there. For
    /// an Ask that must outlive its tile (a submission result) rather than be
    /// rejected with it.
    pub fn move_to_window(&mut self, id: AskId, window: usize) -> bool {
        let Some(mut ask) = self.resolve(id) else {
            return false;
        };
        ask.anchor = AskAnchor::Window(window);
        self.queues
            .entry(AskAnchor::Window(window))
            .or_default()
            .push_back(ask);
        true
    }
}
