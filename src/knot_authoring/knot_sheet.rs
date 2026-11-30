// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

pub(crate) const KNOT_SHEET: &str = "\
    .knot-root { background-color: rgb(22, 27, 40); color: rgb(205, 212, 226); } \
    .knot-toolbar { display: flex; background-color: rgb(18, 22, 33); \
                    padding: 6px 10px; } \
    .knot-title { color: rgb(205, 212, 226); font-size: 12px; width: 35%; \
                  white-space: nowrap; overflow: hidden; } \
    .knot-status { color: rgb(140, 153, 176); font-size: 12px; width: 20%; \
                   white-space: nowrap; } \
    .knot-save { color: rgb(232, 150, 40); background-color: rgb(28, 34, 50); \
                 border: 1px solid rgb(52, 62, 86); padding: 3px 10px; } \
    .knot-effect { color: rgb(103, 184, 235); background-color: rgb(28, 34, 50); \
                   border: 1px solid rgb(52, 62, 86); padding: 3px 10px; } \
    .knot-citations { padding: 6px 10px; font-size: 12px; } \
    .knot-citation-toggle { color: rgb(205, 212, 226); background-color: rgb(28, 34, 50); \
                           padding: 2px 8px; margin-bottom: 3px; border: 1px solid rgb(52, 62, 86); } \
    .knot-quote-views { display: flex; gap: 10px; } \
    .knot-citations.compact .knot-quote-views { flex-direction: column; gap: 4px; } \
    .knot-quote-column { flex: 1 1 0px; min-width: 0; } \
    .knot-quote-heading { margin: 2px 0 4px; font-weight: bold; } \
    .knot-quote-tiles { display: flex; height: 74px; background-color: rgb(18, 22, 33); } \
    .knot-quote-share { display: block; min-width: 0; flex-basis: 0px; border: 0; padding: 0; \
                         background-color: rgb(34, 54, 76); color: rgb(229, 237, 247); \
                         box-shadow: inset 0 0 0 1px rgb(64, 87, 110); } \
    .knot-quote-share[aria-pressed=true] { background-color: rgb(34, 79, 109); } \
    .knot-quote-source-title, .knot-quote-share-count { display: block; margin: 2px 5px; \
                                                       white-space: nowrap; overflow: hidden; } \
    .knot-quote-share-count { color: rgb(177, 193, 216); } \
    .knot-quote-wire { display: flex; align-items: center; text-align: left; gap: 4px; width: 100%; \
                       padding: 3px 4px; border: 0; background-color: rgb(22, 27, 40); \
                       color: rgb(163, 208, 243); white-space: nowrap; } \
    .knot-quote-wire[data-reverse-match=true] { color: rgb(246, 196, 117); background-color: rgb(53, 42, 41); } \
    .knot-quote-wire[aria-pressed=true] { box-shadow: inset 0 0 0 1px rgb(102, 162, 208); } \
    .knot-wire-track { display: block; flex: 1 1 0px; height: 1px; background-color: currentColor; } \
    .knot-wire-end { position: relative; margin-right: 3px; } \
    .knot-wire-end::after { content: ''; position: absolute; width: 5px; height: 5px; right: 0; top: -2px; \
        border: solid currentColor; border-width: 1px 1px 0 0; transform: rotate(45deg); } \
    .knot-wire-destination { width: 48%; min-width: 0; } \
    .knot-wire-title { display: block; overflow: hidden; text-overflow: ellipsis; } \
    .knot-citation-range { color: rgb(187, 203, 226); font-size: 11px; } \
    .knot-wire-destination .knot-citation-range { display: block; white-space: normal; } \
    .knot-quote-passages { margin-top: 5px; } \
    .knot-quote-passage-row { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-bottom: 2px; } \
    .knot-passage-range { padding-inline: 4px; } \
    .knot-quote-reverse, .knot-quote-backlink { color: rgb(163, 208, 243); \
        background-color: rgb(28, 34, 50); padding: 3px 8px; border: 1px solid rgb(52, 62, 86); } \
    .knot-saved-citation { min-width: 0; max-width: 100%; padding: 2px 4px; border: 0; \
        color: rgb(163, 208, 243); background-color: transparent; text-align: left; \
        text-decoration: underline; overflow-wrap: anywhere; cursor: pointer; } \
    .knot-quote-reverse { flex: 0 0 auto; max-width: 100%; padding: 2px 6px; } \
    .knot-quote-backlinks { display: flex; flex-wrap: wrap; gap: 4px; margin: 3px 0 5px 6px; } \
    .knot-quote-backlink[aria-disabled=true] { opacity: 0.55; } \
    .knot-quote-reverse[aria-expanded=true], .knot-quote-backlink[aria-pressed=true] { color: rgb(246, 196, 117); } \
    .knot-body { display: flex; } \
    .knot-editor-wrap { width: 70%; min-width: 0; box-sizing: border-box; padding: 10px; overflow: hidden; } \
    .knot-editor-wrap textarea, .knot-editor-wrap [role=textbox][data-cambium-text-value] { color: rgb(218, 224, 236); \
                                 background-color: rgb(25, 30, 44); \
                                 font-size: 13px; white-space: pre-wrap; overflow-wrap: anywhere; \
                                 padding: 10px; border: 1px solid rgb(52, 62, 86); } \
    .knot-readout { width: 30%; min-width: 0; box-sizing: border-box; padding: 10px; color: rgb(172, 183, 204); \
                    font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere; overflow: hidden; } \
    .syntax-heading { color: rgb(240, 179, 94); } \
    .syntax-link { color: rgb(103, 184, 235); } \
    .syntax-strong { color: rgb(235, 239, 247); } \
    .syntax-emphasis { color: rgb(194, 205, 224); } \
    .syntax-codeblock, .syntax-verbatim { color: rgb(141, 207, 160); } \
    .knot-selection { background-color: rgba(42, 76, 118, 0.35); color: rgb(240, 245, 255); }";
