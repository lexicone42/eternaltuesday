# Sheets v2 Wave C — Per-Level Slots + Generic Counters: BUILD-READY SPEC

## Decision

**Winner: a hybrid — Design C's typed-slot schema, mirror, and compat bridge, with Design A's name-addressed counter actions and merge-preserving `SetCounters`, and A's Short Rest button relocation.**

Judging notes (what each design lost on):

- **Design A** (counters only, defer slots) fails the stated wave-c goal. It's the best counter design of the three (name addressing, merge-preserve), but it schedules a *second* schema migration for exactly the two characters (Hiram, Rhylfryn) whose level-3 is the nearest hard deadline — and Hiram's slot pool is *already wrong today*. Deferring the hard part buys nothing: the mirror/bridge work is needed eventually and is cheapest while every PC has exactly one slot pool.
- **Design B** (slots-as-counters) survives serde attack but loses on shape: `Group::Slot(u8)` produces a mixed externally-tagged enum on the wire (`"feature"` vs `{"slot":1}`), the "uniformity" claim dies at `remirror()` anyway, and typed slot data that frontmatter *already has* (`SpellSlot{level,total,expended}`, `PactSlots{level,total,expended}` in models.rs) gets laundered through a stringly `id: "slot1"` convention. A future "cast Bless at 2nd level" tap wants typed slots.
- **Design C** wins on schema and compat (the flat-equivalence proptest is the only executable form of the "ToggleSlot must not mutate" rule) but loses two sub-decisions: `UseCounter{index, n: i32}` is index-addressed (queued offline action + GM reorder = wrong counter hit; the codebase's own `RemoveCondition(usize)` is a known wart, don't clone it) and signed `n` makes the DM feed unreadable. It also leaves Short Rest inside SlotsPanel, which hides it from Grozz — the slotless character whose Second Wind is the single biggest short-rest beneficiary. B/C's "pick one migration writer, don't build both" is resolved here: **direct-DynamoDB one-time writer in `deploy`** (already holds DDB creds from `seed-states`; no GM-token plumbing), with **level-ups thereafter via GM PATCH actions** (audit-logged).

All three correctly reject binary `recharge: short|long` (Second Wind, Wild Shape, and both Channel Divinities are "regain ONE on short, ALL on long") and correctly exclude torches/oil/lamps (darkness-model singleton is the burn authority; per-character counters would double-count across unlinked writers).

---

## 1. Schema — `crates/sheet-model/src/lib.rs`

All new fields additive + `#[serde(default)]`. All six live DynamoDB items (JSON string in the `state` attribute) keep parsing; `parse_item` never turns into a 404. Old WASM clients ignore unknown keys (no `deny_unknown_fields` on `SheetState`).

### New types

```rust
/// One spell-slot level: "3 first-level slots, 1 expended".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotLevel {
    pub level: u8,          // 1..=9
    pub total: u8,
    #[serde(default)]
    pub expended: u8,       // invariant: expended <= total
}

/// Warlock pact magic: N slots, all one level, short-rest recharge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PactSlots {
    pub level: u8,          // slot level (stays total=2, level 1->2 for Radek at L3)
    pub total: u8,
    #[serde(default)]
    pub expended: u8,
}

/// When a counter's uses return. FROZEN once shipped: these serialize into
/// per-item action logs via SetCounters, and parse_log silently wipes the
/// DM feed on any deserialization failure. Extend only by APPENDING variants,
/// and any extension is itself a server-first deploy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Recharge {
    /// All uses on a long rest (Lay on Hands, Divine Smite, Magical Cunning,
    /// Faerie Fire, Dreadful Strike, Steps of the Fey).
    #[default]
    Long,
    /// All uses on a short OR long rest (Action Surge, superiority dice).
    ShortAll,
    /// ONE use on a short rest, all on a long rest — the dominant 2024
    /// pattern (Second Wind, Wild Shape, both Channel Divinities).
    ShortOne,
    /// Rests never refill: consumables (potions, holy water, ammo).
    None,
}

/// A named use/point pool. `max` is uses for most, POINTS for Lay on Hands.
/// Torches, oil, and lamps are deliberately NOT counters — the darkness
/// clock singleton (crates/darkness-model) is the burn authority for those.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Counter {
    pub name: String,       // display + address key; case-insensitive unique
    pub max: u8,
    #[serde(default)]
    pub used: u8,           // invariant: used <= max
    #[serde(default)]
    pub recharge: Recharge,
}
```

### `SheetState` diff

Legacy flat fields are **kept forever** (old-client mirror + queued-action bridge); three fields appended:

```rust
     #[serde(default)]
     pub slots_total: u8,        // now: legacy MIRROR (sum of totals) once migrated
     #[serde(default)]
     pub slots_expended: u8,     // legacy MIRROR (sum of expended)
     #[serde(default)]
     pub short_rest_slots: bool, // MIRROR: pact.is_some() && spell_slots.is_empty()
     ...
     #[serde(default)]
     pub concentration: Option<String>,
+    /// Typed per-level slots. Empty AND pact None = legacy sheet: the flat
+    /// fields above are authoritative and old code paths run unchanged.
+    #[serde(default)]
+    pub spell_slots: Vec<SlotLevel>,
+    #[serde(default)]
+    pub pact: Option<PactSlots>,
+    /// Generic feature/consumable counters (never torches/oil/lamps).
+    #[serde(default)]
+    pub counters: Vec<Counter>,
 }
```

`SheetState::new` gains `spell_slots: Vec::new(), pact: None, counters: Vec::new()`.

### Authority rule + mirror

```rust
impl SheetState {
    pub fn is_migrated(&self) -> bool {
        !self.spell_slots.is_empty() || self.pact.is_some()
    }
}

/// Called at the END of every apply() arm that touches slots or rests, and by
/// SetSlots. On a legacy sheet: no-op. On a migrated sheet: flat fields become
/// a pure function of the typed fields — old cached WASM clients and doctor's
/// "slots e/t" line keep rendering correct totals with zero changes.
fn sync_legacy_mirror(s: &mut SheetState) {
    if !s.is_migrated() { return; }
    let totals = s.spell_slots.iter().map(|l| l.total)
        .chain(s.pact.iter().map(|p| p.total))
        .fold(0u8, |a, b| a.saturating_add(b));
    let expended = s.spell_slots.iter().map(|l| l.expended)
        .chain(s.pact.iter().map(|p| p.expended))
        .fold(0u8, |a, b| a.saturating_add(b));
    s.slots_total = totals;
    s.slots_expended = expended;
    s.short_rest_slots = s.pact.is_some() && s.spell_slots.is_empty();
}
```

---

## 2. Actions

Appended to the existing adjacently-tagged enum (`#[serde(tag = "kind", content = "value", rename_all = "snake_case")]`). **No existing variant is renamed, removed, or reshaped** — per-item logs store full serialized Actions and `parse_log` returns empty (silently wiping the DM feed) on any failure.

```rust
    /// Toggle pip `index` (0-based) within spell level `level`. Same
    /// contiguous-fill idiom as ToggleSlot, scoped to one level's pool.
    ToggleSlotLevel { level: u8, index: u8 },
    /// Toggle pact-slot pip i (contiguous-fill over the pact pool).
    TogglePactSlot(u8),
    /// Spend n uses/points of the named counter (clamped at max).
    /// Unknown name = silent no-op (never a 4xx; queued actions can't wedge).
    SpendCounter { name: String, #[serde(default = "one_u8")] n: u8 },
    /// Regain n uses/points (clamped at 0 used). Unknown name = no-op.
    RestoreCounter { name: String, #[serde(default = "one_u8")] n: u8 },
    /// GM-only (API-enforced): replace slot structure. Preserves current
    /// expended per matching level (clamped to new total) — a mid-day
    /// level-up must not refund slots. Sorts by level, drops total==0 and
    /// duplicate levels, clamps expended <= total. Calls sync_legacy_mirror.
    SetSlots { spell_slots: Vec<SlotLevel>, #[serde(default)] pact: Option<PactSlots> },
    /// GM-only: replace the counter LIST. Merge-preserving: a counter whose
    /// name case-insensitively matches an existing one KEEPS its current
    /// `used` (clamped to new max) — so a GM redefinition racing a player's
    /// SpendCounter through the RMW retry loop cannot silently refund the
    /// spend. Trims names; drops empties and case-insensitive duplicates.
    SetCounters(Vec<Counter>),

fn one_u8() -> u8 { 1 }
```

### Wire examples (pin these in tests)

```json
{"kind":"toggle_slot_level","value":{"level":1,"index":2}}
{"kind":"toggle_pact_slot","value":1}
{"kind":"spend_counter","value":{"name":"Second Wind"}}
{"kind":"spend_counter","value":{"name":"Lay on Hands","n":4}}
{"kind":"restore_counter","value":{"name":"Wild Shape","n":1}}
{"kind":"set_slots","value":{"spell_slots":[{"level":1,"total":4,"expended":0},{"level":2,"total":2,"expended":0}],"pact":null}}
{"kind":"set_slots","value":{"spell_slots":[],"pact":{"level":1,"total":2,"expended":0}}}
{"kind":"set_counters","value":[{"name":"Second Wind","max":2,"used":0,"recharge":"short_one"},{"name":"Action Surge","max":1,"used":0,"recharge":"short_all"},{"name":"Potion of Healing","max":1,"used":0,"recharge":"none"}]}
```

### `apply()` semantics

**`ToggleSlotLevel { level, index }`** — find the `SlotLevel` with that level (no-op if absent). Within its pool: `boundary = total - expended`; `index >= total` → no-op; `index >= boundary` → `expended -= 1` (saturating); else if `expended < total` → `expended += 1`. Then `sync_legacy_mirror`.

**`TogglePactSlot(i)`** — same math over `pact` (no-op if `None`). Then remirror.

**`ToggleSlot(i)` — legacy arm + bridge (THE compat centerpiece):**
- If `!is_migrated()`: today's code runs **byte-for-byte unchanged**.
- If migrated: compute flat `total`/`expended` (the mirror values); run the EXACT legacy decision — `i >= total` → no-op; `boundary = total - expended`; `i >= boundary` → **recover** one: decrement `expended` on the lowest `level` with `expended > 0`, checking leveled slots first, then pact; else → **expend** one: increment `expended` on the lowest level with free capacity, leveled first, then pact. Then remirror. Deterministic, symmetric (a mis-tap-then-undo round-trips), and observationally identical to legacy through the flat view — proven by proptest, not by comment.

**`ShortRest`** — batch reset:
```rust
if let Some(p) = &mut s.pact { p.expended = 0; }
if !s.is_migrated() && s.short_rest_slots { s.slots_expended = 0; }  // legacy branch, verbatim
for c in &mut s.counters {
    match c.recharge {
        Recharge::ShortAll => c.used = 0,
        Recharge::ShortOne => c.used = c.used.saturating_sub(1),
        Recharge::Long | Recharge::None => {}
    }
}
sync_legacy_mirror(&mut s);
```

**`LongRest`** — keeps the `is_dead()` early return (a corpse's counters do not recharge) and every existing reset (`hp=max_hp`, `temp_hp=0`, death saves 0, `concentration=None`, `slots_expended=0`), plus:
```rust
for l in &mut s.spell_slots { l.expended = 0; }
if let Some(p) = &mut s.pact { p.expended = 0; }
for c in &mut s.counters {
    if c.recharge != Recharge::None { c.used = 0; }   // potions survive the night
}
sync_legacy_mirror(&mut s);
```

**`SpendCounter`/`RestoreCounter`** — case-insensitive name find; `used = min(max, used + n)` / `used = used.saturating_sub(n)`; unknown name = no-op.

**`SetSlots`/`SetCounters`** — replace-with-preserve as documented in the enum comments above; both idempotent (safe to re-send); both end with remirror (`SetCounters` doesn't need it but calling it is harmless and uniform).

### Authorization — `crates/api/src/main.rs` `action_allowed` (line 177, the designated hook; its comment already promises "slot totals")

```rust
match action {
    Action::Revive if !claims.is_gm() => Err("the DM decides who returns"),
    Action::SetSlots { .. } if !claims.is_gm() => Err("slot totals are the DM's ledger"),
    Action::SetCounters(_) if !claims.is_gm() => Err("counter definitions are the DM's ledger"),
    _ => Ok(()),
}
```

`ToggleSlotLevel`/`TogglePactSlot`/`SpendCounter`/`RestoreCounter` are player actions — existing `may_touch` ownership covers them. `apply()` stays who-agnostic. No other API changes.

---

## 3. site-gen changes

**`crates/site-gen/src/models.rs`** — `Character` (which is `deny_unknown_fields`) gains, at character level (NOT under `spellcasting` — Grozz has counters but no spellcasting block):

```rust
#[serde(default)]
pub counters: Vec<CounterDef>,

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CounterDef {
    pub name: String,
    pub max: u8,
    #[serde(default)]
    pub recharge: sheet_model::Recharge,   // reuse the model enum — zero drift
}
```

This MUST land in the same commit as any frontmatter `counters:` blocks or every build fails (`deny_unknown_fields`).

**`crates/site-gen/src/main.rs:148–155`** — replace the flattening with typed derivation + mirror:

```rust
if let Some(sc) = &c.spellcasting {
    if let Some(p) = &sc.pact_slots {
        st.pact = Some(sheet_model::PactSlots { level: p.level, total: p.total, expended: 0 });
    } else {
        st.spell_slots = sc.spell_slots.iter()
            .map(|s| sheet_model::SlotLevel { level: s.level, total: s.total, expended: 0 })
            .collect();
    }
}
st.counters = c.counters.iter().map(|d| sheet_model::Counter {
    name: d.name.trim().to_string(), max: d.max, used: 0, recharge: d.recharge,
}).collect();
sheet_model::sync_legacy_mirror(&mut st);   // export the fn pub(crate)->pub for this
```

(Make `sync_legacy_mirror` a `pub fn` so seed and API can never disagree on the mirror.)

**Validation (enforced, not remembered):** during seed derivation, error the build if any counter name case-insensitively matches `torch|oil|lamp` — the darkness singleton owns those. Message: `"'{name}' belongs to the darkness clock, not a character counter"`.

**Frontmatter (same PR):**
- `content/characters/hiram.md`: `spellSlots` total 2 → 3 (live data bug: 2024 Druid 2 = 3 first-level slots). **Player-visible buff — DM announces it as errata at the table.**
- `counters:` blocks (camelCase):
  - `grozz.md`: Second Wind max 2 `shortOne`… *(wire values are snake_case strings: `recharge: short_one`)* — Second Wind 2/`short_one`, Action Surge 1/`short_all`, Potion of Healing 1/`none`, Healer's Kit 10/`none`
  - `hiram.md`: Wild Shape 2/`short_one`, Potion of Healing 1/`none`
  - `doom.md`: Lay on Hands 10/`long`, Divine Smite 1/`long`, Potion of Healing 2/`none`
  - `radek.md`: Magical Cunning 1/`long`
  - `rhylfryn.md`: Holy Water 1/`none`
  - `gloomy.md`: none yet (Dreadful Strike is L3; bolts are an unquantified data gap — defer ammo)

---

## 4. Migration — reaching the six live items

Seeding (`deploy seed-states`, `attribute_not_exists(slug)`) can NEVER touch live items. The one-time writer is a new **`deploy migrate-sheets`** subcommand in `crates/deploy` (already compiles `sheet_model`, already holds DDB creds — no GM-token plumbing):

For each PC in the regenerated `target/character-seed.json`:
1. `get_item` → `parse_item` the live state.
2. **If `state.is_migrated()` → SKIP** (idempotent, rerunnable, partial-failure-safe).
3. Copy `spell_slots`/`pact`/`counters` from the seed into the LIVE state (preserving live hp/temp/conditions/concentration/death saves untouched).
4. Carry usage forward: map live `slots_expended` into the typed pool — each PC has exactly ONE pool today, so the mapping is exact (Radek → `pact.expended`, others → their single `SlotLevel.expended`, clamped to new total — covers Hiram's 2→3 bump). Run post-long-rest and this is 0 anyway.
5. `sync_legacy_mirror`.
6. `put_item` with `condition_expression "version = :v"`, `version+1`, `updated_by = "migrate"`, **log attribute left untouched** (no feed flush; doctor + git are the audit trail).

**Level-ups after migration are GM PATCH actions, not deploys:** add `scripts/gm-sheet.sh` (curl PATCH `/api` sheet endpoint with GM bearer, one action JSON arg). Rhylfryn L2 → one `set_counters` adding Channel Divinity 2/`short_one`. L3 wave → `set_slots` (Hiram/Rhylfryn 4×1st+2×2nd; Doom/Gloomy 3×1st; Radek pact level 1→2, total stays 2) + `set_counters` (subclass features, Drow Faerie Fire). Grozz's EK-vs-Battle-Master stays undecided — `SetSlots` covers either; nothing hardcodes him slotless. Update frontmatter in parallel purely for future-seed parity.

---

## 5. UI changes per file

**`crates/sheet/src/state.rs`** — re-export grows: `pub use sheet_model::{Action, Counter, PactSlots, Recharge, SheetState, SlotLevel, apply};`

**`crates/sheet/src/main.rs`:**
1. **`SlotsPanel`** forks on `is_migrated()`:
   - *Migrated:* one pip row per `SlotLevel`, labeled by ordinal (`"1st"`, `"2nd"`), contiguous-fill per row (`boundary = total - expended`), click → `ToggleSlotLevel{level, index}`. Pact row visually distinct (own class, label `"Pact (1st)"` from `pact.level`, short-rest glyph), click → `TogglePactSlot(i)`.
   - *Legacy:* today's flat row **byte-for-byte** (`ToggleSlot(i)`) — a new client renders an un-migrated sheet correctly, making deploy ordering forgiving.
   - Visibility: `slots_total > 0 || is_migrated()`.
   - **Short Rest button REMOVED from this panel** (see 3).
2. **NEW `CountersPanel`** below SlotsPanel, hidden when `counters.is_empty()`. Per counter: name + recharge glyph (🌙 long, ↻ short_all, ↻¹ short_one, nothing for none), then:
   - `max <= 6`: pip row; clicking a FULL pip → `SpendCounter{name, n:1}`, an EMPTY pip → `RestoreCounter{name, n:1}` (client picks direction, server clamps — no new contiguous-fill invariant invented).
   - `max > 6` (Lay on Hands 10, Healer's Kit 10): `"X / max left"` numeric with the existing `take_amount` amount-box idiom + Spend/Undo buttons → `SpendCounter/RestoreCounter{n}`.
3. **`RestPanel`** gains the Short Rest button beside Long Rest. Load-bearing: SlotsPanel hides for slotless Grozz, whose Second Wind/Action Surge are the party's biggest short-rest value. Short Rest stays single-click (restores only); Long Rest keeps arm-then-confirm (4s auto-disarm). Hint: `"short rest: pact slots return, some abilities recover a use · long rest: everything"`.
4. Every dispatch stays optimistic local `apply()` + `sheet_enqueue`; the 1500ms reconcile (gated on empty queue) needs **zero changes**. `public/js/livetable.js`: **zero changes** (queue is action-shape-agnostic).

**`crates/site-gen/assets/dm.js`** — formatter switch (line 15) gains cases: `toggle_slot_level` → `` `toggled a level-${v.level} slot` ``, `toggle_pact_slot` → `'toggled a pact slot'`, `spend_counter` → `` `spent ${v.name}${v.n>1?` ×${v.n}`:''}` ``, `restore_counter` → `` `regained ${v.name}` ``, `set_slots` → `'redefined spell slots'`, `set_counters` → `'redefined counters'`. The existing `default: return a.kind` fallback stays (it is the anti-blank-feed guard). Board slot display keeps reading the mirror — unchanged. Optional: read-only counter chips per character (`"SW 1/2 · AS 1/1"`).

**`crates/doctor/src/main.rs`** (~line 251) — existing `slots {e}/{t}` line keeps working off the mirror; append a typed summary when migrated (`"L1 1/3 L2 0/2 pact 0/2"`) and counter chips (`"SW 1/2, LoH 6/10"`).

---

## 6. Deploy sequence (one batch, per batch-push discipline)

1. **Land everything in one PR:** sheet-model (types, fields, 6 actions, bridge, `sync_legacy_mirror`, tests), api (`action_allowed` arms), site-gen (models.rs `CounterDef` + typed seed derivation + torch-name validation), frontmatter (hiram fix + counters blocks), sheet WASM (panel fork + CountersPanel + Short Rest move), dm.js formatter cases, doctor printout, `deploy migrate-sheets`, `scripts/gm-sheet.sh`.
2. **`cargo test` is the gate** — especially the flat-equivalence and mirror-consistency proptests (drift guard for all three compiled consumers).
3. **Deploy api FIRST, site sync same run** (standing CI rule — api code before site sync). At this instant: server understands all new kinds; all six items still legacy-shaped; mirror sync is a no-op on legacy sheets; old clients see zero behavior change; queued old `toggle_slot`/`short_rest`/`long_rest` hit legacy arms bit-for-bit. New clients can't 422 against an old server because the server always deploys first (livetable.js permanently drops non-409 4xx — this ordering is what makes that rule safe).
4. **Soak before migrating:** doctor shows all 6 items parsing; one smoke `ToggleSlot` round-trip confirms the NEW Lambda is the only writer. This matters because `patch_one` re-serializes the full parsed struct — a stale OLD Lambda writing after migration would silently strip `spell_slots`/`pact`/`counters`. **After step 5, api rollback is destructive; the only safe direction is roll-forward** (if forced, re-run `migrate-sheets` after re-deploying — usage counts since the strip are lost, hence post-long-rest timing).
5. **Between sessions, immediately after a long rest** (all expended = 0, carry-forward trivially correct), **before Rhylfryn's level-2** (his Channel Divinity is the earliest don't-land-mid-arc deadline): run `deploy migrate-sheets`. Verify with doctor: Hiram L1 0/3, Radek pact 0/2, Doom/Gloomy/Rhylfryn L1 0/2, Grozz no slots + 4 counters; mirrors match.
6. **Table-edge verification:** one `ToggleSlotLevel` on Hiram, one `TogglePactSlot` on Radek, one `SpendCounter` (Grozz Second Wind), one `ShortRest` (Second Wind 2 used → 1 used; Action Surge → 0), one armed `LongRest` (potions stay spent), DM feed renders all new kinds.
7. **Ongoing:** level-ups via `scripts/gm-sheet.sh` `set_slots`/`set_counters` — no deploys, no reseeds, ever again.

---

## 7. Test list

### Property tests (extend `sheet-model` — never weaken; existing invariants and `arb_action` cases all stay)

1. **Extended `arb_action`:** all six new variants, including unknown counter names, `n` up to > max, out-of-range `index`, absent `level`s, `SetSlots` with duplicate/zero levels, `SetCounters` with duplicate/whitespace names.
2. **Extended invariants under 300-action sequences, from BOTH a legacy start (`slots_total=3`, exactly today's test) AND a migrated start (multi-level + pact + counters):** every `SlotLevel.expended <= total`; `pact.expended <= pact.total`; every `Counter.used <= max`; counter names case-insensitively unique; all existing invariants (hp range, temp>=0, death<=3, no-conc-at-0, dead⇒hp0, unique conditions, `slots_expended <= slots_total`).
3. **Mirror consistency:** after every apply, `is_migrated()` ⇒ flat fields exactly equal the recomputed mirror. (The mirror's only guard — this test is load-bearing.)
4. **ToggleSlot flat-equivalence** (the "semantics must not mutate" rule as code): for arbitrary migrated states and arbitrary `i`, `ToggleSlot(i)` observed through `(slots_total, slots_expended)` equals legacy apply on the equivalent flat sheet.
5. **JSON round-trip** with new fields populated (`PartialEq` full-state equality).
6. **SetCounters merge-preserve under interleaving:** `SetCounters` never increases any name-matched counter's available uses beyond preserving `used` (the RMW-race refund bug pinned as a property).

### Compat tests (fixture-based, in `sheet-model` and `api`)

7. **Old-shape state JSON literal** (exact live shape: no `spell_slots`/`pact`/`counters` keys) parses; new fields default empty; `is_migrated()` false; applying each OLD action kind produces byte-identical results to the pre-change behavior (golden expectations).
8. **Forward-ignore:** a test-local `OldSheetState` struct (old fields only) parses NEW-shape JSON (proves old cached clients keep deserializing).
9. **Wire pins:** each new action's exact JSON (the examples in §2) round-trips `Action`; each OLD kind's wire literal (`{"kind":"toggle_slot","value":2}`, `{"kind":"short_rest"}`, …) still parses — log-history guard.
10. **Log compat:** a `Vec<LogEntry>` JSON containing old kinds AND new kinds parses; api's `parse_log` returns it non-empty.

### Named unit tests

- `short_rest_only_for_pact_casters` — **passes verbatim, unmodified**.
- `long_rest_restores_everything` — **passes verbatim**; extended sibling asserts typed pools and counters reset.
- `short_rest_regains_one_for_short_one` (Second Wind 2 used → 1).
- `short_rest_regains_all_for_short_all` (Action Surge).
- `short_rest_restores_pact_but_not_leveled_slots`.
- `long_rest_never_refills_consumables` (`Recharge::None`).
- `dead_counters_do_not_recharge` (LongRest on a dead sheet is still identity).
- `toggle_slot_bridge_expends_lowest_level_first` / `recovers_lowest_expended_level` / `pact_last`.
- `set_slots_preserves_expended_clamped` (mid-day level-up doesn't refund).
- `set_counters_preserves_used_by_name_case_insensitive`.
- `spend_counter_unknown_name_is_noop`; `lay_on_hands_spend_clamps` (`n:4` twice then `n:4` → 10 used, not overflow).
- site-gen: seed derivation emits typed pools + correct mirror for Radek (pact) and Hiram (3×1st); torch/oil/lamp counter name fails the build.

---

## 8. DO NOT DO

1. **Do NOT rename, remove, or reshape any existing `Action` variant, or any `Recharge` variant once shipped.** Per-item logs store full serialized Actions; `parse_log` silently blanks the DM feed on failure. Extend enums by appending only, and any extension is itself a server-first deploy.
2. **Do NOT touch the legacy `ToggleSlot` arm's math** (`boundary = slots_total - slots_expended`) or the mirror fields' meaning. `slots_total`/`slots_expended`/`short_rest_slots` are permanent residents — never delete them "later"; cached clients and the bridge depend on them.
3. **Do NOT create torch, oil, or lamp counters** — the darkness-model singleton is the party's burn authority; a per-character copy double-counts with zero writer linkage. Enforced at seed time by the site-gen name check; GM discipline covers `SetCounters` at runtime. (Separate DM decisions, NOT this wave: Hiram's 10 torches/2 oil are missing from the darkness pool; Rhylfryn's second lamp violates the one-lamp invariant — reconcile via darkness `AddTorches`/`AddOil`.)
4. **Do NOT run `migrate-sheets` before confirming the new api build is the only writer**, and do NOT roll back the api after migration — an old Lambda's full-struct re-serialize strips the new fields on its next write. Roll forward.
5. **Do NOT deploy site before api** (standing rule) — livetable.js permanently drops non-409 4xx, so a new client against an old server silently loses player actions.
6. **Do NOT land frontmatter `counters:` keys and the models.rs change in separate commits** — `deny_unknown_fields` fails every build in between.
7. **Do NOT address counters by index anywhere** (actions, UI, scripts). Name-addressed, case-insensitive, unknown = no-op. Treat a counter RENAME like a schema change (it orphans queued spends silently).
8. **Do NOT weaken or delete existing property tests** — extend them. The proptest suite is the anti-drift contract between the WASM sheet, the api Lambda, and seed.
9. **Do NOT hardcode Grozz as slotless** — Eldritch Knight is still on the table; `SetSlots` must work on him.
10. **Do NOT build a second migration writer.** `deploy migrate-sheets` (direct-DDB, version-locked, skip-if-migrated) is the one-time path; all subsequent slot/counter changes go through GM `set_slots`/`set_counters` PATCH actions.
11. **Do NOT land mid-arc.** The window is between sessions, post-long-rest, before Rhylfryn's level 2 — schedule it, don't assume it.
12. **Do NOT let the Hiram 2→3 slot fix ship silently** — it's player-visible errata; one DM sentence at the table turns it from "bug?" into "buff".

---

*Worth remembering (for MEMORY.md): the torch/oil/lamp-counter exclusion is a standing rule, not a one-time call — darkness-model owns the party light economy, and any future "inventory counters from equipment frontmatter" wave would reintroduce the double-entry conflict by accident. Also: `sync_legacy_mirror` is exported specifically so seed and api compute the mirror with the same code — never reimplement it.*
