# Release hardening

**Date:** 2026-12-10
**Status (2026-12-12):** plan; R3 forks ruled (D1 to D3) and owners reconciled against `genet`, `inker` and `dramatis`. Split from [the user-agent taxonomy plan](2026-11-02_user_agent_taxonomy_plan.md) by user_agent_taxonomy D7: its O11 and O21 are R1 and R2 here. These rows gate telling people to browse the open web with Turnstone. Implementation not started.

Owner names the repository that builds each seam: Turnstone (host, chrome, settings), Genet (`netfetcher` transport policy), Inker (shared surface vocabulary and adapter forwarding), or the engine. Support counts at the taxonomy plan's four levels: an engine's own certificate page does not close R1 until Turnstone consumes it with evidence. Keys for new decisions: `release_hardening D<n>`.

## Decisions

- **D1. local badware and phishing filter lists by default (Mark, 2026-12-12).** Mark: "Ship whole-list local matching on O14's filter-list engine (zero per-navigation lookups) backed by configurable open badware/phishing list URLs (such as uBlock Badware and URLhaus), enabled by default with an off switch and custom URL setting" (R3 F1). Badware and phishing checks run locally without per-visit network queries or API keys. See R1 and R3.
  Links: area security · draws on user-agent-taxonomy D21 · summary local whole-list badware and phishing matching enabled by default with configurable URLs

- **D2. base release bundles Genet and Scry; Servo and Weld are optional packs (Mark, 2026-12-12).** Mark: "Bundle Genet/Livery and Scry in the base release only, making both Servo and Weld optional installable engine packs tracked by R2 when installed" (R3 F2). The base installer relies on pure-Rust Genet and OS-patched system webviews (`Scry`), while `R2` tracks and enforces security-release cadences for `Servo` and `Weld` (CEF) whenever installed. See R2 and R3.
  Links: area release · summary base release ships Genet and Scry while Servo and Weld are optional packs tracked by R2

- **D3. updater adapts established channels and signed manifests (Mark, 2026-12-12).** Mark: "Thin adapter over OS/package channels and an established signed-release updater (Ed25519/minisign-verified manifests with standard platform installer or Sparkle-class handoff), prohibiting a bespoke update protocol per D90/D13" (R2). Draws on `dramatis/design_docs/2026-12-04_custody_standards_plan.md` section 3 (custody D13, long-runs D90) so Turnstone does not rebuild bespoke update transport. See R2.
  Links: area release · summary updater adapts package channels and established signed-manifest tools without bespoke protocols

## Phases

### R1. Certificate, transport and badware security

The trust mark (`src/browse/trust_mark.rs`) is scheme-only. Genet's `netfetcher` already implements dynamic RFC 6797 `HstsStore` (`genet/components/netfetcher/src/hsts.rs:24-80`, in-memory default without durable host backing or static preload data) and active/passive mixed-content blocking and upgrade (`genet/components/netfetcher/src/fetch/mixed_content.rs:25-53`). `wgpu-scry` exposes server-trust and client-cert auth hooks on WKWebView (`wgpu-scry/scrying/src/wkwebview_producer/nav_delegate.rs:248`), while Inker does not yet forward certificate-error or mixed-content events and Turnstone has neither captive-portal detection nor badware warning pages.

Since 2026-12-23 Graphshell's `session_stores()` (`graphshell/host/crates/system/fetch/src/cookies.rs`), which Turnstone's page actor and blocking handle both clone, remembers HSTS hosts in `netfetcher::InMemoryHsts`. It is process memory only: it ends when the app closes and is not kept per profile.

D1 is built since 2026-12-24 on O14 of the [taxonomy](2026-11-02_user_agent_taxonomy_plan.md): uBlock's badware risks and URLhaus are on from the start, Settings has the switch and takes other addresses, and a page they name shows Turnstone's warning instead of loading. The lists aren't bundled, so the first start is unprotected until they have arrived.

**Owner:** engine and Genet (`netfetcher` TLS validation, durable HSTS store and preload data, mixed-content blocking); Inker (forward certificate-error and mixed-content events); Turnstone (trust mark, certificate and badware warning pages, per-origin exceptions, captive-portal detection, D1 badware list settings). **Ruled:** D1.

**Done when:** the trust mark reflects certificate validity, mixed content and HSTS state rather than scheme alone; Genet's `HstsStore` persists per profile and includes preload coverage; a certificate error on any engine shows a Turnstone error page whose exception is per origin, stored as a facet on the origin node ([taxonomy](2026-11-02_user_agent_taxonomy_plan.md) O10, D5) and revocable there; whole-list badware and phishing protection runs locally on O14's matcher (D1, enabled by default with an off switch and configurable list URLs) and blocks matches behind an explicit Turnstone warning page; a captive portal is detected and offered in its own pane.

### R2. Updates and optional engine packs

No updater exists, and on 2026-12-04 `dramatis:custody D13` (`long-runs D90`) deleted 11,049 lines of bespoke update code (`Luggage`) in favor of thin adapters over established tools. Under D2, the base public release ships `Genet/Livery` and `Scry` (OS-patched webviews), while `Servo` and `Weld` (CEF) distribute as optional installable engine packs whose upstream security releases Turnstone owes when installed.

**Owner:** Turnstone (thin adapter over package channels and established signed-manifest updater, engine-pack lifecycle); engine suppliers (security advisory tracking). **Ruled:** D2, D3.

**Done when:** an installed Turnstone checks for, downloads, verifies the Ed25519/minisign signature of and hands off application and installed engine-pack updates through OS/package channels or an established platform updater adapter (with check frequency a setting and zero bespoke update protocol, D3); the base release bundles `Genet/Livery` and `Scry`, while `Servo` and `Weld` install and update as optional engine packs (D2) with recorded security-release cadences, blocking or retiring an outdated pack release while behind an upstream security fix.

### R3. Open forks (ruled)

**Done when:** closed by D1 to D3.

- **F1.** Ruled 2026-12-12 as D1: ship whole-list local matching on O14's filter-list engine backed by configurable open badware and phishing list URLs, enabled by default with an off switch and custom URL setting.
- **F2.** Ruled 2026-12-12 as D2: bundle `Genet/Livery` and `Scry` in the base public release; distribute `Servo` and `Weld` (CEF) as optional installable engine packs tracked by R2 when installed.

## Findings

- 2026-12-09: the trust mark (`src/browse/trust_mark.rs`) is scheme-only; keyword searches of `turnstone/src` find neither captive portal, safe browsing nor an updater (browser anatomy gap review).
- 2026-12-12: cross-repo search of `genet`, `inker` and `dramatis` verified that `genet/components/netfetcher` already implements dynamic RFC 6797 `HstsStore` (`src/hsts.rs:24-80`, process-local default) and mixed-content upgrade/blocking (`src/fetch/mixed_content.rs:25-53`), while `inker` lacks certificate-error and mixed-content event variants and `dramatis:custody D13` (`2026-12-04_custody_standards_plan.md:73-82`) retired bespoke update infrastructure (`Luggage`).

## Progress

- 2026-12-24: D1 built with O14 of the taxonomy. The rest of R1 and R2 are open.
- 2026-12-10: plan created from taxonomy O11 and O21 (user-agent-taxonomy D7).
- 2026-12-12: D1 to D3 recorded (R3 F1 and F2 plus the D90/D13 updater boundary), and R1/R2 owners reconciled against `genet`, `inker` and `dramatis`.
