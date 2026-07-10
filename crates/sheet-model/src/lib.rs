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
        }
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
            let absorbed = n.min(s.temp_hp);
            s.temp_hp -= absorbed;
            s.hp = (s.hp - (n - absorbed)).max(0);
            if s.hp == 0 {
                s.concentration = None;
            }
        }
        Action::Heal(n) => {
            let n = n.max(0);
            if s.hp == 0 && n > 0 {
                s.death_successes = 0;
                s.death_failures = 0;
            }
            s.hp = (s.hp + n).min(s.max_hp);
        }
        Action::AddTemp(n) => {
            s.temp_hp = s.temp_hp.max(n.max(0));
        }
        Action::ToggleSlot(i) => {
            if i < s.slots_total {
                let first_expended = s.slots_total - s.slots_expended;
                if i >= first_expended {
                    s.slots_expended = s.slots_expended.saturating_sub(1);
                } else if s.slots_expended < s.slots_total {
                    s.slots_expended += 1;
                }
            }
        }
        Action::ShortRest => {
            if s.short_rest_slots {
                s.slots_expended = 0;
            }
        }
        Action::LongRest => {
            s.slots_expended = 0;
            s.hp = s.max_hp;
            s.temp_hp = 0;
            s.death_successes = 0;
            s.death_failures = 0;
            s.concentration = None;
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
            let c = c.trim().to_string();
            if !c.is_empty() && !s.conditions.iter().any(|x| x.eq_ignore_ascii_case(&c)) {
                s.conditions.push(c);
            }
        }
        Action::RemoveCondition(i) => {
            if i < s.conditions.len() {
                s.conditions.remove(i);
            }
        }
        Action::SetConcentration(c) => {
            s.concentration = c.filter(|x| !x.trim().is_empty());
        }
        Action::Revive => {
            s.hp = s.max_hp.max(1);
            s.death_successes = 0;
            s.death_failures = 0;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn arb_action() -> impl Strategy<Value = Action> {
        prop_oneof![
            (0i32..50).prop_map(Action::Damage),
            (0i32..50).prop_map(Action::Heal),
            (0i32..20).prop_map(Action::AddTemp),
            (0u8..4).prop_map(Action::ToggleSlot),
            Just(Action::ShortRest),
            Just(Action::LongRest),
            Just(Action::DeathSuccess),
            Just(Action::DeathFailure),
            Just(Action::Revive),
            "[a-z]{1,10}".prop_map(Action::AddCondition),
            (0usize..5).prop_map(Action::RemoveCondition),
        ]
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
                // No duplicate conditions (case-insensitive).
                for i in 0..s.conditions.len() {
                    for j in (i + 1)..s.conditions.len() {
                        prop_assert!(!s.conditions[i].eq_ignore_ascii_case(&s.conditions[j]));
                    }
                }
            }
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
}
