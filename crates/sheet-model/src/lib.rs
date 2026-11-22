//! The character-sheet state machine — the single source of truth for the
//! rules, compiled into every consumer so they cannot drift:
//!
//! - the WASM sheet (`crates/sheet`) applies actions optimistically,
//! - the API Lambda (`crates/api`) applies them authoritatively before persist,
//! - seeding derives an initial state from imported content.
//!
//! Every mutation flows through `apply(state, action)`. It is a pure function:
//! testable and property-testable without a browser or a network.

use serde::{Deserialize, Serialize};

/// One spell-slot level: "3 first-level slots, 1 expended".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotLevel {
    pub level: u8, // 1..=9
    pub total: u8,
    #[serde(default)]
    pub expended: u8, // invariant: expended <= total
}

/// Warlock pact magic: N slots, all one level, short-rest recharge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PactSlots {
    pub level: u8, // slot level (total stays 2, level 1->2 for Radek at L3)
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
    /// All uses on a long rest (Lay on Hands, Divine Smite, Magical Cunning).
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
    pub name: String, // display + address key; case-insensitive unique
    pub max: u8,
    #[serde(default)]
    pub used: u8, // invariant: used <= max
    #[serde(default)]
    pub recharge: Recharge,
}

/// Everything a live sheet tracks. The static maxes (max_hp, slots_total) ride
/// with the mutable state so a persisted item is self-describing — the API
/// needs no content lookup to validate an action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetState {
    /// Character slug (content id) — the DynamoDB key and the ownership subject.
    pub slug: String,
    /// Display name (denormalized from content for the DM board).
    pub name: String,
    /// e.g. "Warlock 2" — display only.
    #[serde(default)]
    pub class_line: String,

    pub hp: i32,
    pub max_hp: i32,
    #[serde(default)]
    pub temp_hp: i32,
    #[serde(default)]
    pub slots_total: u8,
    #[serde(default)]
    pub slots_expended: u8,
    /// True for warlocks — pact slots return on a short rest (vs long).
    #[serde(default)]
    pub short_rest_slots: bool,
    #[serde(default)]
    pub death_successes: u8,
    #[serde(default)]
    pub death_failures: u8,
    #[serde(default)]
    pub conditions: Vec<String>,
    #[serde(default)]
    pub concentration: Option<String>,
    /// Typed per-level slots. Empty AND pact None = legacy sheet: the flat
    /// fields above are authoritative and old code paths run unchanged.
    #[serde(default)]
    pub spell_slots: Vec<SlotLevel>,
    #[serde(default)]
    pub pact: Option<PactSlots>,
    /// Generic feature/consumable counters (never torches/oil/lamps).
    #[serde(default)]
    pub counters: Vec<Counter>,
    /// Set aside: the member has left the table for now (a player who
    /// stepped away, a character on their own road). The sheet persists
    /// untouched; the board and the screen stop showing it.
    #[serde(default)]
    pub away: bool,
}

impl SheetState {
    /// A fresh full-health sheet for a character.
    pub fn new(slug: impl Into<String>, name: impl Into<String>, max_hp: i32) -> Self {
        SheetState {
            slug: slug.into(),
            name: name.into(),
            class_line: String::new(),
            hp: max_hp,
            max_hp,
            temp_hp: 0,
            slots_total: 0,
            slots_expended: 0,
            short_rest_slots: false,
            death_successes: 0,
            death_failures: 0,
            conditions: Vec::new(),
            concentration: None,
            spell_slots: Vec::new(),
            pact: None,
            counters: Vec::new(),
            away: false,
        }
    }

    /// A sheet with typed pools is "migrated"; the flat slot fields become a
    /// read-only mirror of them. Legacy sheets keep the flat fields as truth.
    pub fn is_migrated(&self) -> bool {
        !self.spell_slots.is_empty() || self.pact.is_some()
    }

    /// The demo Radek (used by the standalone sheet spike + tests).
    pub fn radek() -> Self {
        let mut s = SheetState::new("radek", "Radek", 17);
        s.class_line = "Human Warlock 2".into();
        s.slots_total = 2;
        s.short_rest_slots = true;
        s
    }

    pub fn is_down(&self) -> bool {
        self.hp == 0
    }
    pub fn is_dead(&self) -> bool {
        self.death_failures >= 3
    }
    pub fn is_stable(&self) -> bool {
        self.death_successes >= 3
    }
    /// 0..=1 for HP bars.
    pub fn hp_fraction(&self) -> f32 {
        if self.max_hp > 0 {
            (self.hp as f32 / self.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// Recompute the legacy flat slot fields from the typed pools. Exported so
/// seed derivation (site-gen) and the API compute the mirror with the SAME
/// code — never reimplement this. On a legacy sheet: no-op. On a migrated
/// sheet: the flat fields become a pure function of the typed fields, so old
/// cached WASM clients and doctor's "slots e/t" line keep rendering correct
/// totals with zero changes.
pub fn sync_legacy_mirror(s: &mut SheetState) {
    if !s.is_migrated() {
        return;
    }
    s.slots_total = s
        .spell_slots
        .iter()
        .map(|l| l.total)
        .chain(s.pact.iter().map(|p| p.total))
        .fold(0u8, |a, b| a.saturating_add(b));
    s.slots_expended = s
        .spell_slots
        .iter()
        .map(|l| l.expended)
        .chain(s.pact.iter().map(|p| p.expended))
        .fold(0u8, |a, b| a.saturating_add(b));
    s.short_rest_slots = s.pact.is_some() && s.spell_slots.is_empty();
}

/// Every mutation a player — or the DM, acting on them — can perform.
/// Authorization (who may target which slug) lives in the API, not here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Action {
    Damage(i32),
    Heal(i32),
    AddTemp(i32),
    /// Toggle slot i (0-based): expend if free, recover if expended.
    ToggleSlot(u8),
    /// Restore short-rest slots (warlock pact).
    ShortRest,
    /// Restore all slots (long rest) and clear death saves.
    LongRest,
    DeathSuccess,
    DeathFailure,
    AddCondition(String),
    RemoveCondition(usize),
    SetConcentration(Option<String>),
    /// GM-only in the API: full heal + clear death saves (bring someone back up).
    Revive,
    /// A dice roll announced to the table. Pure record: never mutates state —
    /// it exists so rolls enter the action log and reach the boards and TV.
    Roll { name: String, total: i32, detail: String },
    /// Toggle pip `index` (0-based) within spell level `level`. Same
    /// contiguous-fill idiom as ToggleSlot, scoped to one level's pool.
    ToggleSlotLevel { level: u8, index: u8 },
    /// Toggle pact-slot pip i (contiguous-fill over the pact pool).
    TogglePactSlot(u8),
    /// Spend n uses/points of the named counter (clamped at max).
    /// Unknown name = silent no-op (never a 4xx; queued actions can't wedge).
    SpendCounter {
        name: String,
        #[serde(default = "one_u8")]
        n: u8,
    },
    /// Regain n uses/points (clamped at 0 used). Unknown name = no-op.
    RestoreCounter {
        name: String,
        #[serde(default = "one_u8")]
        n: u8,
    },
    /// GM-only (API-enforced): replace slot structure. Preserves current
    /// expended per matching level (clamped to new total) — a mid-day
    /// level-up must not refund slots.
    SetSlots {
        spell_slots: Vec<SlotLevel>,
        #[serde(default)]
        pact: Option<PactSlots>,
    },
    /// GM-only: replace the counter LIST. Merge-preserving: a counter whose
    /// name case-insensitively matches an existing one KEEPS its current
    /// `used` (clamped to new max) — a GM redefinition racing a player's
    /// SpendCounter through the RMW retry loop cannot silently refund it.
    SetCounters(Vec<Counter>),
    /// GM-only: level-up vitals. Current HP rises by the amount of max
    /// gained (the table norm: you get the new hit points immediately),
    /// clamps when max shrinks, and the down stay down. Optional new class
    /// line ("Elf Cleric 2") since levels change it too.
    SetVitals {
        max_hp: i32,
        #[serde(default)]
        class_line: Option<String>,
    },
    /// GM-only: the display name the table shows. Characters get renamed
    /// (a sheet imported as "Rhylfryn" now answers to "Sparkly"); the slug is
    /// the identity and never moves, so only the label changes. Trimmed,
    /// capped, and an empty name is a no-op.
    SetName(String),
    /// GM-only: set the member aside (true) or bring them back (false).
    /// Nothing else on the sheet changes.
    SetAway(bool),
}

fn one_u8() -> u8 {
    1
}

/// Free text on a sheet is a label, not a document. These are the caps every
/// string an Action carries is clipped to, and how long the lists it grows
/// may get, so one wedged client cannot fill a DynamoDB row.
pub const TEXT_CAP: usize = 64;
/// A roll's breakdown ("d20 17 +5 (bless +2)") is the one longer field.
pub const DETAIL_CAP: usize = 200;
pub const CONDITIONS_CAP: usize = 16;
pub const COUNTERS_CAP: usize = 32;

/// Trim, then keep at most `cap` chars, then trim again (a cut can leave a
/// trailing space behind).
pub fn clip(s: &str, cap: usize) -> String {
    let cut: String = s.trim().chars().take(cap).collect();
    cut.trim_end().to_string()
}

impl Action {
    /// The same action with its free text clipped. `apply` clips everything
    /// it STORES; a Roll stores nothing and only enters the action log, so the
    /// API runs this at the door before logging. Idempotent.
    pub fn clipped(self) -> Action {
        match self {
            Action::Roll { name, total, detail } => Action::Roll {
                name: clip(&name, TEXT_CAP),
                total,
                detail: clip(&detail, DETAIL_CAP),
            },
            Action::AddCondition(c) => Action::AddCondition(clip(&c, TEXT_CAP)),
            Action::SetConcentration(c) => Action::SetConcentration(c.map(|x| clip(&x, TEXT_CAP))),
            Action::SetName(n) => Action::SetName(clip(&n, TEXT_CAP)),
            Action::SetVitals { max_hp, class_line } => Action::SetVitals {
                max_hp,
                class_line: class_line.map(|c| clip(&c, TEXT_CAP)),
            },
            Action::SpendCounter { name, n } => Action::SpendCounter { name: clip(&name, TEXT_CAP), n },
            Action::RestoreCounter { name, n } => Action::RestoreCounter { name: clip(&name, TEXT_CAP), n },
            Action::SetCounters(cs) => Action::SetCounters(
                cs.into_iter()
                    .take(COUNTERS_CAP)
                    .map(|mut c| {
                        c.name = clip(&c.name, TEXT_CAP);
                        c
                    })
                    .collect(),
            ),
            other => other,
        }
    }
}

/// The rules. 5e semantics:
/// - damage consumes temp HP first, then real HP, clamped at 0
/// - dropping to 0 breaks concentration
/// - healing from 0 resets death saves
/// - a short rest restores pact slots; a long rest restores everything
pub fn apply(mut s: SheetState, action: Action) -> SheetState {
    match action {
        Action::Damage(n) => {
            let n = n.max(0);
            // RAW: damage while already at 0 HP is a death-save failure and
            // breaks stability. (Dropping TO 0 this instant is just "down".)
            if s.hp == 0 && n > 0 && !s.is_dead() {
                if s.is_stable() {
                    s.death_successes = 0;
                }
                s.death_failures = (s.death_failures + 1).min(3);
            }
            let absorbed = n.min(s.temp_hp);
            s.temp_hp -= absorbed;
            s.hp = (s.hp - (n - absorbed)).max(0);
            if s.hp == 0 {
                s.concentration = None;
            }
        }
        Action::Heal(n) => {
            // The dead stay dead: only Revive (GM-adjudicated resurrection
            // magic) brings someone back past three failures.
            if s.is_dead() {
                return s;
            }
            let n = n.max(0);
            if s.hp == 0 && n > 0 {
                s.death_successes = 0;
                s.death_failures = 0;
            }
            // saturating: Heal(i32::MAX) must not wrap negative, which is
            // not "down" and would skip death saves and concentration.
            s.hp = s.hp.saturating_add(n).min(s.max_hp);
        }
        Action::AddTemp(n) => {
            s.temp_hp = s.temp_hp.max(n.max(0));
        }
        Action::ToggleSlot(i) => {
            if !s.is_migrated() {
                // Legacy flat pool — this math is FROZEN (see docs/design-
                // counters-slots.md §8.2); cached clients depend on it.
                if i < s.slots_total {
                    let first_expended = s.slots_total - s.slots_expended;
                    if i >= first_expended {
                        s.slots_expended = s.slots_expended.saturating_sub(1);
                    } else if s.slots_expended < s.slots_total {
                        s.slots_expended += 1;
                    }
                }
            } else if i < s.slots_total {
                // Bridge: the EXACT legacy decision over the mirror view,
                // acted out on the typed pools (lowest level first, pact
                // last) — observationally identical through the flat fields,
                // proven by the flat-equivalence proptest.
                let first_expended = s.slots_total - s.slots_expended;
                if i >= first_expended {
                    if let Some(l) = s.spell_slots.iter_mut().filter(|l| l.expended > 0).min_by_key(|l| l.level) {
                        l.expended -= 1;
                    } else if let Some(p) = &mut s.pact {
                        p.expended = p.expended.saturating_sub(1);
                    }
                } else if s.slots_expended < s.slots_total {
                    if let Some(l) = s.spell_slots.iter_mut().filter(|l| l.expended < l.total).min_by_key(|l| l.level) {
                        l.expended += 1;
                    } else if let Some(p) = s.pact.as_mut().filter(|p| p.expended < p.total) {
                        p.expended += 1;
                    }
                }
                sync_legacy_mirror(&mut s);
            }
        }
        Action::ShortRest => {
            if let Some(p) = &mut s.pact {
                p.expended = 0;
            }
            if !s.is_migrated() && s.short_rest_slots {
                s.slots_expended = 0;
            }
            for c in &mut s.counters {
                match c.recharge {
                    Recharge::ShortAll => c.used = 0,
                    Recharge::ShortOne => c.used = c.used.saturating_sub(1),
                    Recharge::Long | Recharge::None => {}
                }
            }
            sync_legacy_mirror(&mut s);
        }
        Action::LongRest => {
            // A long rest does many things; raising the dead is not one —
            // and a corpse's counters do not recharge.
            if s.is_dead() {
                return s;
            }
            s.slots_expended = 0;
            s.hp = s.max_hp;
            s.temp_hp = 0;
            s.death_successes = 0;
            s.death_failures = 0;
            s.concentration = None;
            for l in &mut s.spell_slots {
                l.expended = 0;
            }
            if let Some(p) = &mut s.pact {
                p.expended = 0;
            }
            for c in &mut s.counters {
                if c.recharge != Recharge::None {
                    c.used = 0; // potions survive the night
                }
            }
            sync_legacy_mirror(&mut s);
        }
        Action::DeathSuccess => {
            if s.is_down() && !s.is_dead() && !s.is_stable() {
                s.death_successes = (s.death_successes + 1).min(3);
            }
        }
        Action::DeathFailure => {
            if s.is_down() && !s.is_dead() && !s.is_stable() {
                s.death_failures = (s.death_failures + 1).min(3);
            }
        }
        Action::AddCondition(c) => {
            let c = clip(&c, TEXT_CAP);
            if !c.is_empty()
                && s.conditions.len() < CONDITIONS_CAP
                && !s.conditions.iter().any(|x| x.eq_ignore_ascii_case(&c))
            {
                s.conditions.push(c);
            }
        }
        Action::RemoveCondition(i) => {
            if i < s.conditions.len() {
                s.conditions.remove(i);
            }
        }
        Action::SetConcentration(c) => {
            s.concentration = c.map(|x| clip(&x, TEXT_CAP)).filter(|x| !x.is_empty());
        }
        Action::Revive => {
            s.hp = s.max_hp.max(1);
            s.death_successes = 0;
            s.death_failures = 0;
        }
        // Announcements change nothing; the log is their whole purpose.
        Action::Roll { .. } => {}
        Action::ToggleSlotLevel { level, index } => {
            if let Some(l) = s.spell_slots.iter_mut().find(|l| l.level == level) {
                if index < l.total {
                    let boundary = l.total - l.expended;
                    if index >= boundary {
                        l.expended = l.expended.saturating_sub(1);
                    } else if l.expended < l.total {
                        l.expended += 1;
                    }
                }
            }
            sync_legacy_mirror(&mut s);
        }
        Action::TogglePactSlot(i) => {
            if let Some(p) = &mut s.pact {
                if i < p.total {
                    let boundary = p.total - p.expended;
                    if i >= boundary {
                        p.expended = p.expended.saturating_sub(1);
                    } else if p.expended < p.total {
                        p.expended += 1;
                    }
                }
            }
            sync_legacy_mirror(&mut s);
        }
        Action::SpendCounter { name, n } => {
            if let Some(c) = s.counters.iter_mut().find(|c| c.name.eq_ignore_ascii_case(&name)) {
                c.used = c.used.saturating_add(n).min(c.max);
            }
        }
        Action::RestoreCounter { name, n } => {
            if let Some(c) = s.counters.iter_mut().find(|c| c.name.eq_ignore_ascii_case(&name)) {
                c.used = c.used.saturating_sub(n);
            }
        }
        Action::SetSlots { spell_slots, pact } => {
            let mut sorted = spell_slots;
            sorted.sort_by_key(|l| l.level);
            let mut next: Vec<SlotLevel> = Vec::new();
            for mut l in sorted {
                if l.total == 0 || next.iter().any(|x| x.level == l.level) {
                    continue;
                }
                // A mid-day level-up must not refund slots: a level already
                // on the sheet keeps its current expenditure (clamped).
                if let Some(prior) = s.spell_slots.iter().find(|x| x.level == l.level) {
                    l.expended = prior.expended;
                }
                l.expended = l.expended.min(l.total);
                next.push(l);
            }
            s.spell_slots = next;
            s.pact = pact.map(|mut p| {
                if let Some(prior) = &s.pact {
                    p.expended = prior.expended;
                }
                p.expended = p.expended.min(p.total);
                p
            });
            sync_legacy_mirror(&mut s);
        }
        Action::SetVitals { max_hp, class_line } => {
            let new_max = max_hp.max(1);
            let gained = (new_max - s.max_hp).max(0);
            s.max_hp = new_max;
            if s.hp > 0 {
                s.hp = (s.hp + gained).min(new_max);
            }
            s.hp = s.hp.min(new_max);
            if let Some(cl) = class_line {
                let cl = clip(&cl, TEXT_CAP);
                if !cl.is_empty() {
                    s.class_line = cl;
                }
            }
        }
        Action::SetName(name) => {
            let name = clip(&name, TEXT_CAP);
            if !name.is_empty() {
                s.name = name;
            }
        }
        Action::SetAway(away) => {
            s.away = away;
        }
        Action::SetCounters(counters) => {
            let mut next: Vec<Counter> = Vec::new();
            for mut c in counters {
                if next.len() >= COUNTERS_CAP {
                    break;
                }
                c.name = clip(&c.name, TEXT_CAP);
                if c.name.is_empty() || next.iter().any(|x| x.name.eq_ignore_ascii_case(&c.name)) {
                    continue;
                }
                // Merge-preserve: a redefinition racing a player's spend
                // through the RMW retry loop cannot silently refund it.
                if let Some(prior) = s.counters.iter().find(|x| x.name.eq_ignore_ascii_case(&c.name)) {
                    c.used = prior.used;
                }
                c.used = c.used.min(c.max);
                next.push(c);
            }
            s.counters = next;
            sync_legacy_mirror(&mut s);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn arb_recharge() -> impl Strategy<Value = Recharge> {
        prop_oneof![
            Just(Recharge::Long),
            Just(Recharge::ShortAll),
            Just(Recharge::ShortOne),
            Just(Recharge::None),
        ]
    }

    fn arb_action() -> impl Strategy<Value = Action> {
        prop_oneof![
            (0i32..50).prop_map(Action::Damage),
            (0i32..50).prop_map(Action::Heal),
            // The wire accepts any i32; the edges must not wrap.
            Just(Action::Heal(i32::MAX)),
            Just(Action::Heal(i32::MIN)),
            Just(Action::Damage(i32::MAX)),
            (0i32..20).prop_map(Action::AddTemp),
            (0u8..4).prop_map(Action::ToggleSlot),
            Just(Action::ShortRest),
            Just(Action::LongRest),
            Just(Action::DeathSuccess),
            Just(Action::DeathFailure),
            Just(Action::Revive),
            (1i32..30).prop_map(|t| Action::Roll { name: "Test".into(), total: t, detail: "d20".into() }),
            "[a-z]{1,10}".prop_map(Action::AddCondition),
            (0usize..5).prop_map(Action::RemoveCondition),
            // Wave c: typed pools + counters. Small name/level alphabets so
            // hits, misses, and duplicates all actually occur in sequences.
            (0u8..4, 0u8..5).prop_map(|(level, index)| Action::ToggleSlotLevel { level, index }),
            (0u8..4).prop_map(Action::TogglePactSlot),
            ("[a-c]{1}| sw ", 0u8..13).prop_map(|(name, n)| Action::SpendCounter { name, n }),
            ("[a-c]{1}", 0u8..13).prop_map(|(name, n)| Action::RestoreCounter { name, n }),
            (
                proptest::collection::vec(
                    (0u8..4, 0u8..4, 0u8..6)
                        .prop_map(|(level, total, expended)| SlotLevel { level, total, expended }),
                    0..4,
                ),
                proptest::option::of(
                    (1u8..3, 0u8..4, 0u8..5)
                        .prop_map(|(level, total, expended)| PactSlots { level, total, expended }),
                ),
            )
                .prop_map(|(spell_slots, pact)| Action::SetSlots { spell_slots, pact }),
            proptest::collection::vec(
                ("[a-c]{0,2}", 0u8..6, 0u8..8, arb_recharge())
                    .prop_map(|(name, max, used, recharge)| Counter { name, max, used, recharge }),
                0..4,
            )
            .prop_map(Action::SetCounters),
            (1i32..45, proptest::option::of("[A-Za-z ]{0,12}"))
                .prop_map(|(max_hp, class_line)| Action::SetVitals { max_hp, class_line }),
            "[A-Za-z ]{0,12}".prop_map(Action::SetName),
            any::<bool>().prop_map(Action::SetAway),
        ]
    }

    /// Every wave-c invariant, checked after one applied action.
    fn assert_typed_invariants(s: &SheetState) -> Result<(), proptest::test_runner::TestCaseError> {
        for l in &s.spell_slots {
            prop_assert!(l.expended <= l.total, "level {} overspent", l.level);
        }
        if let Some(p) = &s.pact {
            prop_assert!(p.expended <= p.total, "pact overspent");
        }
        for c in &s.counters {
            prop_assert!(c.used <= c.max, "counter {} overspent", c.name);
        }
        for i in 0..s.counters.len() {
            for j in (i + 1)..s.counters.len() {
                prop_assert!(!s.counters[i].name.eq_ignore_ascii_case(&s.counters[j].name));
            }
        }
        // Mirror consistency — the mirror's only guard; load-bearing.
        if s.is_migrated() {
            let t = s.spell_slots.iter().map(|l| l.total)
                .chain(s.pact.iter().map(|p| p.total))
                .fold(0u8, |a, b| a.saturating_add(b));
            let e = s.spell_slots.iter().map(|l| l.expended)
                .chain(s.pact.iter().map(|p| p.expended))
                .fold(0u8, |a, b| a.saturating_add(b));
            prop_assert_eq!(s.slots_total, t, "mirror total drifted");
            prop_assert_eq!(s.slots_expended, e, "mirror expended drifted");
            prop_assert_eq!(s.short_rest_slots, s.pact.is_some() && s.spell_slots.is_empty());
        }
        Ok(())
    }

    proptest! {
        /// Core invariants hold under ANY action sequence, from ANY start.
        #[test]
        fn invariants_hold(max in 1i32..40, actions in proptest::collection::vec(arb_action(), 0..300)) {
            let mut s = SheetState::new("x", "X", max);
            s.slots_total = 3;
            for a in actions {
                s = apply(s, a);
                prop_assert!(s.hp >= 0 && s.hp <= s.max_hp, "hp out of range: {}", s.hp);
                prop_assert!(s.temp_hp >= 0);
                prop_assert!(s.slots_expended <= s.slots_total);
                prop_assert!(s.death_successes <= 3 && s.death_failures <= 3);
                prop_assert!(!(s.hp == 0 && s.concentration.is_some()));
                // Once dead, hp stays 0 until a Revive (checked via: dead => hp 0).
                if s.is_dead() {
                    prop_assert_eq!(s.hp, 0, "the dead do not walk");
                }
                // No duplicate conditions (case-insensitive).
                for i in 0..s.conditions.len() {
                    for j in (i + 1)..s.conditions.len() {
                        prop_assert!(!s.conditions[i].eq_ignore_ascii_case(&s.conditions[j]));
                    }
                }
                assert_typed_invariants(&s)?;
            }
        }

        /// Same invariants from a MIGRATED start (multi-level + pact +
        /// counters) — the shape every live sheet has after wave c.
        #[test]
        fn invariants_hold_migrated(max in 1i32..40, actions in proptest::collection::vec(arb_action(), 0..300)) {
            let mut s = SheetState::new("x", "X", max);
            s.spell_slots = vec![
                SlotLevel { level: 1, total: 4, expended: 1 },
                SlotLevel { level: 2, total: 2, expended: 0 },
            ];
            s.pact = Some(PactSlots { level: 1, total: 2, expended: 1 });
            s.counters = vec![
                Counter { name: "a".into(), max: 2, used: 1, recharge: Recharge::ShortOne },
                Counter { name: "b".into(), max: 1, used: 0, recharge: Recharge::ShortAll },
                Counter { name: "c".into(), max: 10, used: 4, recharge: Recharge::None },
            ];
            sync_legacy_mirror(&mut s);
            for a in actions {
                s = apply(s, a);
                prop_assert!(s.hp >= 0 && s.hp <= s.max_hp);
                prop_assert!(s.slots_expended <= s.slots_total);
                assert_typed_invariants(&s)?;
            }
        }

        /// THE compat centerpiece: on a migrated sheet, legacy ToggleSlot
        /// observed through the flat mirror is byte-identical to the legacy
        /// flat-pool behavior. "ToggleSlot semantics must not mutate" as an
        /// executable rule.
        #[test]
        fn toggle_slot_flat_equivalence(
            mut pools in proptest::collection::vec(
                (1u8..4, 1u8..4).prop_map(|(level, total)| SlotLevel { level, total, expended: 0 }),
                0..3,
            ),
            pact_total in proptest::option::of(1u8..3),
            taps in proptest::collection::vec(0u8..10, 0..40),
        ) {
            pools.sort_by_key(|l| l.level);
            pools.dedup_by_key(|l| l.level);
            prop_assume!(!pools.is_empty() || pact_total.is_some());
            let mut typed = SheetState::new("x", "X", 10);
            typed.spell_slots = pools;
            typed.pact = pact_total.map(|t| PactSlots { level: 1, total: t, expended: 0 });
            sync_legacy_mirror(&mut typed);
            let mut flat = SheetState::new("x", "X", 10);
            flat.slots_total = typed.slots_total;
            for i in taps {
                typed = apply(typed, Action::ToggleSlot(i));
                flat = apply(flat, Action::ToggleSlot(i));
                prop_assert_eq!(typed.slots_total, flat.slots_total);
                prop_assert_eq!(typed.slots_expended, flat.slots_expended);
            }
        }

        /// SetCounters can never refund a spend it races with: a name-matched
        /// counter's available uses never increase across a redefinition.
        #[test]
        fn set_counters_never_refunds(
            used in 0u8..6,
            new_max in 0u8..8,
        ) {
            let mut s = SheetState::new("x", "X", 10);
            s.counters = vec![Counter { name: "sw".into(), max: 6, used, recharge: Recharge::Long }];
            let avail_before = 6u8.saturating_sub(used);
            let s = apply(s, Action::SetCounters(vec![Counter { name: "SW".into(), max: new_max, used: 0, recharge: Recharge::Long }]));
            let c = &s.counters[0];
            prop_assert!(c.max.saturating_sub(c.used) <= avail_before.max(new_max.saturating_sub(used.min(new_max))));
            prop_assert_eq!(c.used, used.min(new_max), "used must carry over, clamped");
        }

        /// Any state round-trips through JSON (the wire + storage format).
        #[test]
        fn state_json_roundtrips(max in 1i32..40, actions in proptest::collection::vec(arb_action(), 0..40)) {
            let mut s = SheetState::new("radek", "Radek", max);
            s.slots_total = 2;
            for a in actions { s = apply(s, a); }
            let json = serde_json::to_string(&s).unwrap();
            let back: SheetState = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(s, back);
        }

        #[test]
        fn temp_absorbs_first(temp in 1i32..20, dmg in 1i32..10) {
            let s = apply(SheetState::radek(), Action::AddTemp(temp));
            let hp_before = s.hp;
            let s = apply(s, Action::Damage(dmg));
            if dmg <= temp {
                prop_assert_eq!(s.hp, hp_before);
            }
        }
    }

    #[test]
    fn damage_while_down_ticks_a_death_failure() {
        let mut s = SheetState::radek();
        s = apply(s, Action::Damage(100)); // drops to 0 — no failure yet
        assert_eq!(s.death_failures, 0, "dropping to 0 is just down");
        s = apply(s, Action::Damage(3));
        assert_eq!(s.death_failures, 1);
        s = apply(s, Action::Damage(3));
        s = apply(s, Action::Damage(3));
        assert!(s.is_dead(), "three hits while down kill");
    }

    #[test]
    fn damage_breaks_stability() {
        let mut s = SheetState::radek();
        s = apply(s, Action::Damage(100));
        for _ in 0..3 {
            s = apply(s, Action::DeathSuccess);
        }
        assert!(s.is_stable());
        s = apply(s, Action::Damage(1));
        assert!(!s.is_stable(), "damage restarts the dying");
        assert_eq!((s.death_successes, s.death_failures), (0, 1));
    }

    #[test]
    fn the_dead_stay_dead() {
        let mut s = SheetState::radek();
        s = apply(s, Action::Damage(100));
        for _ in 0..3 {
            s = apply(s, Action::DeathFailure);
        }
        assert!(s.is_dead());
        let dead = s.clone();
        s = apply(s, Action::Heal(100));
        assert_eq!(s, dead, "Heal must not resurrect");
        s = apply(s, Action::LongRest);
        assert_eq!(s, dead, "sleep does not cure death");
        s = apply(s, Action::Revive);
        assert!(!s.is_dead() && s.hp > 0, "only Revive brings them back");
    }

    #[test]
    fn free_text_is_clipped_and_lists_are_capped() {
        let long = "x".repeat(500);
        let mut s = migrated_cleric();
        s = apply(s, Action::AddCondition(format!("  {long}  ")));
        assert_eq!(s.conditions[0].chars().count(), TEXT_CAP);
        s = apply(s, Action::SetConcentration(Some(long.clone())));
        assert_eq!(s.concentration.as_deref().map(str::len), Some(TEXT_CAP));
        let max_hp = s.max_hp;
        s = apply(s, Action::SetVitals { max_hp, class_line: Some(long.clone()) });
        assert_eq!(s.class_line.len(), TEXT_CAP);
        for i in 0..40 {
            s = apply(s, Action::AddCondition(format!("c{i}")));
        }
        assert_eq!(s.conditions.len(), CONDITIONS_CAP);
        let many: Vec<Counter> = (0..60)
            .map(|i| Counter { name: format!("k{i}"), max: 1, used: 0, recharge: Recharge::Long })
            .collect();
        s = apply(s, Action::SetCounters(many));
        assert_eq!(s.counters.len(), COUNTERS_CAP);
        // Rolls store nothing, so the door clips them.
        let r = Action::Roll { name: long.clone(), total: 1, detail: long.clone() }.clipped();
        match r {
            Action::Roll { name, detail, .. } => {
                assert_eq!(name.len(), TEXT_CAP);
                assert_eq!(detail.len(), DETAIL_CAP);
            }
            _ => unreachable!(),
        }
        assert_eq!(Action::Damage(3).clipped(), Action::Damage(3));
        let once = Action::SetName(long).clipped();
        assert_eq!(once.clone().clipped(), once, "idempotent");
    }

    #[test]
    fn set_aside_touches_nothing_else_and_survives_a_rest() {
        let s = apply(SheetState::radek(), Action::Damage(4));
        let aside = apply(s.clone(), Action::SetAway(true));
        assert!(aside.away);
        assert_eq!(SheetState { away: false, ..aside.clone() }, s, "only the flag moved");
        let rested = apply(aside, Action::LongRest);
        assert!(rested.away, "a rest does not bring anyone back");
        assert!(!apply(rested, Action::SetAway(false)).away);
    }

    #[test]
    fn rolls_are_pure_announcements() {
        let s = SheetState::radek();
        let before = s.clone();
        let after = apply(s, Action::Roll { name: "Eldritch Blast".into(), total: 22, detail: "d20 17 +5".into() });
        assert_eq!(before, after, "a roll must never mutate state");
        // and it round-trips the wire
        let a = Action::Roll { name: "Dagger".into(), total: 7, detail: "d20 4 +3".into() };
        let json = serde_json::to_string(&a).unwrap();
        assert_eq!(a, serde_json::from_str::<Action>(&json).unwrap());
    }

    #[test]
    fn healing_from_zero_resets_death_saves() {
        let mut s = SheetState::radek();
        s = apply(s, Action::Damage(100));
        s = apply(s, Action::DeathFailure);
        assert!(s.is_down());
        s = apply(s, Action::Heal(1));
        assert_eq!((s.death_successes, s.death_failures), (0, 0));
    }

    #[test]
    fn long_rest_restores_everything() {
        let mut s = SheetState::radek();
        s = apply(s, Action::Damage(10));
        s = apply(s, Action::ToggleSlot(0));
        s = apply(s, Action::LongRest);
        assert_eq!(s.hp, s.max_hp);
        assert_eq!(s.slots_expended, 0);
    }

    #[test]
    fn short_rest_only_for_pact_casters() {
        let mut fighter = SheetState::new("grozz", "Grozz", 18);
        fighter.slots_total = 0; // no slots anyway, but flag off
        let before = fighter.clone();
        assert_eq!(apply(fighter, Action::ShortRest), before);
    }

    // ---------- wave c: typed pools + counters ----------

    fn migrated_cleric() -> SheetState {
        let mut s = SheetState::new("rhylfryn", "Rhylfryn", 16);
        s.spell_slots = vec![
            SlotLevel { level: 1, total: 4, expended: 0 },
            SlotLevel { level: 2, total: 2, expended: 0 },
        ];
        s.counters = vec![
            Counter { name: "Second Wind".into(), max: 2, used: 0, recharge: Recharge::ShortOne },
            Counter { name: "Action Surge".into(), max: 1, used: 0, recharge: Recharge::ShortAll },
            Counter { name: "Potion of Healing".into(), max: 2, used: 0, recharge: Recharge::None },
            Counter { name: "Lay on Hands".into(), max: 10, used: 0, recharge: Recharge::Long },
        ];
        sync_legacy_mirror(&mut s);
        s
    }

    fn migrated_warlock() -> SheetState {
        let mut s = SheetState::new("radek", "Radek", 17);
        s.spell_slots = vec![SlotLevel { level: 1, total: 2, expended: 0 }];
        s.pact = Some(PactSlots { level: 1, total: 2, expended: 0 });
        sync_legacy_mirror(&mut s);
        s
    }

    #[test]
    fn short_rest_recharge_matrix() {
        let mut s = migrated_cleric();
        s = apply(s, Action::SpendCounter { name: "Second Wind".into(), n: 2 });
        s = apply(s, Action::SpendCounter { name: "Action Surge".into(), n: 1 });
        s = apply(s, Action::SpendCounter { name: "Potion of Healing".into(), n: 1 });
        s = apply(s, Action::ToggleSlotLevel { level: 1, index: 0 });
        s = apply(s, Action::ShortRest);
        let get = |s: &SheetState, n: &str| s.counters.iter().find(|c| c.name == n).unwrap().used;
        assert_eq!(get(&s, "Second Wind"), 1, "short_one regains exactly ONE");
        assert_eq!(get(&s, "Action Surge"), 0, "short_all regains all");
        assert_eq!(get(&s, "Potion of Healing"), 1, "consumables never recharge");
        assert_eq!(s.spell_slots[0].expended, 1, "leveled slots do NOT return on short rest");
    }

    #[test]
    fn short_rest_restores_pact_but_not_leveled_slots() {
        let mut s = migrated_warlock();
        s = apply(s, Action::TogglePactSlot(0));
        s = apply(s, Action::ToggleSlotLevel { level: 1, index: 0 });
        s = apply(s, Action::ShortRest);
        assert_eq!(s.pact.as_ref().unwrap().expended, 0);
        assert_eq!(s.spell_slots[0].expended, 1);
    }

    #[test]
    fn long_rest_restores_typed_pools_but_not_consumables() {
        let mut s = migrated_cleric();
        s.pact = Some(PactSlots { level: 1, total: 2, expended: 2 });
        sync_legacy_mirror(&mut s);
        s = apply(s, Action::ToggleSlotLevel { level: 2, index: 0 });
        s = apply(s, Action::SpendCounter { name: "Potion of Healing".into(), n: 2 });
        s = apply(s, Action::SpendCounter { name: "Lay on Hands".into(), n: 7 });
        s = apply(s, Action::LongRest);
        assert!(s.spell_slots.iter().all(|l| l.expended == 0));
        assert_eq!(s.pact.as_ref().unwrap().expended, 0);
        let get = |s: &SheetState, n: &str| s.counters.iter().find(|c| c.name == n).unwrap().used;
        assert_eq!(get(&s, "Lay on Hands"), 0);
        assert_eq!(get(&s, "Potion of Healing"), 2, "potions survive the night");
    }

    #[test]
    fn dead_counters_do_not_recharge() {
        let mut s = migrated_cleric();
        s = apply(s, Action::SpendCounter { name: "Second Wind".into(), n: 2 });
        s = apply(s, Action::Damage(100));
        for _ in 0..3 {
            s = apply(s, Action::DeathFailure);
        }
        let dead = s.clone();
        assert_eq!(apply(s, Action::LongRest), dead, "a corpse's counters stay spent");
    }

    #[test]
    fn toggle_slot_bridge_expends_lowest_level_first_pact_last() {
        let mut s = migrated_warlock(); // L1 x2 + pact x2, mirror total 4
        s = apply(s, Action::ToggleSlot(0));
        s = apply(s, Action::ToggleSlot(0));
        assert_eq!(s.spell_slots[0].expended, 2, "leveled slots burn first");
        assert_eq!(s.pact.as_ref().unwrap().expended, 0);
        s = apply(s, Action::ToggleSlot(0));
        assert_eq!(s.pact.as_ref().unwrap().expended, 1, "pact burns last");
        // Recover tap (an expended pip): lowest expended level first.
        s = apply(s, Action::ToggleSlot(3));
        assert_eq!(s.spell_slots[0].expended, 1, "recovery returns the lowest level first");
        assert_eq!(s.pact.as_ref().unwrap().expended, 1);
    }

    #[test]
    fn set_slots_preserves_expended_clamped() {
        let mut s = migrated_cleric();
        s = apply(s, Action::ToggleSlotLevel { level: 1, index: 0 });
        s = apply(s, Action::ToggleSlotLevel { level: 1, index: 1 });
        // Mid-day level-up: 4x1st -> 4x1st + 3x2nd; expenditure carries.
        s = apply(s, Action::SetSlots {
            spell_slots: vec![
                SlotLevel { level: 1, total: 4, expended: 0 },
                SlotLevel { level: 2, total: 3, expended: 0 },
            ],
            pact: None,
        });
        assert_eq!(s.spell_slots[0].expended, 2, "a level-up must not refund slots");
        // Shrink below expenditure: clamps.
        let s = apply(s, Action::SetSlots {
            spell_slots: vec![SlotLevel { level: 1, total: 1, expended: 0 }],
            pact: None,
        });
        assert_eq!(s.spell_slots[0].expended, 1);
        assert_eq!(s.slots_total, 1, "mirror follows");
    }

    #[test]
    fn set_slots_drops_zero_and_duplicate_levels() {
        let s = apply(SheetState::new("x", "X", 10), Action::SetSlots {
            spell_slots: vec![
                SlotLevel { level: 2, total: 2, expended: 0 },
                SlotLevel { level: 1, total: 3, expended: 0 },
                SlotLevel { level: 1, total: 9, expended: 0 },
                SlotLevel { level: 3, total: 0, expended: 0 },
            ],
            pact: None,
        });
        let shape: Vec<(u8, u8)> = s.spell_slots.iter().map(|l| (l.level, l.total)).collect();
        assert_eq!(shape, vec![(1, 3), (2, 2)], "sorted, deduped, zero-dropped");
    }

    #[test]
    fn set_counters_preserves_used_by_name_case_insensitive() {
        let mut s = migrated_cleric();
        s = apply(s, Action::SpendCounter { name: "second wind".into(), n: 1 });
        s = apply(s, Action::SetCounters(vec![
            Counter { name: "SECOND WIND".into(), max: 3, used: 0, recharge: Recharge::ShortOne },
            Counter { name: "Indomitable".into(), max: 1, used: 0, recharge: Recharge::Long },
        ]));
        assert_eq!(s.counters[0].used, 1, "redefinition keeps the spend");
        assert_eq!(s.counters[1].name, "Indomitable");
        assert_eq!(s.counters.len(), 2);
    }

    #[test]
    fn spend_counter_unknown_name_is_noop_and_clamps() {
        let s = migrated_cleric();
        let before = s.clone();
        let s = apply(s, Action::SpendCounter { name: "Rage".into(), n: 3 });
        assert_eq!(s, before, "unknown counter names never wedge the queue");
        // Lay on Hands point-spends clamp at max.
        let mut s = s;
        for _ in 0..3 {
            s = apply(s, Action::SpendCounter { name: "Lay on Hands".into(), n: 4 });
        }
        assert_eq!(s.counters.iter().find(|c| c.name == "Lay on Hands").unwrap().used, 10);
    }

    /// Wire pins — the exact JSON each new action serializes to, and the old
    /// kinds' literals. Logs store these forever; parse_log blanks the DM
    /// feed on any failure, so these strings are contracts.
    #[test]
    fn action_wire_pins() {
        let pins: Vec<(&str, Action)> = vec![
            (r#"{"kind":"toggle_slot_level","value":{"level":1,"index":2}}"#,
             Action::ToggleSlotLevel { level: 1, index: 2 }),
            (r#"{"kind":"toggle_pact_slot","value":1}"#, Action::TogglePactSlot(1)),
            (r#"{"kind":"spend_counter","value":{"name":"Second Wind","n":1}}"#,
             Action::SpendCounter { name: "Second Wind".into(), n: 1 }),
            (r#"{"kind":"restore_counter","value":{"name":"Wild Shape","n":1}}"#,
             Action::RestoreCounter { name: "Wild Shape".into(), n: 1 }),
            (r#"{"kind":"set_slots","value":{"spell_slots":[{"level":1,"total":4,"expended":0}],"pact":null}}"#,
             Action::SetSlots { spell_slots: vec![SlotLevel { level: 1, total: 4, expended: 0 }], pact: None }),
            (r#"{"kind":"set_counters","value":[{"name":"Second Wind","max":2,"used":0,"recharge":"short_one"}]}"#,
             Action::SetCounters(vec![Counter { name: "Second Wind".into(), max: 2, used: 0, recharge: Recharge::ShortOne }])),
            (r#"{"kind":"set_vitals","value":{"max_hp":16,"class_line":"Elf Cleric 2"}}"#,
             Action::SetVitals { max_hp: 16, class_line: Some("Elf Cleric 2".into()) }),
            (r#"{"kind":"set_name","value":"Sparkly McTwilight"}"#, Action::SetName("Sparkly McTwilight".into())),
            (r#"{"kind":"set_away","value":true}"#, Action::SetAway(true)),
            (r#"{"kind":"toggle_slot","value":2}"#, Action::ToggleSlot(2)),
            (r#"{"kind":"short_rest"}"#, Action::ShortRest),
            (r#"{"kind":"long_rest"}"#, Action::LongRest),
        ];
        for (json, action) in pins {
            let parsed: Action = serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"));
            assert_eq!(parsed, action, "wire pin drifted: {json}");
        }
        // n defaults to 1 when omitted (the common single-use tap).
        let a: Action = serde_json::from_str(r#"{"kind":"spend_counter","value":{"name":"Second Wind"}}"#).unwrap();
        assert_eq!(a, Action::SpendCounter { name: "Second Wind".into(), n: 1 });
    }

    #[test]
    fn set_name_relabels_without_moving_the_slug() {
        let s = apply(SheetState::new("rhylfryn", "Rhylfryn", 16), Action::SetName("  Sparkly McTwilight ".into()));
        assert_eq!(s.name, "Sparkly McTwilight");
        assert_eq!(s.slug, "rhylfryn");
        let s = apply(s, Action::SetName("   ".into()));
        assert_eq!(s.name, "Sparkly McTwilight", "blank rename is a no-op");
        let s = apply(s, Action::SetName("x".repeat(200)));
        assert_eq!(s.name.chars().count(), 64);
    }

    #[test]
    fn set_vitals_levels_up_the_living_and_leaves_the_down_down() {
        // Level-up at full health: max and current both rise.
        let s = apply(SheetState::new("x", "X", 14), Action::SetVitals { max_hp: 16, class_line: Some("Elf Cleric 2".into()) });
        assert_eq!((s.hp, s.max_hp), (16, 16));
        assert_eq!(s.class_line, "Elf Cleric 2");
        // Wounded: gains ride on top, no free full heal.
        let mut w = SheetState::new("x", "X", 14);
        w.hp = 5;
        let w = apply(w, Action::SetVitals { max_hp: 16, class_line: None });
        assert_eq!((w.hp, w.max_hp), (7, 16));
        // Down: leveling doesn't stand you up.
        let mut d = SheetState::new("x", "X", 14);
        d.hp = 0;
        let d = apply(d, Action::SetVitals { max_hp: 16, class_line: None });
        assert_eq!((d.hp, d.max_hp), (0, 16));
        // Shrinking max clamps current.
        let s = apply(s, Action::SetVitals { max_hp: 10, class_line: None });
        assert_eq!((s.hp, s.max_hp), (10, 10));
    }

    /// A live pre-wave-c DynamoDB state (exact shape) still parses, reads as
    /// legacy, and old actions behave byte-identically.
    #[test]
    fn old_shape_state_parses_and_behaves() {
        let json = r#"{"slug":"radek","name":"Radek","class_line":"Human Warlock 2","hp":12,"max_hp":17,"temp_hp":0,"slots_total":2,"slots_expended":1,"short_rest_slots":true,"death_successes":0,"death_failures":0,"conditions":["Poisoned"],"concentration":"Hex"}"#;
        let s: SheetState = serde_json::from_str(json).unwrap();
        assert!(!s.is_migrated());
        assert!(s.spell_slots.is_empty() && s.pact.is_none() && s.counters.is_empty());
        let s2 = apply(s.clone(), Action::ToggleSlot(1));
        assert_eq!(s2.slots_expended, 0, "legacy recover tap, exactly as before");
        let s3 = apply(s, Action::ShortRest);
        assert_eq!(s3.slots_expended, 0, "legacy pact short rest, exactly as before");
    }

    /// Old cached WASM clients (compiled before wave c) keep deserializing
    /// NEW-shape server responses: unknown fields are ignored.
    #[test]
    fn old_clients_ignore_new_fields() {
        #[derive(Deserialize)]
        struct OldSheetState {
            slug: String,
            #[serde(default)]
            slots_total: u8,
            #[serde(default)]
            slots_expended: u8,
        }
        let mut s = migrated_warlock();
        s = apply(s, Action::TogglePactSlot(0));
        let json = serde_json::to_string(&s).unwrap();
        let old: OldSheetState = serde_json::from_str(&json).unwrap();
        assert_eq!(old.slug, "radek");
        assert_eq!((old.slots_total, old.slots_expended), (4, 1), "mirror serves old clients");
    }
}

/// The party stash — communal coins and items (personal loot lives on each
/// player's D&D Beyond sheet; this is the wagon gold). Same shared-rules
/// pattern: the API applies authoritatively, the bot applies optimistically,
/// both compile THIS.
pub mod treasury {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct Item {
        pub name: String,
        #[serde(default = "one")]
        pub qty: u32,
        #[serde(default)]
        pub holder: Option<String>,
    }
    fn one() -> u32 { 1 }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
    pub struct Treasury {
        #[serde(default)]
        pub pp: i64,
        #[serde(default)]
        pub gp: i64,
        #[serde(default)]
        pub sp: i64,
        #[serde(default)]
        pub cp: i64,
        #[serde(default)]
        pub items: Vec<Item>,
    }

    impl Treasury {
        /// Total value in gold for display (1pp=10gp, 10sp=1gp, 100cp=1gp).
        pub fn total_gp(&self) -> f64 {
            self.pp as f64 * 10.0 + self.gp as f64 + self.sp as f64 / 10.0 + self.cp as f64 / 100.0
        }
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "kind", content = "value", rename_all = "snake_case")]
    pub enum Action {
        /// Deltas may be negative (spending); balances clamp at zero.
        AdjustCoins { #[serde(default)] pp: i64, #[serde(default)] gp: i64, #[serde(default)] sp: i64, #[serde(default)] cp: i64 },
        AddItem { name: String, #[serde(default = "super::treasury::one")] qty: u32, #[serde(default)] holder: Option<String> },
        /// Remove qty (or all if it hits zero) from the item at index.
        RemoveItem { index: usize, #[serde(default = "super::treasury::one")] qty: u32 },
    }

    /// Distinct stacks in the wagon. Merging keeps the common case small.
    pub const ITEMS_CAP: usize = 200;

    pub fn apply(mut t: Treasury, action: Action) -> Treasury {
        match action {
            Action::AdjustCoins { pp, gp, sp, cp } => {
                t.pp = t.pp.saturating_add(pp).max(0);
                t.gp = t.gp.saturating_add(gp).max(0);
                t.sp = t.sp.saturating_add(sp).max(0);
                t.cp = t.cp.saturating_add(cp).max(0);
            }
            Action::AddItem { name, qty, holder } => {
                let name = super::clip(&name, super::TEXT_CAP);
                let holder = holder.map(|h| super::clip(&h, super::TEXT_CAP)).filter(|h| !h.is_empty());
                if !name.is_empty() {
                    // Merge with an existing unheld/same-holder stack.
                    if let Some(it) = t.items.iter_mut()
                        .find(|i| i.name.eq_ignore_ascii_case(&name) && i.holder == holder)
                    {
                        it.qty = it.qty.saturating_add(qty.max(1));
                    } else if t.items.len() < ITEMS_CAP {
                        t.items.push(Item { name, qty: qty.max(1), holder });
                    }
                }
            }
            Action::RemoveItem { index, qty } => {
                if index < t.items.len() {
                    let it = &mut t.items[index];
                    it.qty = it.qty.saturating_sub(qty.max(1));
                    if it.qty == 0 {
                        t.items.remove(index);
                    }
                }
            }
        }
        t
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use proptest::prelude::*;

        fn arb_action() -> impl Strategy<Value = Action> {
            prop_oneof![
                (-50i64..50, -50i64..50, -50i64..50, -50i64..50)
                    .prop_map(|(pp, gp, sp, cp)| Action::AdjustCoins { pp, gp, sp, cp }),
                Just(Action::AdjustCoins { pp: i64::MAX, gp: i64::MAX, sp: 0, cp: 0 }),
                Just(Action::AdjustCoins { pp: 0, gp: i64::MIN, sp: i64::MIN, cp: 0 }),
                ("[a-z]{1,8}", 1u32..5).prop_map(|(name, qty)| Action::AddItem { name, qty, holder: None }),
                (0usize..6, 1u32..5).prop_map(|(index, qty)| Action::RemoveItem { index, qty }),
            ]
        }

        proptest! {
            #[test]
            fn invariants_hold(actions in proptest::collection::vec(arb_action(), 0..200)) {
                let mut t = Treasury::default();
                for a in actions {
                    t = apply(t, a);
                    prop_assert!(t.pp >= 0 && t.gp >= 0 && t.sp >= 0 && t.cp >= 0);
                    prop_assert!(t.items.iter().all(|i| i.qty > 0), "no zero-qty ghosts");
                    prop_assert!(t.items.len() <= ITEMS_CAP);
                }
            }

            #[test]
            fn json_roundtrips(actions in proptest::collection::vec(arb_action(), 0..40)) {
                let mut t = Treasury::default();
                for a in actions { t = apply(t, a); }
                let back: Treasury = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
                prop_assert_eq!(t, back);
            }
        }

        #[test]
        fn stacks_merge_and_deplete() {
            let mut t = Treasury::default();
            t = apply(t, Action::AddItem { name: "Torch".into(), qty: 3, holder: None });
            t = apply(t, Action::AddItem { name: "torch".into(), qty: 2, holder: None });
            assert_eq!(t.items.len(), 1);
            assert_eq!(t.items[0].qty, 5);
            t = apply(t, Action::RemoveItem { index: 0, qty: 5 });
            assert!(t.items.is_empty());
        }

        #[test]
        fn spending_clamps_at_zero() {
            let t = apply(Treasury::default(), Action::AdjustCoins { pp: 0, gp: -100, sp: 0, cp: 0 });
            assert_eq!(t.gp, 0);
        }
    }
}
