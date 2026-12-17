// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0
//! A block adapter that answers later: the web host runs the guest component in a Worker.
//!
//! The pane calls an adapter in the frame, a Worker cannot answer in the frame, so this
//! adapter sends each distinct request once through a [`Transport`] (JSON text, a Worker
//! message on the web), answers [`AdapterError::Pending`] until the reply is [`deliver`]ed,
//! and then answers from its [`Memo`]. The request is the key, so selecting the same bar
//! again does not ask the guest again, and a reply to an old request never answers a new one.
//!
//! Wire: a request is `{"call": "...", "block": {...}, ...}`; a reply is `{"ok": value}` or
//! `{"err": text}`. Every value is the WIT type's JSON as jco's objects spell it, which
//! [`block_adapter::wit`] reads and writes, so the Worker passes its objects through.
//!
//! [`deliver`]: WorkerAdapter::deliver

use super::adapter::{Lookup, Memo};
use block_adapter::{
    AdapterError, Answer, BlockAdapter, BlockInput, Change, Claim, GuestView, Row, RunResult,
    ViewAsk, attrs, wit,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// Where a request goes: a Worker message on the web, a script in tests.
pub trait Transport {
    /// Send one request. The reply comes back through [`WorkerAdapter::deliver`] with `id`.
    fn send(&self, id: u64, request: &str);
}

struct Shared {
    transport: Box<dyn Transport>,
    next: Cell<u64>,
    memo: RefCell<Memo<String, Result<Value, String>>>,
    inflight: RefCell<HashMap<u64, String>>,
}

/// An adapter whose guest answers asynchronously.
#[derive(Clone)]
pub struct WorkerAdapter {
    claim: Claim,
    shared: Rc<Shared>,
}

impl WorkerAdapter {
    /// Decode the claim a Worker's `describe` returned (`reply` is the `ok` value).
    pub fn claim_from_json(v: &Value) -> Result<Claim, String> {
        wit::Claim::deserialize(v)
            .map_err(|e| format!("The claim did not decode: {e}"))?
            .try_into()
    }

    pub fn new(claim: Claim, transport: impl Transport + 'static) -> Self {
        Self {
            claim,
            shared: Rc::new(Shared {
                transport: Box::new(transport),
                next: Cell::new(1),
                memo: RefCell::new(Memo::default()),
                inflight: RefCell::new(HashMap::new()),
            }),
        }
    }

    /// Record the reply to request `id` (`{"ok": ...}` or `{"err": ...}`). Returns whether it
    /// answered an outstanding request, so the host knows to wake the pane.
    pub fn deliver(&self, id: u64, reply: &str) -> bool {
        let Some(key) = self.shared.inflight.borrow_mut().remove(&id) else {
            return false;
        };
        let answer = match serde_json::from_str::<Value>(reply) {
            Ok(v) if v.get("ok").is_some() => Ok(v["ok"].clone()),
            Ok(v) => Err(v
                .get("err")
                .and_then(Value::as_str)
                .unwrap_or("The adapter refused")
                .to_owned()),
            Err(e) => Err(format!("The adapter's reply did not parse: {e}")),
        };
        self.shared.memo.borrow_mut().answer(key, answer);
        true
    }

    /// Forget every answer (the document was reopened or the adapter replaced).
    pub fn forget(&self) {
        self.shared.memo.borrow_mut().clear();
        self.shared.inflight.borrow_mut().clear();
    }

    fn call<T: DeserializeOwned>(&self, request: Value) -> Answer<T> {
        let key = request.to_string();
        let mut memo = self.shared.memo.borrow_mut();
        let (state, send) = memo.lookup(&key);
        match state {
            Lookup::Fresh(Ok(v)) => {
                return T::deserialize(v).map_err(|e| {
                    AdapterError::Refused(format!("The adapter's reply did not decode: {e}"))
                });
            },
            Lookup::Fresh(Err(e)) => return Err(AdapterError::Refused(e.clone())),
            Lookup::Stale(_) | Lookup::Pending => {},
        }
        if send {
            let id = self.shared.next.get();
            self.shared.next.set(id + 1);
            self.shared.inflight.borrow_mut().insert(id, key.clone());
            self.shared.transport.send(id, &key);
        }
        Err(AdapterError::Pending)
    }
}

impl BlockAdapter for WorkerAdapter {
    fn claim(&self) -> &Claim {
        &self.claim
    }

    fn rows(&self, block: &BlockInput) -> Answer<Vec<Row>> {
        let rows: Vec<wit::Row> =
            self.call(json!({"call": "rows", "block": wit::Block::from(block)}))?;
        Ok(rows.into_iter().map(Row::from).collect())
    }

    fn choices(&self, block: &BlockInput, command: &str) -> Answer<Vec<Change>> {
        let changes: Vec<wit::Change> = self.call(json!({
            "call": "choices", "block": wit::Block::from(block), "command": command,
        }))?;
        Ok(changes.into_iter().map(Change::from).collect())
    }

    fn apply(
        &self,
        block: &BlockInput,
        command: &str,
        changes: &[Change],
    ) -> Answer<BTreeMap<String, String>> {
        let changes: Vec<_> = changes.iter().map(wit::Change::from).collect();
        self.call(json!({
            "call": "apply", "block": wit::Block::from(block), "command": command,
            "changes": changes,
        }))
        .map(attrs)
    }

    fn run(&self, block: &BlockInput, command: &str, arg: &str) -> Answer<RunResult> {
        let result: wit::RunResult = self.call(json!({
            "call": "run", "block": wit::Block::from(block), "command": command, "arg": arg,
        }))?;
        Ok(result.into())
    }

    fn view(&self, block: &BlockInput, ask: &ViewAsk) -> Answer<Option<GuestView>> {
        let view: wit::ViewResult = self.call(json!({
            "call": "view", "block": wit::Block::from(block), "ask": wit::ViewAsk::from(ask),
        }))?;
        view.try_into().map(Some).map_err(AdapterError::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use block_adapter::CommandKind;

    #[derive(Clone, Default)]
    struct Script(Rc<RefCell<Vec<(u64, String)>>>);
    impl Transport for Script {
        fn send(&self, id: u64, request: &str) {
            self.0.borrow_mut().push((id, request.to_owned()));
        }
    }

    fn claim() -> Claim {
        WorkerAdapter::claim_from_json(&json!({
            "class": "fixture", "sourceKey": "fixture", "sourceVersions": [1],
            "pattern": {"label": "P", "default": "xx"},
            "commands": [{"id": "mark", "label": "Mark", "kind": "choice", "arg": null},
                         {"id": "stamp", "label": "Stamp", "kind": "write", "arg": {"label": "T", "default": "s0"}}],
            "views": [{"id": "plain", "label": "Plain"}],
            "example": {"title": "Fixture", "body": "hi\n", "attrs": [{"key": "class", "value": "fixture"}]},
        }))
        .unwrap()
    }

    fn block() -> BlockInput {
        BlockInput {
            class: "fixture".into(),
            body: "one\ntwo\n".into(),
            attrs: BTreeMap::from([("class".into(), "fixture".into())]),
            revision: "r1".into(),
            selected: vec![0],
            pattern: String::new(),
        }
    }

    #[test]
    fn the_claim_decodes_with_fields_commands_views_and_example() {
        let c = claim();
        assert_eq!(c.class, "fixture");
        assert_eq!(c.pattern.unwrap().default, "xx");
        assert_eq!(c.commands[1].arg.as_ref().unwrap().label, "T");
        assert_eq!(c.commands[0].kind, CommandKind::Choice);
        assert_eq!(c.example.unwrap().attrs["class"], "fixture");
        assert!(WorkerAdapter::claim_from_json(&json!({"class": "has space", "sourceKey": "", "sourceVersions": [], "commands": [], "views": []})).is_err());
    }

    #[test]
    fn a_request_is_sent_once_answers_pending_then_from_the_memo() {
        let script = Script::default();
        let adapter = WorkerAdapter::new(claim(), script.clone());
        assert_eq!(adapter.rows(&block()), Err(AdapterError::Pending));
        assert_eq!(adapter.rows(&block()), Err(AdapterError::Pending));
        assert_eq!(script.0.borrow().len(), 1, "the same request is not sent twice");
        let (id, request) = script.0.borrow()[0].clone();
        assert!(request.contains("\"call\":\"rows\""));
        assert!(adapter.deliver(id, r#"{"ok":[{"index":0,"label":"one"}]}"#));
        assert_eq!(
            adapter.rows(&block()).unwrap(),
            vec![Row { index: 0, label: "one".into() }]
        );
        assert_eq!(script.0.borrow().len(), 1, "answered from the memo");
        assert!(!adapter.deliver(id, r#"{"ok":[]}"#), "a late duplicate answers nothing");
    }

    #[test]
    fn a_new_selection_is_a_new_request_and_refusals_are_answers() {
        let script = Script::default();
        let adapter = WorkerAdapter::new(claim(), script.clone());
        let _ = adapter.choices(&block(), "mark");
        let mut other = block();
        other.selected = vec![1];
        let _ = adapter.choices(&other, "mark");
        assert_eq!(script.0.borrow().len(), 2);
        let (id, _) = script.0.borrow()[0].clone();
        adapter.deliver(id, r#"{"err":"Select a leaf block"}"#);
        assert_eq!(
            adapter.choices(&block(), "mark"),
            Err(AdapterError::Refused("Select a leaf block".into()))
        );
        assert_eq!(adapter.choices(&other, "mark"), Err(AdapterError::Pending));
    }

    #[test]
    fn choices_apply_and_run_decode() {
        let script = Script::default();
        let adapter = WorkerAdapter::new(claim(), script.clone());
        let _ = adapter.choices(&block(), "mark");
        let id = script.0.borrow()[0].0;
        adapter.deliver(id, r#"{"ok":[{"index":0,"label":"Row 1","before":null,"after":"x","conflict":false,"useUpdate":true}]}"#);
        let changes = adapter.choices(&block(), "mark").unwrap();
        assert_eq!(changes[0].after, "x");
        assert!(changes[0].use_update);
        let _ = adapter.apply(&block(), "mark", &changes);
        let id = script.0.borrow()[1].0;
        adapter.deliver(id, r#"{"ok":[{"key":"class","value":"fixture"},{"key":"fixture","value":"marked:1"}]}"#);
        assert_eq!(adapter.apply(&block(), "mark", &changes).unwrap()["fixture"], "marked:1");
        let _ = adapter.run(&block(), "stamp", "s1");
        let id = script.0.borrow()[2].0;
        adapter.deliver(id, r#"{"ok":{"tag":"text","val":"done"}}"#);
        assert_eq!(adapter.run(&block(), "stamp", "s1").unwrap(), RunResult::Text("done".into()));
    }

    #[test]
    fn forgetting_makes_the_next_call_a_fresh_request() {
        let script = Script::default();
        let adapter = WorkerAdapter::new(claim(), script.clone());
        let _ = adapter.rows(&block());
        let id = script.0.borrow()[0].0;
        adapter.deliver(id, r#"{"ok":[]}"#);
        assert!(adapter.rows(&block()).is_ok());
        adapter.forget();
        assert_eq!(adapter.rows(&block()), Err(AdapterError::Pending));
        assert_eq!(script.0.borrow().len(), 2);
    }

    #[test]
    fn a_malformed_reply_is_a_refusal_not_a_panic() {
        let script = Script::default();
        let adapter = WorkerAdapter::new(claim(), script.clone());
        let _ = adapter.rows(&block());
        let id = script.0.borrow()[0].0;
        adapter.deliver(id, "not json");
        assert!(matches!(adapter.rows(&block()), Err(AdapterError::Refused(_))));
    }

    #[test]
    fn a_reply_of_another_shape_is_a_refusal() {
        let script = Script::default();
        let adapter = WorkerAdapter::new(claim(), script.clone());
        let ask = ViewAsk {
            mode: "plain".into(),
            width: 640.0,
            selected: Some((0, 1)),
        };
        let _ = adapter.view(&block(), &ask);
        let (id, request) = script.0.borrow()[0].clone();
        assert!(request.contains(r#""selected":[0,1]"#), "{request}");
        adapter.deliver(id, r#"{"ok":{"scene":"AA==","sheet":"AA=="}}"#);
        assert!(matches!(adapter.view(&block(), &ask), Err(AdapterError::Refused(_))));
    }
}
