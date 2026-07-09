//! Sheet session state as a pure state machine — every mutation goes through
//! `apply(state, action)`, so the rules are testable (and property-testable)
//! without a browser. The Leptos components are a thin shell over this.

#[derive(Debug, Clone, PartialEq)]
pub struct SheetState {
    pub hp: i32,
    pub max_hp: i32,
    pub temp_hp: i32,
    pub slots_total: u8,
    pub slots_expended: u8,
    pub death_successes: u8,
    pub death_failures: u8,
    pub conditions: Vec<String>,
    pub concentration: Option<String>,
}

impl SheetState {
    pub fn radek() -> Self {
        SheetState {
            hp: 17,
            max_hp: 17,
            temp_hp: 0,
            slots_total: 2,
            slots_expended: 0,
            death_successes: 0,
            death_failures: 0,
            conditions: Vec::new(),
            concentration: None,
        }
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
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Damage(i32),
    Heal(i32),
    AddTemp(i32),
    /// Toggle slot i (0-based): expend if free, recover if expended.
    ToggleSlot(u8),
    ShortRest,
    DeathSuccess,
    DeathFailure,
    AddCondition(String),
    RemoveCondition(usize),
    SetConcentration(Option<String>),
}

/// The rules. 5e semantics:
/// - damage consumes temp HP first, then real HP, clamped at 0
/// - dropping to 0 breaks concentration
/// - healing from 0 resets death saves
/// - a short rest restores pact slots (warlock!)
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
            // Temp HP doesn't stack: take the larger (5e rule).
            s.temp_hp = s.temp_hp.max(n.max(0));
        }
        Action::ToggleSlot(i) => {
            if i < s.slots_total {
                // Pips render expended-last: pip i is expended iff i >= total - expended.
                let first_expended = s.slots_total - s.slots_expended;
                if i >= first_expended {
                    s.slots_expended = s.slots_expended.saturating_sub(1);
                } else if s.slots_expended < s.slots_total {
                    s.slots_expended += 1;
                }
            }
        }
        Action::ShortRest => {
            s.slots_expended = 0;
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
            if !c.is_empty() && !s.conditions.contains(&c) {
                s.conditions.push(c);
            }
        }
        Action::RemoveCondition(i) => {
            if i < s.conditions.len() {
                s.conditions.remove(i);
            }
        }
        Action::SetConcentration(c) => {
            s.concentration = c;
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
            Just(Action::DeathSuccess),
            Just(Action::DeathFailure),
            "[a-z]{1,10}".prop_map(Action::AddCondition),
            (0usize..5).prop_map(Action::RemoveCondition),
        ]
    }

    proptest! {
        /// Core invariants hold under ANY action sequence.
        #[test]
        fn invariants_hold(actions in proptest::collection::vec(arb_action(), 0..200)) {
            let mut s = SheetState::radek();
            for a in actions {
                s = apply(s, a);
                prop_assert!(s.hp >= 0 && s.hp <= s.max_hp, "hp out of range: {}", s.hp);
                prop_assert!(s.temp_hp >= 0);
                prop_assert!(s.slots_expended <= s.slots_total);
                prop_assert!(s.death_successes <= 3 && s.death_failures <= 3);
                // Concentration never survives being down.
                prop_assert!(!(s.hp == 0 && s.concentration.is_some()));
            }
        }

        /// Temp HP absorbs damage before real HP.
        #[test]
        fn temp_absorbs_first(temp in 1i32..20, dmg in 1i32..10) {
            let s = apply(SheetState::radek(), Action::AddTemp(temp));
            let hp_before = s.hp;
            let s = apply(s, Action::Damage(dmg));
            if dmg <= temp {
                prop_assert_eq!(s.hp, hp_before, "real HP touched while temp remained");
            }
        }
    }

    #[test]
    fn healing_from_zero_resets_death_saves() {
        let mut s = SheetState::radek();
        s = apply(s, Action::Damage(100));
        s = apply(s, Action::DeathFailure);
        s = apply(s, Action::DeathSuccess);
        assert!(s.is_down());
        s = apply(s, Action::Heal(1));
        assert_eq!((s.death_successes, s.death_failures), (0, 0));
        assert_eq!(s.hp, 1);
    }

    #[test]
    fn dropping_to_zero_breaks_concentration() {
        let mut s = SheetState::radek();
        s = apply(s, Action::SetConcentration(Some("Hex".into())));
        s = apply(s, Action::Damage(100));
        assert_eq!(s.concentration, None);
    }
}
