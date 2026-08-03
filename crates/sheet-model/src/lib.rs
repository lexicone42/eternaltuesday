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
    /// A dice roll announced to the table. Pure record: never mutates state —
    /// it exists so rolls enter the action log and reach the boards and TV.
    Roll { name: String, total: i32, detail: String },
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
            // A long rest does many things; raising the dead is not one.
            if s.is_dead() {
                return s;
            }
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
        // Announcements change nothing; the log is their whole purpose.
        Action::Roll { .. } => {}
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
            (1i32..30).prop_map(|t| Action::Roll { name: "Test".into(), total: t, detail: "d20".into() }),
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

    pub fn apply(mut t: Treasury, action: Action) -> Treasury {
        match action {
            Action::AdjustCoins { pp, gp, sp, cp } => {
                t.pp = (t.pp + pp).max(0);
                t.gp = (t.gp + gp).max(0);
                t.sp = (t.sp + sp).max(0);
                t.cp = (t.cp + cp).max(0);
            }
            Action::AddItem { name, qty, holder } => {
                let name = name.trim().to_string();
                if !name.is_empty() {
                    // Merge with an existing unheld/same-holder stack.
                    if let Some(it) = t.items.iter_mut()
                        .find(|i| i.name.eq_ignore_ascii_case(&name) && i.holder == holder)
                    {
                        it.qty = it.qty.saturating_add(qty.max(1));
                    } else {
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
