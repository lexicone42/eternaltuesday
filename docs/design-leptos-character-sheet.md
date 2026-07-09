# Design: Interactive Character Sheet in Leptos

*2026-07-09 — decision recorded in memory (rust-migration-plan): the ttrpg player
portal's interactive sheet goes Leptos (Rust→WASM). This is the design.*

## Architecture: CSR island, not SSR

Leptos has two modes. **We want CSR** (client-side rendered WASM), not SSR:

- The portal is static hosting (S3 + CloudFront) + Lambda APIs. Leptos SSR
  would need a Rust HTML server in the request path (Lambda@Edge or function
  URLs), new cookie/caching complexity, and buys nothing — the sheet is
  auth-gated (no SEO) and inherently interactive after load.
- CSR fits the existing infrastructure exactly: `trunk` builds a
  content-hashed WASM bundle, deployed as static assets under the existing
  immutable-cache rule (hashed filenames — the `_astro/*` slot in our cache
  policy, finally occupied).
- Shape: **island, not SPA takeover.** The portal's static pages stay
  static-generated (eventually by site-gen). The character sheet page ships a
  `<div id="sheet">` plus the WASM bundle; Leptos mounts there. Phase 2 can
  widen to a routed SPA if it earns it.

## The killer feature: one `sheet-model` crate, four consumers

```
sheet-model (serde structs: Character, SessionState, api types)
  ├── site-gen        (static sheet rendering — already exists as models.rs)
  ├── ddb-import      (emits it)
  ├── api lambdas     (cargo-lambda: PATCH /characters/:id/state)
  └── leptos sheet    (WASM: renders + mutates it)
```

The same `Character` struct that renders the static page drives the
interactive one, and the WASM client + Lambda share request/response types.
The `spellSaveDC` class of bug (field-name drift) becomes a **compile error
across the wire**. This is the strongest argument for all-Rust and it only
exists if we resist duplicating the model per consumer.

## State model

- **Base sheet** (Character): fetched once per load; immutable in-session.
- **SessionState**: hp/tempHp, expended slots + pact slots, conditions,
  concentration, death saves, inspiration, counters (rage/ki). All live
  `RwSignal`s inside a `SheetState` context.
- **Sync**: optimistic signal updates → debounced `PATCH` (existing API
  semantics; version counter for last-write-wins) → WebSocket broadcast so
  the GM screen and other viewers update live (the existing WS channel).
- **State machines as plain functions, property-tested** (the microscope
  lesson, applied up front): HP clamped to `0..=max+temp`; death-save
  progression; concentration-drop prompt on damage; slot expenditure never
  exceeds total. Pure `fn(SessionState, Action) -> SessionState` — testable
  without a browser, fuzzable with proptest.

## Auth boundary (hard rule)

The WASM app does **zero auth ceremony**. auth.js keeps the WebAuthn/passkey
login (browser physics); the session cookie (`Domain=.mawframe.ninja`) flows
automatically on `fetch` with `credentials: include`; a 401 redirects to
login. Cedar authorizes server-side as today. Clean seam, no wasm-bindgen
WebAuthn adventures.

## Component tree (port of the 8 Astro sheet components)

`<CharacterSheet>` (context provider, loads Character + SessionState)
→ `<AbilityScores>` `<CombatStats>` (interactive HP ± / temp HP)
→ `<SkillsGrid>` (static) → `<SpellcastingPanel>` (slot checkboxes)
→ `<ConditionsPanel>` (add/remove, concentration) → `<DeathSaves>`
→ `<Counters>` → `<EquipmentSection>` `<FeaturesSection>` (static)

Static subcomponents render from the same maud-adjacent view! macros; only
the stateful ones carry signals.

## The spike (do this FIRST, in eternaltuesday)

Before touching the portal: a standalone Leptos CSR app at
`rusty.eternaltuesday.com/sheet/` rendering **Radek from static JSON** with
working HP buttons, slot checkboxes, conditions, and death saves — no auth,
no API, no WS. Proves: trunk build + deploy-crate pipeline, bundle size
(~150–250 KB gzipped budget), the shared-model ergonomics, and the state
machines. The afterdark repo has the data, the staging site, and the deploy
pipeline already. Portal integration (auth'd API + WS) is phase 2, in the
ttrpg repo, after the chronicles port and the first cargo-lambda land.

## Open questions for the spike

- Leptos current version + trunk toolchain (verify at spike time; don't
  trust this doc's assumptions later than a few weeks)
- Whether `site-gen`'s models.rs extracts cleanly into `sheet-model`
  (it should — it's already the shared schema)
- CSP: WASM needs `script-src 'wasm-unsafe-eval'` on the sheet-serving
  distribution — a deliberate, scoped CSP change to make when the spike lands
