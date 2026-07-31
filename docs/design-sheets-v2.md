# Sheets v2 — Making the Afterdark Sheets the Table's Preferred Tool

*Investigation report, 2026-07-31. Synthesized from three adversarially-judged proposals, seven evidence dossiers (codebase reads + web research), and a verification pass that checked every load-bearing claim against the code. Written to be read cold: all file paths are repo-relative to `/Users/bryan/workspace/eternaltuesday`.*

**The one-sentence thesis:** win every at-table minute (reads, writes, rests) where D&D Beyond measurably fails, keep DDB as the build/leveling tool via a sync bridge, and never rebuild its moats.

---

## 1. Why people leave D&D Beyond

Ranked by recurrence in 2025–2026 sources. The top item is the one an in-person phones+TV table can heal completely.

1. **Offline/connectivity failure at the physical table.** Sheets attempted offline hang on an endless load and can stay inaccessible even after reconnecting; the community workaround is pre-emptively forcing airplane mode (DDB forums 121413, 115301, 177353, 161402). During one outage DDB's *official* advice was to export characters to PDF before game night (x.com/DnDBeyond/status/1622014616501977089). This is the incumbent's #1 documented at-table wound.
2. **Monetization escalation.** The 2025 marketplace redesign killed a-la-carte purchases ($2–3 subclasses → mandatory $29.99 books); digital books jumped $24.99 → $39.99; physical-book owners re-buy at near-full price; Master-tier "Drops" can't be shared with the campaign (ComicBook.com, ScreenRant, EN World 718762/671937/719058, DDB forums 196476, 227050).
3. **The 2014→2024 rules migration mess.** Spell pickers show legacy and 2024 duplicates side-by-side and players select wrongly mid-session; 2014 homebrew doesn't migrate (DDB forums 206598, 202283, 204813).
4. **Digital-ownership anxiety.** Book text has been edited server-side ahead of official errata (2024 PHB: Shields, Powerful Build, True Polymorph — EN World 706517); content is a license, not ownership; third-party escape hatches decay (Shard Tabletop's DDB import silently died).
5. **Rigid, partially broken homebrew tooling.** Ammo/custom-resource counters are 5+ year unshipped requests on DDB's own forums (threads 152223, 26374) — players fake arrows as stackable potions.
6. **At-table sheet UX friction.** Documented 30-second mobile sheet loads (thread 239247), mid-game changes not syncing without reinstall (191792), the Manage Spells popup broken on phones (155826). The one *measured* result in the research: a D&D club DM observed digital players distinctly slower than paper players at retrieving saves and slots — "spending quite a lot of time scrolling up and down" while paper players were instant (thread 211753). Reads outnumber writes dozens-to-one at the table; mobile UIs bury the read layer behind tabs and scroll.
7. **Neglected DM tools.** The 2024 encounter calculator is chained to the Maps VTT flow; DMs create fake campaigns to plan in-person encounters (threads 238705, 215302, 230197).
8. **Strategic distrust.** WotC laid off ~90% of the Sigil VTT team three weeks after beta launch (GeekWire, Mar 2025); **Sigil's servers shut down permanently Oct 31, 2026** — three months from now. Tables everywhere are re-evaluating tooling this fall. That's our pitch window.

The session-frequency hierarchy from the play research: **reads >> HP writes > slot/feature writes > conditions/concentration > consumables > death saves/inspiration.** The most-forgotten rules at real tables are concentration checks on damage, reactions, and inspiration — exactly what a state machine plus a shared TV can rescue.

---

## 2. What we already have that DDB can't match

- **A shared, property-tested pure state machine.** `crates/sheet-model` `apply(state, action) -> state` is compiled into both the WASM client and the API Lambda, so rules cannot drift between optimistic UI and server truth. Rules already enforced: temp-HP-absorbs-first, 0-HP breaks concentration, heal-from-0 resets death saves, pact-slot short rest, case-insensitive condition dedupe. `LongRest` and `Revive` are fully implemented and tested — with **zero UI**.
- **Offline-first by construction.** `public/js/livetable.js` persists actions to localStorage (`afterdark-action-queue`) *before* sending, flushes FIFO with exponential backoff, retriggers on `online`/`focus`, does one transparent 401 token refresh, and pauses polling when hidden. The optimistic-echo + reconcile-gated-on-empty-queue contract means the sheet works with zero bars. DDB's top wound is our default behavior.
- **Version-locked writes with a proven second-writer pattern.** One DynamoDB table, condition expression on `version`, 4 retries then 409 (retryable client-side). The flumph Discord bot's `/loot` already writes the treasury via direct DynamoDB using the *same* shared `apply()` and version lock — proof the model crate + condition expression, not the HTTP API, is the real integration contract.
- **The TV.** `GET /api/state` returns every character's `{state, log}` party-wide by design; `/screen` (wall TV) and `/dm` render it. No product DDB ships can use a TV on the wall of this specific room. This is the structural moat: phone as write-remote, TV as always-visible shared read layer, no unlock tax.
- **Git-owned content.** `content/characters/*.md` frontmatter is strict-schema validated (`deny_unknown_fields` in `crates/site-gen/src/models.rs`). The table's data can never be repriced, revoked, or silently errata'd — the documented DDB failure mode.
- **Zero subscription, zero repurchase, no licensing cap.** Third-party apps are legally stuck at SRD content; our data is the players' own imports.

**Known sharp edges (verified, and load-bearing for the roadmap):**
- `livetable.js:134-138` **permanently drops any non-409 4xx** from the queue. A new Action kind hitting a stale server silently destroys a player's queued action. → Standing rule: **every new Action variant deploys server-first** (crates/api before any client). Consider a client guard that parks unknown-kind 400s instead of dropping.
- `patch_one` in `crates/api/src/main.rs` checks only `may_touch` — **no per-action authorization exists. Any owner can self-Revive today** despite sheet-model documenting Revive as GM-only.
- `get_one` (the player-sheet fetch) returns `StateResponse {state, version}` — **no log**. Only `get_all` carries the log, and `/sheet` doesn't call it. Any player-facing feature needing the action feed must extend `StateResponse` or stay client-local.
- Reconcile gate: while a player's offline queue is non-empty, DM edits to their character are invisible on their phone (both poll layers gate on empty queue).
- Rules gaps in `apply()`: damage at 0 HP ticks no death failure, and Heal has no `is_dead` guard — healing a corpse resurrects it.
- The seed step is **put-if-missing** — it can never update existing DynamoDB items.
- Hardcoded: "Hex" as the only concentration option (`crates/sheet/src/main.rs:204`), 8-condition array, fixed ±1/±5 HP buttons (11 damage = 6 taps), "Radek" in the `/sheet` page title.

---

## 3. The unused data goldmine

The frontmatter already holds a nearly complete 5e sheet per PC — parsed, type-checked, rendered nowhere interactive. Exact fields (all validated by `crates/site-gen/src/models.rs`):

| Block | Fields | Example |
|---|---|---|
| `abilityScores` | str/dex/con/int/wis/cha | Hiram 8/13/11/15/16/12 |
| `combat` | ac, speed, initiative, proficiencyBonus, hitDice | Doom AC 18, hitDice "2d10" |
| `savingThrows` | per-ability proficiency booleans | Hiram int+wis |
| `skills` | `Vec<{name, proficient, expertise, bonus}>` — bonuses precomputed by ddb-import | Hiram Perception +5 |
| `senses` | passivePerception (populated); darkvision (**schema exists, unpopulated — Doom is a drow with no darkvision on file**) | 15 / 12 |
| `spellcasting` | ability, **`spellSaveDC`** (exact serde rename — not `spellSaveDc`, a footgun), spellAttackBonus, `spellSlots: Vec<{level,total,expended}>`, `pactSlots` (Radek exercises it), cantrips/preparedSpells/knownSpells/spellbook, ritualCaster | Hiram DC 13, +5, 2×L1 |
| `equipment` | equipped `{slot, item, attuned, mastery}`, mundane `{name, quantity, weight, notes}`, currency pp/gp/ep/sp/cp | Hiram: 19 items, 17gp |

Also sitting unused: `content/spells/` (full text including concentration flags — the natural source for a concentration picker), and the `LongRest`/`Revive` actions themselves.

**Data caveats:** 6 of 9 character files carry `ddbId` (clawd/flumph/marge look like NPCs/mascots, so ~6 real PCs — the sync loop covers essentially the whole party). Spell-slot totals in frontmatter are **hand-maintained** — ddb-import has an explicit multiclass TODO and cannot derive them. And the site-gen seed currently `.sum()`s the per-level slot data into the flat pool (`crates/site-gen/src/main.rs:152`) — the per-level feature is *un-flattening an existing funnel*, not sourcing new data.

---

## 4. The roadmap

### Wave (a): Next-session wins — one server-first API deploy, then client

**1. Per-action authz hook + wire the dormant actions.** *(effort: small)*
- **What:** A `match` on Action kind in `patch_one` (Revive → GM-only) — the prerequisite hook for every gated action later (SetMaxHp, slot totals). Then pure UI wiring: Long Rest button, numeric amount input replacing the fixed ±1/±5 buttons, a real condition picker, GM Revive button on `/dm`, and the "Radek" title fix.
- **Why:** Long Rest ends every session and one-tap rest is a 5+ year unshipped DDB request; 11 damage currently costs 6 taps. Cheapest trust-building win — the table starts believing `/sheet` is complete.
- **Builds on:** `Action::LongRest`/`Revive` + `apply()` fully implemented and property-tested in `crates/sheet-model/src/lib.rs`; dispatch plumbing in `crates/sheet/src/main.rs`; `may_touch`/`is_gm` in `crates/api/src/main.rs`.
- **Note:** once Revive is gated, a non-GM's queued Revive gets 403-dropped by the 4xx rule — acceptable, but it's the first intentional use of that footgun.

**2. Death-spiral + heal-while-dead rules fix.** *(effort: small)*
- **What:** Damage while at 0 HP ticks one death failure; Heal is inert when `is_dead()`. Pure-function changes with obvious new property tests. **No crit flag** — a crit flag changes the `Damage(i32)` wire format for a rare event; crits stay a manual second tap on the failure orb.
- **Why:** Real 5e RAW gaps, embarrassing if a player notices before the platform does. No wire change; brief client/server divergence self-heals since the server is authoritative on reconcile.
- **Builds on:** `apply()` Damage/Heal branches + proptest suite in `crates/sheet-model/src/lib.rs` (verified: Damage branch never touches `death_failures`; Heal has no `is_dead` guard).

**3. Concentration nudge.** *(effort: small; mechanism corrected by verification)*
- **What:** Client-local in the dispatch path — when the player taps Damage while `concentration.is_some()`, show "CON save DC max(10, dmg/2)". Plus a concentration badge on `/screen`, derived from the log `get_all` already ships.
- **Why:** Concentration is the single most-forgotten rule in live 5e and DDB does nothing about it. A DC on the phone plus a badge on the TV makes the whole table enforce it.
- **Builds on:** `concentration` field in SheetState; screen.js's existing log consumption.
- **Cut sub-claim:** DM-dealt damage prompting the *player's* phone does NOT work — `get_one` has no log. Don't build that without extending `StateResponse`.

### Wave (b): The read layer

**4. Combat glance card as static per-slug JSON.** *(effort: medium)*
- **What:** site-gen emits `public/sheet-content/<slug>.json` — AC, initiative, speed, ability mods, save bonuses, skill bonuses, passive perception, spell save DC/attack bonus, named spell lists, read-only gear/coin — with an **imported-at stamp** rendered subtly on the card. `/sheet` fetches it once at boot, cached for offline; `/dm` and `/screen` stat rows read the same file.
- **Why:** This targets the one *measured* place paper beats digital (retrieval speed) with data already imported and type-checked. **Static JSON beat SheetState-denormalization decisively in judging:** (1) the seed is put-if-missing, so denormalized fields would never reach existing DynamoDB items; (2) JSON regenerates on every site deploy — freshness by construction; (3) no wire change, no deploy-ordering hazard; (4) cacheable offline.
- **Builds on:** frontmatter (§3) + site-gen's per-character emit pipeline; the boot flow in `crates/sheet/index.html`.
- **Check before shipping:** visibility filtering — the bot pack filters `Visibility::Public`; this JSON should too, or live under the auth'd path.

**5. TV party board enrichment.** *(effort: medium)*
- **What:** `/screen`: condition chips, concentration badges (pairs with the nudge), death-save pips, and an inspiration star (one serde-defaulted bool + one Action — ride it on the wave-1 server deploy). `/dm`: AC/passive-perception/speed row per character from the glance JSON.
- **Why:** "Passive perception?" is the DM's most-asked question; inspiration is forgotten because it's invisible — a TV badge makes it real. Pure JS rendering over data `get_all` already returns. The TV is the moat.
- **Builds on:** `BoardEntry` scan in `crates/api/src/main.rs`; `crates/site-gen/assets/screen.js`/`dm.js`. Fold in the actText dedup (move it into livetable.js) so new action kinds become a one-file client change.

**6. PWA shell + tested offline guarantee.** *(effort: medium)*
- **What:** Web manifest + service worker caching the Trunk-built shell and last-known state; unlock-to-actionable target under 2 seconds (untested target — measure it); a Playwright test that kills the network mid-queue; then *tell the table* about the guarantee.
- **Why:** DDB's #1 documented failure. The queue and optimistic UI exist — this is the last mile plus marketing.
- **Builds on:** livetable.js queue/backoff/online-retrigger; Trunk build.
- **Sequencing fix from judging:** ship *after* wave-1 wire changes settle, with the SW cache version pinned to the API's action vocabulary — otherwise SW caching vs Trunk's hashed assets can serve stale WASM against a new API (the deploy-ordering hazard in a new costume).

### Wave (c): The long game

**7. DDB re-sync command + ddb-import gap closure.** *(effort: medium; demoted and shrunk by judging)*
- **What:** v1 is a **script, not a product**: re-run ddb-import against each `ddbId`, rewrite frontmatter, redeploy (which refreshes the glance JSON automatically — the big synergy of choosing static JSON). The live-state half shrinks to SetMaxHp/slot-totals as gated GM actions through the wave-1 authz hook, never clobbering live hp/conditions. Rider in the same PR: map darkvision + languages/tools (already in the fetched modifiers map) and item weight/attunement/mastery in ddb-import.
- **Why:** Judo, not competition — the table keeps DDB's genuinely good level-up wizard, and our sheets stop going stale (a stale AC is worse than no AC). Git frontmatter is the durable copy, so a DDB v5 API break strands nothing — it just ends the bridge era.
- **Builds on:** `crates/ddb-import` (proven v5 parser); flumph's `beyond_fetch` + the `/loot` second-writer pattern; 6 characters with `ddbId`.
- **Chained hard to item 4** — glance data without a freshness path rots at the first level-up.

**8. Per-level spell slots + generic per-rest counters.** *(effort: large — the only real schema project)*
- **What:** Replace the flat `slots_total/slots_expended` u8 pool with per-level slots + pact slots, plus generic `Counter {name, max, used, recharge: short|long}` covering rage, bardic inspiration, Channel Divinity, ammo, potions. Short/Long Rest become batch resets. **Must be new action kinds with old `ToggleSlot` kept working** — mutating its semantics is the reverse deploy hazard (old clients' queued toggles against a new server).
- **Why:** The ownership gate — no caster past tier 1 can abandon DDB while the model can't represent 2nd-level slots. The generic counter subsumes ammo/consumables (which is what killed the standalone inventory feature). Custom counters are DDB's oldest unshipped request.
- **Builds on:** seed's per-level data currently `.sum()`'d away at `site-gen/src/main.rs:152`; proptest harness; serde-default additive deploys.
- **Deadline:** real but not urgent — party is ~level 2; 2nd-level slots arrive at character level 3. Weakest link: hand-maintained frontmatter slot data (multiclass TODO) — verify each character by hand at seed time. Don't start it mid-campaign-arc; half-landed, it makes the sheet worse than before.

**Standing rule to institutionalize before wave 1 ships:** every new Action variant deploys server-first (livetable.js drops non-409 4xx permanently); consider parking unknown-kind 400s client-side instead of dropping.

---

## 5. What we deliberately will NOT build

- **Level-up wizard, shopping flows, dice-roll automation, encumbrance.** Unanimous across all three proposals and affirmed in judging. The wizard is DDB's hardest-won moat; physical dice are the point of an in-person table (show the modifier, don't roll); encumbrance is the least-cited praise item in the entire survey.
- **Standalone inventory/currency panel.** Killed. It contradicts the repo's own recorded design intent — the treasury module's doc comment: *"personal loot lives on each player's D&D Beyond sheet; this is the wagon gold."* The read half is three fields in the glance JSON; the live half is exactly item 8's generic counters — building `AdjustCount` now means building it twice. flumph `/loot` already serves the actual treasurer workflow; park the treasury web write path until someone asks.
- **Session chronicle digest.** Killed as a roadmap item. `LOG_KEEP=10` makes it structurally broken — one busy combat exceeds the window per character before session end, so the load-bearing prerequisite is a log-retention redesign nobody scoped. The markdown-notes half needs zero engineering: the collections pattern exists; the DM can start writing `content/sessions/*.md` today.
- **Full spell-text panel, printable spell cards, cast-tap slot spending.** The site already renders spell pages — link to them. Cast-tap couples to the unfinished slot schema and invites build-time drift. The concentration *picker* (character's concentration-flagged spells, one tap) survives as part of the glance-card/spell-list work — Radek's Hex is literally the hardcoded placeholder it replaces.
- **SheetState denormalization as the glance-card mechanism.** The seed can't update existing items; static JSON dominates on every axis (see item 4).
- **Crit flag on Damage (for now).** Wire-format change + server-first deploy for a rare event; a manual second tap on the failure orb covers it.

---

## 6. Open questions for Bryan

1. **Glance JSON visibility:** public `public/sheet-content/*.json` filtered to `Visibility::Public`, or served under the auth'd path? (The bot pack filters; the sheets are behind Cognito anyway — auth'd path is probably simplest.)
2. **The 3 characters without `ddbId`:** the sync loop permanently strands them on manual frontmatter edits. If they're NPCs/mascots (clawd, flumph, marge), fine — confirm that's the intent.
3. **Slot-data trust:** for item 8, hand-verify each character's per-level slots at seed time, or invest in closing ddb-import's multiclass derivation TODO first? (Hand-verify is probably right for 6 PCs.)
4. **Reconcile-gate UX:** before more writers land (GM Revive, sync loop), do you want a visible "DM changed your sheet" indicator, or accept the current invisibility while a player's queue is non-empty?
5. **Client-side 400 parking:** implement the unknown-kind-400 guard in livetable.js, or rely on server-first deploy discipline alone? (The guard is cheap insurance against the platform's sharpest silent-data-loss edge.)
6. **`get_one` and the log:** any appetite for extending `StateResponse` with the log later? It unlocks DM-damage-prompts-player-phone and other feed-driven player features; for now everything is scoped to avoid needing it.
7. **Inspiration:** does the table actually use inspiration? The bool + TV star is nearly free on the wave-1 deploy, but only worth it if the DM will award it.
8. **Timing:** Sigil dies Oct 31, 2026, and tables re-evaluate tooling this fall. Is "waves a+b live by October, pitch the table on 'our sheets are primary'" the target? At hobby pace that means wave (a) is the next couple of evenings.
9. **The habit checkpoint:** after waves (a)+(b), if the table isn't reaching for `/sheet` before DDB during play, stop and ask why before building the long game — the failure mode for hobby platforms is building the roadmap instead of the habit.

---

*Observations worth persisting to memory: (1) `get_one` returns no log — only `get_all` does; two of three proposals assumed otherwise. (2) Choosing static JSON for the read layer is what shrinks the DDB sync loop to a script — the biggest cross-proposal synergy, invisible to each proposal individually. (3) The treasury doc comment records a deliberate scope decision ("personal loot lives on DDB") — future proposals should engage with recorded intent, not just code shape. (4) The serde rename is `spellSaveDC`, not `spellSaveDc` — a real footgun for new serializers. (5) The platform's extension contract is the triple: pure `apply()` in a shared crate + version-locked conditional put + client reconcile gated on `pendingCount()===0` — every feature above is an instance of it.*